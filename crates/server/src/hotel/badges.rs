//! The badges people have, and those they wear.

use std::sync::Arc;

use polaris_net::ConnectionId;

use super::entrance::key;
use super::ledger::MOVABLES;
use super::{Hotel, Message};
use crate::badge::{Badge, Owners, WORN, packet, put_on};
use crate::session::BadgeRequest;
use crate::shop::NewBadge;
use crate::store::{Desk, StoreError};

/// Something has become of somebody's badges.
#[derive(Debug)]
pub enum News {
    /// How many people have each badge, for a client that is to be told of some.
    Counted {
        /// Of which it is to be told.
        subject: Subject,
        /// How many.
        owners: Arc<Owners>,
    },
    /// Somebody has a badge they did not have, or cannot have it.
    Awarded {
        /// Who.
        user: i32,
        /// Its code.
        code: String,
        /// The badge.
        badge: Result<Option<NewBadge>, StoreError>,
    },
    /// Somebody has a badge no longer.
    Taken {
        /// Who.
        user: i32,
        /// Its code.
        code: String,
        /// Whether that is written down.
        taken: Result<(), StoreError>,
    },
}

/// Badges somebody is to be told of.
#[derive(Debug)]
pub enum Subject {
    /// Whoever is on a connection, of all they have.
    All(ConnectionId),
    /// Whoever is on a connection, of those that a user wears.
    WornBy(ConnectionId, i32, Vec<Badge>),
    /// Everybody who sees them, of those that a user wears.
    Everybody(i32),
}

impl Hotel {
    /// Somebody wants something with badges.
    pub(super) fn see_to_badges(&mut self, id: ConnectionId, request: BadgeRequest) {
        match request {
            BadgeRequest::All => self.show_badges(id),
            BadgeRequest::WornBy(user) => self.show_worn_badges(id, user),
            BadgeRequest::Wear(wanted) => self.wear_badges(id, &wanted),
        }
    }

    /// Tells somebody which badges they have.
    pub(super) fn show_badges(&self, id: ConnectionId) {
        if let Some(guest) = self.guest(id) {
            self.count_owners(guest.account.id, Subject::All(id));
        }
    }

    fn show_worn_badges(&self, id: ConnectionId, user: i32) {
        if user <= 0 {
            return;
        }
        let there = self.connections.get(&user);
        if let Some(guest) = there.and_then(|&there| self.guest(there)) {
            return self.count_owners(user, Subject::WornBy(id, user, guest.worn_badges()));
        }
        let tally = self.badge_tally.clone();
        self.desk.ask(
            key(user),
            move |store| Ok((store.badges_worn_by(user)?, tally.owners(store))),
            move |found| {
                let (worn, owners) = found.unwrap_or_else(|error| {
                    tracing::error!(user, %error, "nobody knows which badges they wear");
                    Default::default()
                });
                Message::Badges(News::Counted {
                    subject: Subject::WornBy(id, user, worn),
                    owners,
                })
            },
        );
    }

    /// Somebody wears these from now on, and no others.
    fn wear_badges(&mut self, id: ConnectionId, wanted: &[(i32, String)]) {
        if wanted.iter().any(|(slot, _)| !(1..=WORN).contains(slot)) {
            return;
        }
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let user = guest.account.id;
        let worn = put_on(&guest.account.badges, wanted);
        let mut moved = Vec::new();
        for badge in &mut guest.account.badges {
            let is_at = worn.iter().find(|worn| worn.id == badge.id);
            let slot = is_at.map_or(0, |worn| worn.slot);
            if badge.slot != slot {
                badge.slot = slot;
                moved.push(badge.clone());
            }
        }
        guest.pin_badges();
        if !moved.is_empty() {
            self.desk
                .note(MOVABLES, "which badges somebody wears", move |store| {
                    store.wear_badges(user, &moved)
                });
        }
        self.count_owners(user, Subject::Everybody(user));
    }

    /// Has it counted how many people have each badge, before somebody is told of some.
    fn count_owners(&self, user: i32, subject: Subject) {
        let tally = self.badge_tally.clone();
        self.desk.ask(
            key(user),
            move |store| Ok(tally.owners(store)),
            move |owners| {
                let owners = owners.unwrap_or_default();
                Message::Badges(News::Counted { subject, owners })
            },
        );
    }

    /// Something has become of somebody's badges.
    pub(super) fn badges_moved(&mut self, news: News) {
        match news {
            News::Counted { subject, owners } => {
                self.tell_badges(subject, &owners);
            }
            News::Awarded { user, code, badge } => {
                match badge {
                    Ok(Some(badge)) => self.badge_given(user, &badge),
                    Ok(None) => {}
                    Err(error) => tracing::error!(user, %error, "a badge is not given"),
                }
                self.settle_badge(user, &code);
            }
            News::Taken { user, code, taken } => {
                if let Err(error) = taken {
                    tracing::error!(user, %error, "a badge is not taken");
                } else {
                    self.badge_taken(user, &code);
                }
                self.settle_badge(user, &code);
            }
        }
    }

    fn badge_taken(&mut self, user: i32, code: &str) {
        let guest = self.guest_called(user);
        let is_gone = guest.is_some_and(|guest| guest.lose_badge(code));
        if is_gone && let Some(&id) = self.connections.get(&user) {
            self.show_badges(id);
            self.count_owners(user, Subject::Everybody(user));
        }
    }

    /// Goes on with what is to become of a badge. Once that is nothing, rooms go by whether somebody has it.
    fn settle_badge(&mut self, user: i32, code: &str) {
        if self.handouts.badge_turned(&self.desk, user, code)
            && let Some(guest) = self.guest_called(user)
            && let Some(pocket) = guest.account.purse.shown_in()
        {
            pocket.settle_badge(code);
        }
    }

    fn tell_badges(&self, subject: Subject, owners: &Owners) {
        match subject {
            Subject::All(id) => {
                if let Some(guest) = self.guest(id) {
                    self.tell(id, packet::all(&guest.account.badges, owners));
                }
            }
            Subject::WornBy(id, user, badges) => {
                self.tell(id, packet::worn(user, &badges, owners));
            }
            Subject::Everybody(user) => {
                let Some(&id) = self.connections.get(&user) else {
                    return;
                };
                let Some(worn) = self.guest(id).map(super::Guest::worn_badges) else {
                    return;
                };
                let room = self.whereabouts(id).map(|(room, _)| room);
                let seen_by = room.map_or_else(|| vec![id], |room| self.people_in(room));
                for other in seen_by {
                    self.tell(other, packet::worn(user, &worn, owners));
                }
            }
        }
    }

    /// Somebody has a badge they did not have.
    pub(super) fn badge_given(&mut self, user: i32, badge: &NewBadge) {
        if let Some(&id) = self.connections.get(&user) {
            self.badge_here(id, badge, "");
        }
    }

    /// The same for whoever is on a connection, from somebody.
    pub(super) fn badge_here(&mut self, id: ConnectionId, badge: &NewBadge, giver: &str) {
        if let Some(guest) = self.guest_mut(id) {
            guest.gain_badge(badge.into());
            self.tell(id, packet::from(badge, giver));
        }
    }
}

/// Has somebody get a badge, unless they have it, or takes it from them.
pub(super) fn ask_for_badge(desk: &Desk, user: i32, code: String, is_given: bool) {
    let asked = code.clone();
    if is_given {
        desk.ask(
            MOVABLES,
            move |store| store.award_badge(user, &asked),
            move |badge| Message::Badges(News::Awarded { user, code, badge }),
        );
    } else {
        desk.ask(
            MOVABLES,
            move |store| store.take_badge(user, &asked),
            move |taken| Message::Badges(News::Taken { user, code, taken }),
        );
    }
}
