//! Boxes about groups: which ones whoever has a box can choose, and people asked to join one or put out of it.
//!
//! What is asked about groups is asked one after the other, as with everything about them. Whether somebody was asked to join
//! too often of late is for the hotel to know, so there it is looked first whom there is anything to ask, and then they are.

use std::sync::Arc;
use std::time::Duration;

use polaris_game::furniture::wired::{Enrolling, Enrolment, Family, Form, OwnGuild};
use polaris_game::{ItemId, VisitId, WiredCommand};
use polaris_net::ConnectionId;

use super::{Hotel, Moment, guilds};
use crate::guild::Guild;
use crate::guild::affairs::{self, Removed};
use crate::guild::invitation::affairs as invitations;
use crate::guild::invitation::{Invitation, Withdrawn, packet};
use crate::shop::notice::notice;
use crate::store::{Store, StoreError};

/// How long a room is not told again that its wired asks people too often.
const BETWEEN_WARNINGS: Duration = Duration::from_secs(20);

/// Who wants to know which groups they can choose, for which box, and what they have sent in for it.
type Asked = (VisitId, ItemId, Option<(Family, Box<Form>)>);

/// Something has come of what a box does about a group.
#[derive(Debug)]
pub enum News {
    /// These are the groups of whoever has a box in this room.
    Listed(i32, Box<Asked>, Vec<Guild>),
    /// These can be asked to join it, by a box in this room.
    Askable {
        /// The room.
        room: i32,
        /// The group.
        guild: Box<Guild>,
        /// Who.
        users: Vec<i32>,
    },
    /// Somebody was asked, and has so many invitations now.
    Asked(Box<(Invitation, Guild, i32)>),
    /// People are not in it any more, or are not asked to join it.
    Removed(Vec<Removed>, Vec<Withdrawn>),
}

/// Has something reported that went wrong. It concerns nobody who could be told.
fn or_nothing<T: Default>(done: Result<T, StoreError>) -> T {
    done.unwrap_or_else(|error| {
        tracing::error!(%error, "a box could do nothing about a group");
        T::default()
    })
}

impl Hotel {
    /// Somebody opens a box about a group, or sends in a form for one, and has to know which groups whoever has it has.
    pub(super) fn list_guilds_for_box(&self, room: i32, asked: Asked, owner: i32) {
        let user = self.visits.get(&asked.0).map(|visit| visit.user);
        self.ask_for_wired(user.as_slice(), move |store| {
            let guilds = or_nothing(store.guilds_owned_by(owner));
            Ok(Some(News::Listed(room, Box::new(asked), guilds)))
        });
    }

    /// Which groups those are is known. If nobody can say there are none.
    fn guilds_owned(&self, room: i32, (visit, item, form): Asked, guilds: Vec<Guild>) {
        let guilds = guilds.into_iter().map(|guild| OwnGuild {
            id: guild.id,
            name: guild.name,
        });
        let guilds: Arc<[OwnGuild]> = guilds.collect();
        let command = WiredCommand::ConsultGuilds(visit, item, form, guilds);
        self.tell_room(room, command.into());
    }

    /// A box that belongs to `owner` asks people to join a group or puts them out of it. It has to be theirs, or, as before
    /// that was so, that of whoever has the room.
    pub(super) fn enrolled(
        &self,
        room: i32,
        owner: i32,
        who: &[VisitId],
        Enrolling { guild, what, .. }: Enrolling,
    ) {
        let who = who.iter().filter_map(|visit| self.visits.get(visit));
        let users: Vec<i32> = who.map(|visit| visit.user).collect();
        let own = self.open.get(&room).map(|open| open.record.owner_id);
        let owners = [Some(owner), own];
        self.ask_for_wired(&users.clone(), move |store| {
            let guild = store.guild(guild)?;
            let guild = guild.filter(|guild| owners.contains(&Some(guild.owner)));
            let Some(guild) = guild else {
                return Ok(None);
            };
            Ok(Some(match what {
                Enrolment::Invited => News::Askable {
                    room,
                    users: invitations::askable(store, &guild, users),
                    guild: Box::new(guild),
                },
                Enrolment::Removed { withdraws } => {
                    let (mut removed, mut withdrawn) = (Vec::new(), Vec::new());
                    // What cannot be done about one of them is nothing to the others.
                    for user in users.into_iter().filter(|&user| user != guild.owner) {
                        if withdraws == 1 {
                            let invitation = invitations::withdraw(store, guild.id, user);
                            withdrawn.extend(or_nothing(invitation));
                        }
                        removed.extend(or_nothing(affairs::dismiss(store, &guild, user)));
                    }
                    News::Removed(removed, withdrawn)
                }
            }))
        });
    }

    /// Has something about groups asked that nobody waits for. The answer comes by the connection of the first of these.
    fn ask_for_wired(
        &self,
        users: &[i32],
        ask: impl FnOnce(&dyn Store) -> Result<Option<News>, StoreError> + Send + 'static,
    ) {
        let mut users = users.iter();
        if let Some(&id) = users.find_map(|user| self.connections.get(user)) {
            self.at_guilds(id, move |store| {
                Ok(or_nothing(ask(store)).map(guilds::News::Enrolling))
            });
        }
    }

    /// Something has come of that.
    pub(super) fn enrolling_moved(&mut self, news: News, now: Moment) {
        match news {
            News::Listed(room, asked, guilds) => self.guilds_owned(room, *asked, guilds),
            News::Askable { room, guild, users } => {
                for user in users {
                    if self.throttle.allows_wired(room, user, now.instant) {
                        self.invite_by_wired(room, &guild, user, now);
                    } else {
                        self.warn_of_asking(room, now);
                    }
                }
            }
            News::Asked(asked) => {
                let (invitation, guild, count) = &*asked;
                let user = invitation.user;
                self.throttle
                    .note(invitation.inviter, user, guild.id, now.instant);
                if let Some(&id) = self.connections.get(&user) {
                    self.tell(id, packet::invited(invitation, guild, *count));
                }
            }
            News::Removed(removed, withdrawn) => {
                self.tell_withdrawn(withdrawn);
                for removed in &removed {
                    self.is_out_of_guild(removed, now);
                }
            }
        }
    }

    fn invite_by_wired(&self, room: i32, guild: &Guild, user: i32, now: Moment) {
        let (guild, since) = (guild.id, now.seconds());
        self.ask_for_wired(&[user], move |store| {
            let asked = invitations::invite_by_wired(store, (guild, room), user, since)?;
            Ok(asked.map(|asked| News::Asked(Box::new(asked))))
        });
    }

    /// Tells whoever has a room that its wired asks people too often, if they are there, and not again at once.
    fn warn_of_asking(&mut self, room: i32, now: Moment) {
        let warned = &mut self.gains.warned;
        warned.retain(|_, at| now.instant.saturating_duration_since(*at) < BETWEEN_WARNINGS);
        if warned.contains_key(&room) {
            return;
        }
        warned.insert(room, now.instant);
        let owner = self.open.get(&room).map(|open| open.record.owner_id);
        let owner = owner.and_then(|owner| self.connections.get(&owner));
        let is_there =
            |id: &&ConnectionId| self.whereabouts(**id).is_some_and(|(at, _)| at == room);
        if let Some(&id) = owner.filter(is_there) {
            let details = [
                ("image", "${image.library.url}album1584/WIRD0.png"),
                ("message", "${room.error.wired.group_invitation_limit}"),
            ];
            self.tell(id, notice("wired.error", &details));
        }
    }
}
