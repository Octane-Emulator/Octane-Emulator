//! Groups: having one made, running it, and being in it.

use std::sync::Arc;
use std::time::Duration;

use octane_game::furniture::{Crest, CrestLook};
use octane_game::room::profile::{Group, GroupRole};
use octane_game::{Command, Rights, WiredCommand};
use octane_net::ConnectionId;

use super::entrance::key;
use super::{Hotel, Message, Moment, buying, enrolling, invitations};
use crate::friend::Whom;
use crate::guild::affairs::{
    self, Change, Changed, Declined, Deleted, Joined, LetIn, Look, Page, Ranked, Removed, Setback,
};
use crate::guild::badge::{PartKind, code, pieces};
use crate::guild::forum::affairs::Told;
use crate::guild::invitation::Withdrawn;
use crate::guild::packet::{self, Refusal, View};
use crate::guild::records::GuildRecords;
use crate::guild::{
    Actor, Candidate, Charter, Flaw, Founded, Guild, Leaf, Tie, is_a_description, is_a_name,
};
use crate::purse::Currency;
use crate::room::GroupRank;
use crate::session::GuildRequest;
use crate::shop::notice::{self, Setback as Unsold};
use crate::store::{Store, StoreError};

/// The key at the desk for everything about groups. It is one for all of it, so that nobody comes
/// between what is looked up and what is written down.
pub(super) const GUILDS: u64 = u64::MAX - 11;

/// How long a group keeps its forum, or stays without one.
const FORUM_STAYS: Duration = Duration::from_secs(30);

/// Something has become of a group.
#[derive(Debug)]
pub enum News {
    /// Somebody has a group made for one of these.
    Rooms(Vec<Candidate>),
    /// One has been made, or not.
    Founded(Founded),
    /// Somebody looks at one, in a window or not.
    Look(Look, bool),
    /// Somebody looks at those they are in.
    Own(Vec<Guild>),
    /// The same, to choose one for a wired box.
    ForBoxes(Vec<Guild>),
    /// Somebody looks at who is in one.
    Members(Page),
    /// Something has come of what somebody asked about joining one.
    Invitations(invitations::News),
    /// Something has come of what somebody asked about a forum.
    Forum(Vec<Told>),
    /// Something has come of what a box does about one.
    Enrolling(enrolling::News),
    /// Somebody is about to change one.
    Managed(Look),
    /// One is otherwise.
    Changed(Box<Changed>),
    /// Somebody has tried to get into one.
    Joined(Joined),
    /// People have been let in.
    LetIn(LetIn),
    /// Somebody has not been.
    Declined(Declined),
    /// Somebody has been put out.
    Removed(Removed),
    /// Somebody may come back to this one.
    Unblocked(i32),
    /// Somebody runs one, or no longer.
    Ranked(Ranked),
    /// Somebody shows one with their name.
    Shown(Guild),
    /// One is gone.
    Deleted(Deleted),
    /// Somebody who is about to be put out has this much in its room.
    BeforeRemoval(i32, i32),
    /// Somebody has clicked something of a group's, and is in it or not.
    Furniture(i32, Guild, bool),
}

/// What came of asking about groups. `None` is nothing.
pub(super) type Answer = Result<Option<News>, StoreError>;

impl Hotel {
    /// A client asks something about groups.
    pub(super) fn see_to_guilds(&mut self, id: ConnectionId, request: GuildRequest, now: Moment) {
        let Some(actor) = self.actor(id) else {
            return;
        };
        let user = actor.user;
        match request {
            GuildRequest::Parts => self.tell(id, packet::parts(&self.guild_parts)),
            GuildRequest::Rooms => self.at_guilds(id, move |store| {
                Ok(Some(News::Rooms(store.rooms_without_guild(user)?)))
            }),
            GuildRequest::Found {
                name,
                description,
                room,
                colours,
                badge,
            } => self.found_guild(id, (&name, &description), room, colours, &badge, now),
            GuildRequest::Info { guild, in_window } => self.at_guilds(id, move |store| {
                Ok(affairs::look(store, guild, user)?.map(|look| News::Look(look, in_window)))
            }),
            GuildRequest::Own => self.list_guilds(id, News::Own),
            GuildRequest::ForBoxes => self.list_guilds(id, News::ForBoxes),
            GuildRequest::Members(guild, leaf) => self.at_guilds(id, move |store| {
                Ok(affairs::members(store, guild, leaf, actor)?.map(News::Members))
            }),
            GuildRequest::Manage(guild) => self.at_guilds(id, move |store| {
                Ok(affairs::look(store, guild, user)?.map(News::Managed))
            }),
            GuildRequest::Rename(..)
            | GuildRequest::Recolour(..)
            | GuildRequest::Rebadge(..)
            | GuildRequest::Set { .. } => self.change_guild(id, request, now),
            GuildRequest::Delete(guild) => self.at_guilds(id, move |store| {
                Ok(affairs::delete(store, guild, actor)?.map(News::Deleted))
            }),
            GuildRequest::Join(guild) => {
                if !self.is_in_guild(id, guild) {
                    self.at_guilds(id, move |store| {
                        let joined = affairs::join(store, guild, user, now.seconds())?;
                        Ok(joined.map(News::Joined))
                    });
                }
            }
            GuildRequest::LetIn(guild, whom) => self.at_guilds(id, move |store| {
                let let_in = affairs::let_in(store, guild, whom, actor, now.seconds())?;
                Ok(let_in.map(News::LetIn))
            }),
            GuildRequest::Decline(guild, whom) => self.at_guilds(id, move |store| {
                Ok(affairs::decline(store, guild, whom, actor)?.map(News::Declined))
            }),
            GuildRequest::BeforeRemoval(guild, whom) => self.at_guilds(id, move |store| {
                let furniture = affairs::furniture_of(store, guild, whom, user)?;
                Ok(furniture.map(|count| News::BeforeRemoval(whom, count)))
            }),
            GuildRequest::Remove(guild, whom, for_good) => self.at_guilds(id, move |store| {
                Ok(affairs::remove(store, guild, whom, for_good, actor)?.map(News::Removed))
            }),
            GuildRequest::Unblock(guild, whom) => self.at_guilds(id, move |store| {
                let is_free = affairs::unblock(store, guild, whom, actor)?;
                Ok(is_free.then_some(News::Unblocked(guild)))
            }),
            GuildRequest::Rank(guild, whom, is_to_run) => self.at_guilds(id, move |store| {
                Ok(affairs::rank(store, guild, whom, is_to_run, actor)?.map(News::Ranked))
            }),
            GuildRequest::Show(guild) => {
                if self.is_in_guild(id, guild) {
                    self.at_guilds(id, move |store| {
                        store.wear_guild(user, guild)?;
                        Ok(store.guild(guild)?.map(News::Shown))
                    });
                }
            }
            GuildRequest::ShowNoMore(guild) => {
                if self.is_in_guild(id, guild) {
                    self.show_no_guild(user, true);
                    self.show_portrait(id, Whom::User(user));
                }
            }
            GuildRequest::Furniture { item, guild } => self.look_at_guild_of(id, item, guild),
        }
    }

    /// Has something about groups asked, with nothing else about them asked meanwhile.
    pub(super) fn at_guilds(
        &self,
        id: ConnectionId,
        ask: impl FnOnce(&dyn Store) -> Answer + Send + 'static,
    ) {
        self.at_guilds_by(GUILDS, id, ask);
    }

    /// The same, in the order of what else is asked by this key and not of everything about groups.
    pub(super) fn at_guilds_by(
        &self,
        key: u64,
        id: ConnectionId,
        ask: impl FnOnce(&dyn Store) -> Answer + Send + 'static,
    ) {
        self.desk
            .ask(key, ask, move |answer| Message::Guild(id, Box::new(answer)));
    }

    pub(super) fn actor(&self, id: ConnectionId) -> Option<Actor> {
        let account = &self.guest(id)?.account;
        Some(Actor::new(account.id, &account.rank))
    }

    fn is_in_guild(&self, id: ConnectionId, guild: i32) -> bool {
        self.guest(id)
            .is_some_and(|guest| guest.account.guilds.contains(&guild))
    }

    fn list_guilds(&self, id: ConnectionId, news: fn(Vec<Guild>) -> News) {
        let Some(guilds) = self.guest(id).map(|guest| guest.account.guilds.clone()) else {
            return;
        };
        self.at_guilds(id, move |store| Ok(Some(news(store.guilds(&guilds)?))));
    }

    fn look_at_guild_of(&self, id: ConnectionId, item: i32, guild: i32) {
        let (Some((room, _)), Some(user)) = (
            self.whereabouts(id),
            self.guest(id).map(|guest| guest.account.id),
        ) else {
            return;
        };
        self.at_guilds(id, move |store| {
            if !store.is_in_room(item, room)? {
                return Ok(None);
            }
            Ok(affairs::look(store, guild, user)?.map(|look| {
                let is_in = look.tie.is_some_and(|tie| tie.rank().is_some());
                News::Furniture(item, look.guild, is_in)
            }))
        });
    }

    /// Somebody has a group made.
    fn found_guild(
        &mut self,
        id: ConnectionId,
        (name, description): (&str, &str),
        room: i32,
        colours: (i32, i32),
        badge: &[i32],
        now: Moment,
    ) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let account = &guest.account;
        let name = self.cleaned(id, name);
        let description = self.cleaned(id, description);
        if !is_a_name(&name) {
            return self.tell(id, packet::refused(Refusal::Name));
        }
        if !is_a_description(&description) {
            return;
        }
        let care = &self.house.guilds;
        if care.is_for_the_club && !account.is_in_club(now.seconds()) {
            return self.tell(id, packet::refused(Refusal::ForTheClub));
        }
        if guest.is_buying {
            return;
        }
        let badge = self.badge_of(badge);
        let flaw = if !self.guild_parts.have_colours(colours) {
            Some(Flaw::Colours)
        } else if badge.is_none() {
            Some(Flaw::Badge)
        } else {
            None
        };
        let price = if buying::is_spared(account).0 {
            0
        } else {
            care.price.max(0)
        };
        let has_it = account.purse.amount(Currency::CREDITS) >= price;
        let charter = Charter {
            user: account.id,
            name,
            description,
            room,
            colours,
            badge: badge.unwrap_or_default(),
            price,
            is_locked: price > 0 && has_it && account.is_safety_locked,
        };
        if let Some(guest) = self.guest_mut(id) {
            guest.is_buying = true;
        }
        self.at_guilds(id, move |store| {
            affairs::found(store, &charter, flaw, now.seconds()).map(|f| Some(News::Founded(f)))
        });
    }

    /// The code of a badge somebody has put together, if a group may have it.
    fn badge_of(&self, numbers: &[i32]) -> Option<String> {
        let pieces = pieces(numbers)?;
        let is_one = !self.house.guilds.checks_badges || self.guild_parts.make(&pieces);
        is_one.then(|| code(&pieces))
    }

    /// Somebody has something about a group be otherwise.
    fn change_guild(&self, id: ConnectionId, request: GuildRequest, now: Moment) {
        let Some(actor) = self.actor(id) else {
            return;
        };
        let (guild, change) = match request {
            GuildRequest::Rename(guild, name, description) => {
                let name = self.cleaned(id, &name);
                let description = self.cleaned(id, &description);
                if !is_a_name(&name) || !is_a_description(&description) {
                    return;
                }
                (guild, Change::Text(name, description))
            }
            GuildRequest::Recolour(guild, colours) => {
                if !self.guild_parts.have_colours(colours) {
                    return;
                }
                (guild, Change::Colours(colours))
            }
            GuildRequest::Rebadge(guild, badge) => {
                let Some(badge) = self.badge_of(&badge) else {
                    return;
                };
                let rests = self.house.guilds.badge_rests.max(0).unsigned_abs();
                let has_rested = self.has_rested(guild, false, Duration::from_secs(rests), now);
                (guild, Change::Badge(badge, has_rested))
            }
            GuildRequest::Set {
                guild,
                openness,
                members_decorate,
                has_forum,
                members_invite,
            } => (
                guild,
                Change::Settings {
                    openness,
                    members_decorate,
                    has_forum,
                    may_switch_forum: self.has_rested(guild, true, FORUM_STAYS, now),
                    members_invite,
                },
            ),
            _ => return,
        };
        let there = self.room_of_guild(guild).map(|room| self.users_in(room));
        let there = there.unwrap_or_default();
        self.at_guilds(id, move |store| {
            let changed = affairs::change(store, guild, change, actor, &there)?;
            Ok(changed.map(|changed| News::Changed(Box::new(changed))))
        });
    }

    /// Whether it is long enough ago that a group was given another badge, or another forum.
    fn has_rested(&self, guild: i32, is_forum: bool, pause: Duration, now: Moment) -> bool {
        self.guild_changes
            .get(&(guild, is_forum))
            .is_none_or(|&at| now.instant.saturating_duration_since(at) >= pause)
    }

    /// The room of a group, if people are in it.
    fn room_of_guild(&self, guild: i32) -> Option<i32> {
        let mut rooms = self.open.iter();
        let is_its = |open: &super::rooms::OpenRoom| {
            open.record.group.as_ref().is_some_and(|g| g.id == guild)
        };
        rooms.find_map(|(&room, open)| is_its(open).then_some(room))
    }

    fn users_in(&self, room: i32) -> Vec<i32> {
        let people = self.people_in(room);
        people
            .into_iter()
            .filter_map(|id| Some(self.guest(id)?.account.id))
            .collect()
    }

    /// Something has become of a group, or not.
    pub(super) fn guild_moved(&mut self, id: ConnectionId, answer: Answer, now: Moment) {
        let news = match answer {
            Ok(Some(news)) => news,
            Ok(None) => return,
            Err(error) => {
                tracing::error!(%error, "a group could not be seen to");
                if let Some(guest) = self.guest_mut(id)
                    && std::mem::take(&mut guest.is_buying)
                {
                    self.tell(id, notice::setback(Unsold::Failure));
                }
                return;
            }
        };
        match news {
            News::Rooms(rooms) => self.tell(id, packet::rooms(self.house.guilds.price, &rooms)),
            News::Founded(founded) => self.guild_founded(id, founded, now),
            News::Look(look, in_window) => self.tell_guild(id, &look.guild, look.tie, in_window),
            News::Own(guilds) => {
                let shown = self
                    .guest(id)
                    .map_or(0, |guest| guest.account.shown_guild());
                self.tell(id, packet::listed(&guilds, shown, &self.guild_parts));
            }
            News::ForBoxes(mut guilds) => {
                guilds.sort_by_key(|guild| guild.id);
                let shown = self
                    .guest(id)
                    .map_or(0, |guest| guest.account.shown_guild());
                let packet = packet::listed_for_boxes(&guilds, shown, &self.guild_parts);
                self.tell(id, packet);
            }
            News::Members(page) => self.show_members(id, &page),
            News::Forum(told) => self.forum_moved(id, &told, now),
            News::Enrolling(news) => self.enrolling_moved(news, now),
            News::Invitations(news) => self.invitation_moved(id, news, now),
            News::Managed(look) => {
                let actor = self.actor(id);
                let is_there = self
                    .whereabouts(id)
                    .is_some_and(|(r, _)| r == look.guild.room);
                let may = actor.is_some_and(|actor| {
                    let runs = look.guild.is_ruled_by(actor) || look.tie == Some(Tie::Admin);
                    (actor.runs_all || is_there) && runs
                });
                if may {
                    self.tell(id, packet::managed(&look.guild));
                }
            }
            News::Changed(changed) => self.guild_changed(id, &changed, now),
            News::Joined(joined) => self.guild_joined(id, &joined, now),
            News::LetIn(let_in) => self.guild_let_in(id, &let_in, now),
            News::Declined(declined) => self.guild_declined(id, &declined),
            News::Removed(removed) => self.guild_left(id, &removed, now),
            News::Unblocked(guild) => self.tell(id, packet::list_changed(guild)),
            News::Ranked(ranked) => self.guild_ranked(id, &ranked, now),
            News::Shown(guild) => {
                self.show_guild(id, guild.shown());
                if let Some(user) = self.guest(id).map(|guest| guest.account.id) {
                    self.show_portrait(id, Whom::User(user));
                }
            }
            News::Deleted(deleted) => self.guild_deleted(deleted, now),
            News::BeforeRemoval(user, count) => self.tell(id, packet::to_remove(user, count)),
            News::Furniture(item, guild, is_in) => {
                self.tell(id, packet::furniture(item, &guild, is_in));
            }
        }
    }

    /// Has the badges of groups drawn that have no picture yet, if the hotel does that.
    pub(super) fn fill_in_badges(&self) {
        if !self.painter.fills_in() {
            return;
        }
        self.ask_then(
            GUILDS,
            GuildRecords::guild_badges,
            |hotel, badges, _| match badges {
                Ok(badges) => hotel.painter.fill_in(badges),
                Err(error) => tracing::error!(%error, "nobody knows which badges to draw"),
            },
        );
    }

    fn show_members(&self, id: ConnectionId, page: &Page) {
        let (guild, leaf, runs) = (&page.guild, &page.leaf, page.is_run_by_them);
        let timezone = &self.house.timezone;
        let packet = if let Some(invited) = &page.invited {
            packet::invited(guild, (invited, page.count), leaf, runs, timezone)
        } else {
            packet::members(guild, (&page.members, page.count), leaf, runs, timezone)
        };
        self.tell(id, packet);
    }

    /// Tells somebody what there is to know about a group. `tie` is what they are to it.
    fn tell_guild(&self, id: ConnectionId, guild: &Guild, tie: Option<Tie>, in_window: bool) {
        self.tell_guild_as(id, guild, (tie, tie), in_window);
    }

    /// The same, when they are not told what they are to it. The emulator still sees whether they run
    /// it.
    fn tell_guild_as(
        &self,
        id: ConnectionId,
        guild: &Guild,
        (told, tie): (Option<Tie>, Option<Tie>),
        in_window: bool,
    ) {
        let (Some(actor), Some(guest)) = (self.actor(id), self.guest(id)) else {
            return;
        };
        let account = &guest.account;
        let is_in = account.guilds.contains(&guild.id);
        let view = View {
            user: actor.user,
            tie: told,
            runs: is_in && actor.runs_all || tie.is_some_and(Tie::runs),
            runs_all: actor.runs_all,
            is_shown: account.shown_guild() == guild.id,
            in_window,
        };
        self.tell(id, packet::info(guild, view, &self.house.timezone));
    }

    fn guild_founded(&mut self, id: ConnectionId, founded: Founded, now: Moment) {
        if let Some(guest) = self.guest_mut(id) {
            guest.is_buying = false;
        }
        let (guild, paid, dismissed) = match founded {
            Founded::Done {
                guild,
                paid,
                dismissed,
            } => (guild, paid, dismissed),
            Founded::Refused(flaw) => return self.guild_refused(id, flaw),
            Founded::NotTheirs(room) => {
                let about = [("%roomname%", room.as_str())];
                self.report_forgery(id, "scripter.warning.guild.buy.owner", &about, now);
                return;
            }
        };
        self.settle_price(id, paid);
        if let Some(guest) = self.guest_mut(id) {
            guest.account.enters_guild(guild.id);
        }
        self.hand_keys(id, now);
        let room = guild.room;
        if let Some(open) = self.open.get_mut(&room) {
            open.record.group = Some(guild.of_room());
            self.tell_room(room, Command::BelongTo(guild.id));
        }
        self.enlist(room, guild.owner, Some(GroupRank::Owner));
        self.dismiss(room, &dismissed, now);

        self.painter.draw(&guild.badge);
        self.tell(id, notice::done());
        self.tell(id, packet::founded(&guild));
        if self.whereabouts(id).is_some_and(|(there, _)| there == room) {
            self.tell_guild(id, &guild, Some(Tie::Owner), false);
        }
        for other in self.people_in(room) {
            let tie = (other == id).then_some(Tie::Owner);
            self.tell_guild_as(other, &guild, (None, tie), false);
            if other != id {
                self.tell_of_own_room(other, now);
            }
        }
        self.enrol(id, guild.id);
    }

    fn guild_refused(&self, id: ConnectionId, flaw: Flaw) {
        let refused = match flaw {
            Flaw::RoomIsTaken => Refusal::RoomIsTaken,
            Flaw::Colours => Refusal::Name,
            Flaw::InTooMany => Refusal::InTooMany,
            Flaw::Locked => {
                self.refuse_with(id, &self.lock_text());
                return self.tell(id, notice::setback(Unsold::Failure));
            }
            Flaw::NoRoom | Flaw::Badge | Flaw::TooPoor => {
                return self.tell(id, notice::setback(Unsold::Failure));
            }
        };
        self.tell(id, packet::refused(refused));
    }

    /// Something about a group is otherwise.
    fn guild_changed(&mut self, id: ConnectionId, changed: &Changed, now: Moment) {
        let guild = &changed.guild;
        if matches!(changed.what, Change::Badge(..)) {
            self.guild_changes.insert((guild.id, false), now.instant);
            self.painter.draw(&guild.badge);
        }
        if changed.switched_forum {
            self.guild_changes.insert((guild.id, true), now.instant);
        }
        let looks_different = matches!(changed.what, Change::Badge(..) | Change::Colours(_));
        self.know_guild(guild, looks_different);

        let room = self.room_of_guild(guild.id);
        for other in room.map(|room| self.people_in(room)).unwrap_or_default() {
            let user = self.guest(other).map(|guest| guest.account.id);
            let tie = changed
                .there
                .iter()
                .find(|&&(there, _)| Some(there) == user);
            if let Some(&(_, tie)) = tie {
                self.tell_guild(other, guild, Some(tie), false);
            }
        }
        if let Some(room) = room {
            self.refresh_through_guild(room, now);
        }
        if matches!(changed.what, Change::Settings { .. }) {
            self.tell_guild(id, guild, changed.tie, false);
        }

        let told = packet::details_changed(guild.id);
        let concerned = self.connections.values().copied().filter(|&other| {
            let is_there = || {
                self.whereabouts(other)
                    .is_some_and(|(at, _)| at == guild.room)
            };
            self.is_in_guild(other, guild.id) || is_there()
        });
        self.tell_each(concerned.collect::<Vec<_>>(), &told);
    }

    /// What a group is called and looks like is known wherever it is shown.
    fn know_guild(&mut self, guild: &Guild, looks_different: bool) {
        let shown = guild.shown();
        for session in self.sessions.values_mut() {
            if let Some(guest) = session.guest()
                && let Some(group) = &mut guest.account.favourite_group
                && group.id == guild.id
            {
                group.clone_from(&shown);
            }
        }
        if let Some(open) = self.open.get_mut(&guild.room) {
            open.record.group = Some(guild.of_room());
        }
        for &room in self.open.keys() {
            self.tell_room(room, Command::KnowGroup(shown.clone()));
        }
        if looks_different {
            let colour = |kind, id| {
                let part = self.guild_parts.get(kind, id);
                part.map_or_else(String::new, |part| part.first.clone())
            };
            let (first, second) = guild.colours;
            let look = CrestLook {
                badge: guild.badge.clone(),
                colours: (
                    colour(PartKind::SymbolColour, first),
                    colour(PartKind::BackgroundColour, second),
                ),
            };
            self.dress(guild.id, Some(look), Some(guild.room));
        }
    }

    /// The furniture of a group comes to look like this wherever it is, which is seen at once in this room.
    fn dress(&mut self, guild: i32, look: Option<CrestLook>, seen_in: Option<i32>) {
        let crest = Arc::new(Crest { guild, look });
        for session in self.sessions.values_mut() {
            let Some(guest) = session.guest() else {
                continue;
            };
            for item in guest.furniture.all_mut() {
                if item.crest.as_ref().is_some_and(|old| old.guild == guild) {
                    item.crest = Some(Arc::clone(&crest));
                }
            }
        }
        for &room in self.open.keys() {
            let is_told = seen_in == Some(room);
            self.tell_room(room, Command::Dress(Arc::clone(&crest), is_told));
        }
    }

    /// What opens for somebody in the room they are in may be something else now.
    pub(super) fn hand_keys(&self, id: ConnectionId, now: Moment) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        if let Some(stay) = guest.stay() {
            let keys = guest.account.keys(stay.standing.has_rights, now.seconds());
            let groups = guest.account.guilds.clone();
            self.tell_room(stay.room, Command::HandKeys(stay.visit, keys, groups));
        }
    }

    /// Those whose rights in a room may come from its group have them looked at again.
    fn refresh_through_guild(&mut self, room: i32, now: Moment) {
        for id in self.people_in(room) {
            let is_above_it = self.guest(id).is_none_or(|guest| {
                let is_owner = guest
                    .stay()
                    .is_some_and(|stay| stay.rights == Rights::Owner);
                is_owner || guest.account.rank.holds("acc_moverotate")
            });
            if !is_above_it {
                self.refresh_rights(id, now);
            }
        }
    }

    fn guild_joined(&mut self, id: ConnectionId, joined: &Joined, now: Moment) {
        self.tell_withdrawn(joined.withdrawn);
        if let Some(why) = joined.why_not {
            self.tell(id, packet::not_joined(why));
        }
        if !joined.is_shown {
            return;
        }
        let (guild, tie) = (&joined.look.guild, joined.look.tie);
        if tie.is_some_and(|tie| tie.rank().is_some()) {
            self.come_in_as(id, guild, tie, now);
        } else {
            self.show_to(id, guild, tie, now);
        }
    }

    /// Somebody has come to be in a group.
    pub(super) fn come_into(&mut self, id: ConnectionId, guild: &Guild, now: Moment) {
        self.come_in_as(id, guild, Some(Tie::Member), now);
    }

    fn come_in_as(&mut self, id: ConnectionId, guild: &Guild, tie: Option<Tie>, now: Moment) {
        let user = self.guest(id).map(|guest| guest.account.id);
        if let Some(user) = user {
            self.is_in_now(user, guild, tie, now);
            self.enrol(id, guild.id);
        }
        self.show_to(id, guild, tie, now);
        self.tell_boxes_of_group(id, guild.id, false);
    }

    /// Shows somebody a group, and looks at their rights again if they are in its room.
    fn show_to(&mut self, id: ConnectionId, guild: &Guild, tie: Option<Tie>, now: Moment) {
        self.tell_guild(id, guild, tie, false);
        if self.is_in_room_of(id, guild) {
            self.refresh_rights(id, now);
        }
    }

    /// Somebody is something else to a group from now on, and may have come to be in it.
    fn is_in_now(&mut self, user: i32, guild: &Guild, tie: Option<Tie>, now: Moment) {
        let rank = tie.and_then(Tie::rank);
        if let Some(guest) = self.guest_called(user) {
            if rank.is_some() {
                guest.account.enters_guild(guild.id);
            } else {
                guest.account.guilds.retain(|&other| other != guild.id);
            }
        }
        if let Some(&id) = self.connections.get(&user) {
            self.hand_keys(id, now);
        }
        if let Some(room) = self.room_of_guild(guild.id) {
            self.enlist(room, user, rank);
        }
    }

    fn is_in_room_of(&self, id: ConnectionId, guild: &Guild) -> bool {
        self.whereabouts(id)
            .is_some_and(|(room, _)| self.room_of_guild(guild.id) == Some(room))
    }

    fn guild_let_in(&mut self, id: ConnectionId, let_in: &LetIn, now: Moment) {
        let guild = &let_in.guild;
        for setback in &let_in.setbacks {
            self.tell(
                id,
                match *setback {
                    Setback::Unjoined(why) => packet::not_joined(why),
                    Setback::Missed(why) => packet::not_let_in(guild.id, why),
                },
            );
        }
        if let_in.is_list_new {
            self.tell(id, packet::list_changed(guild.id));
        }
        for &user in &let_in.who {
            self.is_let_in_as(user, guild, Tie::Member, now);
            if let Some(&whom) = self.connections.get(&user) {
                self.tell_boxes_of_group(whom, guild.id, false);
            }
        }
        self.tell_withdrawn(let_in.withdrawn.iter().copied());
    }

    /// Lets the wired of the room somebody is in know that they have come to be in a group, or are not in it any more.
    fn tell_boxes_of_group(&self, id: ConnectionId, guild: i32, has_left: bool) {
        self.act(id, |visit| {
            WiredCommand::ChangeGroup(visit, guild, has_left).into()
        });
    }

    /// Somebody has come to be in a group without asking for it just now. They only see it in its room.
    pub(super) fn is_let_in_as(&mut self, user: i32, guild: &Guild, tie: Tie, now: Moment) {
        self.is_in_now(user, guild, Some(tie), now);
        let Some(&whom) = self.connections.get(&user) else {
            return;
        };
        self.enrol(whom, guild.id);
        if self.is_in_room_of(whom, guild) {
            self.tell_guild(whom, guild, Some(tie), false);
            self.refresh_rights(whom, now);
        }
    }

    fn guild_declined(&self, id: ConnectionId, declined: &Declined) {
        let guild = &declined.guild;
        let first = Leaf {
            page: 0,
            level: 0,
            query: String::new(),
        };
        if let Some((members, count)) = &declined.members {
            let page = (members.as_slice(), *count);
            let timezone = &self.house.timezone;
            self.tell(id, packet::members(guild, page, &first, true, timezone));
        }
        self.tell(id, packet::list_changed(guild.id));
        let whom = self.connections.get(&declined.user).copied();
        if let Some(whom) = whom.filter(|&whom| self.is_in_room_of(whom, guild))
            && declined.members.is_some()
        {
            self.tell_guild(whom, guild, None, false);
        }
    }

    /// Somebody is not in a group any more.
    fn guild_left(&mut self, id: ConnectionId, removed: &Removed, now: Moment) {
        if self.connections.get(&removed.user) != Some(&id) {
            self.tell(id, packet::list_changed(removed.guild.id));
        }
        self.is_out_of_guild(removed, now);
    }

    /// The same, whoever has seen to it.
    pub(super) fn is_out_of_guild(&mut self, removed: &Removed, now: Moment) {
        let (guild, user) = (&removed.guild, removed.user);
        let whom = self.connections.get(&user).copied();
        self.is_in_now(user, guild, None, now);
        if let Some(whom) = whom {
            let shown = self.guest(whom).map(|guest| guest.account.shown_guild());
            if shown == Some(guild.id) {
                self.show_no_guild(user, true);
            }
            if self.is_in_room_of(whom, guild) {
                self.refresh_rights(whom, now);
            }
            self.tell_guild(whom, guild, None, false);
            self.enrol(whom, guild.id);
            // Whoever had only asked was never in it.
            if removed.was_in {
                self.tell_boxes_of_group(whom, guild.id, true);
            }
        }
        self.send_back(guild.room, user, now);
    }

    fn guild_ranked(&mut self, id: ConnectionId, ranked: &Ranked, now: Moment) {
        let guild = &ranked.guild;
        let tie = ranked.member.as_ref().map(|member| member.tie);
        self.is_in_now(ranked.user, guild, tie, now);
        if let Some(&whom) = self.connections.get(&ranked.user) {
            // Whoever comes to run it is not told of that.
            if tie != Some(Tie::Admin) {
                self.tell_guild(whom, guild, tie, false);
            }
            if self.is_in_room_of(whom, guild) {
                self.refresh_rights(whom, now);
            }
            self.enrol(whom, guild.id);
        }
        if let Some(member) = &ranked.member {
            self.tell(id, packet::changed(guild.id, member));
        }
    }

    /// Has everybody in the room of a group see what somebody who is there is in it.
    fn enrol(&self, id: ConnectionId, guild: i32) {
        let Some(stay) = self.guest(id).and_then(|guest| guest.stay()) else {
            return;
        };
        if self.room_of_guild(guild) != Some(stay.room) {
            return;
        }
        let user = self.guest(id).map(|guest| guest.account.id);
        let mut standing = stay.standing;
        if let (Some(open), Some(user)) = (self.open.get(&stay.room), user) {
            open.amend(user, &mut standing, 0);
        }
        self.tell_room(
            stay.room,
            Command::Enrol(stay.visit, standing.group_role(), true),
        );
    }

    /// Somebody shows a group with their name from now on, which has been written down.
    fn show_guild(&mut self, id: ConnectionId, group: Group) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        guest.account.favourite_group = Some(group.clone());
        if let Some((room, visit)) = self.whereabouts(id) {
            self.tell_room(room, Command::Wear(visit, Some(group), true));
        }
    }

    /// Somebody shows no group any more, and their room hears of it or does not.
    fn show_no_guild(&mut self, user: i32, is_told: bool) {
        let Some(guest) = self.guest_called(user) else {
            return;
        };
        guest.account.favourite_group = None;
        self.desk
            .note(key(user), "that no group is shown", move |store| {
                store.wear_guild(user, 0)
            });
        let id = self.connections.get(&user);
        if let Some((room, visit)) = id.and_then(|&id| self.whereabouts(id)) {
            self.tell_room(room, Command::Wear(visit, None, is_told));
        }
    }

    /// A group is gone, and nobody is in it any more.
    fn guild_deleted(&mut self, deleted: Deleted, now: Moment) {
        let guild = deleted.guild;
        let room = self.room_of_guild(guild.id);
        self.forget_guild(guild.id, deleted.withdrawn, true, now);
        for id in room.map(|room| self.people_in(room)).unwrap_or_default() {
            self.tell(id, packet::gone(guild.id));
            self.tell_of_own_room(id, now);
        }
    }

    /// Nobody is in a group any more that is gone, and nobody shows it.
    pub(super) fn forget_guild(
        &mut self,
        guild: i32,
        withdrawn: Vec<Withdrawn>,
        is_told: bool,
        now: Moment,
    ) {
        let room = self.room_of_guild(guild);
        if let Some(open) = room.and_then(|room| self.open.get_mut(&room)) {
            open.record.group = None;
        }
        if let Some(room) = room {
            self.tell_room(room, Command::BelongTo(0));
            for user in self.users_in(room) {
                self.enlist(room, user, None);
            }
            for id in self.people_in(room) {
                self.refresh_rights(id, now);
                if let Some((room, visit)) = self.whereabouts(id) {
                    self.tell_room(room, Command::Enrol(visit, GroupRole::None, false));
                }
            }
        }

        self.tell_withdrawn(withdrawn);

        self.dress(guild, None, None);
        let (mut wearing, mut staying) = (Vec::new(), Vec::new());
        for session in self.sessions.values_mut() {
            let Some(guest) = session.guest() else {
                continue;
            };
            guest.account.guilds.retain(|&other| other != guild);
            staying.extend(guest.stay().map(|_| guest.account.id));
            if guest.account.shown_guild() == guild {
                wearing.push(guest.account.id);
            }
        }
        for user in wearing {
            self.show_no_guild(user, is_told);
        }
        for user in staying {
            if let Some(&id) = self.connections.get(&user) {
                self.hand_keys(id, now);
            }
        }
        self.guild_changes.retain(|&(other, _), _| other != guild);
    }
}
