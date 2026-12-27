//! Asking others to join a group, and looking through the groups there are.

use polaris_net::ConnectionId;

use super::{Hotel, Moment, guilds};
use crate::guild::Tie;
use crate::guild::invitation::affairs::{self, Answered, Asked, Invitee, Inviter, Place};
use crate::guild::invitation::packet::{self, Deed, Report};
use crate::guild::invitation::{Found, Openness, Outcome, Withdrawn};
use crate::session::InvitationRequest;

/// Something has come of what somebody asked about joining groups.
#[derive(Debug)]
pub enum News {
    /// Somebody has been asked, or not.
    Asked(Asked),
    /// Somebody has answered.
    Answered(Answered),
    /// Somebody wants no invitation they had, and has this many left.
    AllRejected(Outcome, Option<i32>),
    /// Somebody does not ask somebody any more.
    Cancelled {
        /// The group.
        guild: i32,
        /// The invitation.
        invitation: i32,
        /// What came of it.
        outcome: Outcome,
        /// What whoever was asked is to hear.
        gone: Option<Withdrawn>,
    },
    /// Who may ask somebody.
    Settings(Outcome, Openness),
    /// Some of the groups there are.
    Found(Found),
}

impl Hotel {
    /// A client asks something about joining groups.
    pub(super) fn see_to_invitations(
        &mut self,
        id: ConnectionId,
        request: InvitationRequest,
        now: Moment,
    ) {
        let Some(actor) = self.actor(id) else {
            return;
        };
        let (user, seconds) = (actor.user, now.seconds());
        match request {
            InvitationRequest::Invite { guild, user } => {
                let is_friend = self
                    .guest(id)
                    .is_some_and(|guest| guest.account.friends.has(user));
                self.ask_to_join(id, guild, user, Place::Afar { is_friend }, now);
            }
            InvitationRequest::InviteHere(user) => {
                let room = self.whereabouts(id).map_or(0, |(room, _)| room);
                let open = self.open.get(&room);
                let guild = open.and_then(|open| Some(open.record.group.as_ref()?.id));
                let is_there = self
                    .connections
                    .get(&user)
                    .and_then(|&other| self.whereabouts(other))
                    .is_some_and(|(there, _)| there == room);
                let place = Place::Room { room, is_there };
                self.ask_to_join(id, guild.unwrap_or(0), user, place, now);
            }
            InvitationRequest::Answer(invitation, 0) => self.ask_about_joining(id, move |store| {
                News::Answered(affairs::accept(store, invitation, user, seconds))
            }),
            InvitationRequest::Answer(invitation, 1) => self.ask_about_joining(id, move |store| {
                News::Answered(affairs::reject(store, invitation, user))
            }),
            InvitationRequest::Answer(invitation, _) => self.tell(
                id,
                packet::result(Report {
                    invitation,
                    guild: 0,
                    deed: Deed::Reject,
                    outcome: Outcome::Nonsense,
                    is_there: true,
                    left: None,
                    group: None,
                }),
            ),
            InvitationRequest::RejectAll => self.ask_about_joining(id, move |store| {
                let (outcome, left) = affairs::reject_all(store, user);
                News::AllRejected(outcome, left)
            }),
            InvitationRequest::Cancel { guild, invitation } => {
                self.ask_about_joining(id, move |store| {
                    let (outcome, gone) = affairs::cancel(store, guild, invitation, actor);
                    News::Cancelled {
                        guild,
                        invitation,
                        outcome,
                        gone,
                    }
                });
            }
            InvitationRequest::Settings => self.ask_about_joining(id, move |store| {
                let (outcome, by) = affairs::settings(store, user);
                News::Settings(outcome, by)
            }),
            InvitationRequest::Set(by) => self.ask_about_joining(id, move |store| {
                let (outcome, by) = affairs::set(store, user, by);
                News::Settings(outcome, by)
            }),
            InvitationRequest::Search(search) => self.ask_about_joining(id, move |store| {
                News::Found(affairs::search(store, search, user, seconds))
            }),
        }
    }

    fn ask_about_joining(
        &self,
        id: ConnectionId,
        ask: impl FnOnce(&dyn crate::store::Store) -> News + Send + 'static,
    ) {
        self.at_guilds(id, move |store| {
            Ok(Some(guilds::News::Invitations(ask(store))))
        });
    }

    fn ask_to_join(&mut self, id: ConnectionId, guild: i32, user: i32, place: Place, now: Moment) {
        let Some(actor) = self.actor(id) else {
            return;
        };
        let name = self.guest(id).map(|guest| guest.account.name.clone());
        let by = Inviter {
            actor,
            name: name.unwrap_or_default(),
        };
        let whom = Invitee {
            user,
            place,
            is_rested: self.throttle.allows(actor.user, user, guild, now.instant),
        };
        self.ask_about_joining(id, move |store| {
            News::Asked(affairs::invite(store, guild, whom, &by, now.seconds()))
        });
    }

    /// Something has come of what somebody asked about joining groups.
    pub(super) fn invitation_moved(&mut self, id: ConnectionId, news: News, now: Moment) {
        match news {
            News::Asked(asked) => {
                if let Some((invitation, guild, count)) = &asked.invitation {
                    let (inviter, user) = (invitation.inviter, invitation.user);
                    self.throttle.note(inviter, user, guild.id, now.instant);
                    if let Some(&whom) = self.connections.get(&user) {
                        self.tell(whom, packet::invited(invitation, guild, *count));
                    }
                }
                self.tell(id, packet::sent(asked.guild, asked.user, asked.outcome));
            }
            News::Answered(answered) => self.invitation_answered(id, &answered, now),
            News::AllRejected(outcome, left) => self.tell(
                id,
                packet::result(Report {
                    invitation: 0,
                    guild: 0,
                    deed: Deed::RejectAll,
                    outcome,
                    is_there: false,
                    left,
                    group: None,
                }),
            ),
            News::Cancelled {
                guild,
                invitation,
                outcome,
                gone,
            } => {
                self.tell_withdrawn(gone);
                self.tell(
                    id,
                    packet::result(Report {
                        invitation,
                        guild,
                        deed: Deed::Cancel,
                        outcome,
                        is_there: matches!(outcome, Outcome::NotAllowed | Outcome::TryAgain),
                        left: None,
                        group: None,
                    }),
                );
            }
            News::Settings(outcome, by) => self.tell(id, packet::settings(outcome, by)),
            News::Found(found) => self.tell(id, packet::found(&found, &self.house.timezone)),
        }
    }

    fn invitation_answered(&mut self, id: ConnectionId, answered: &Answered, now: Moment) {
        let has_joined = answered.accepts && answered.outcome == Outcome::Done;
        let tie = has_joined.then_some(Tie::Member);
        if let Some(guild) = answered.group.as_ref().filter(|_| has_joined) {
            self.come_into(id, guild, now);
        }
        self.tell(
            id,
            packet::result(Report {
                invitation: answered.invitation,
                guild: answered.guild,
                deed: if answered.accepts {
                    Deed::Accept
                } else {
                    Deed::Reject
                },
                outcome: answered.outcome,
                is_there: answered.is_there,
                left: answered.left,
                group: answered.group.as_ref().map(|guild| (guild, tie)),
            }),
        );
    }

    /// Tells those who are in the hotel that they are not asked to join any more.
    pub(super) fn tell_withdrawn(&self, gone: impl IntoIterator<Item = Withdrawn>) {
        for gone in gone {
            if let Some(&id) = self.connections.get(&gone.user) {
                self.tell(id, packet::withdrawn(gone));
            }
        }
    }
}
