//! The badges people have, and those they wear.

use polaris_net::ConnectionId;

use super::ledger::MOVABLES;
use super::{Hotel, Message};
use crate::badge::packet;
use crate::session::InsigniaRequest;
use crate::shop::NewBadge;
use crate::store::{Desk, StoreError};

/// Something has become of somebody's badges.
#[derive(Debug)]
pub enum News {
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

impl Hotel {
    /// Tells somebody which badges they have, once what is on its way to the database is there.
    pub(super) fn show_badges(&self, id: ConnectionId) {
        self.see_to_insignia(id, InsigniaRequest::All);
    }

    /// Has whoever sees somebody know what they wear now.
    fn show_worn(&self, id: ConnectionId, user: i32) {
        self.ask_then(
            MOVABLES,
            move |store| store.insignia_worn(user),
            move |hotel, worn, _| match worn {
                Ok(worn) => hotel.show_insignia(id, user, &worn),
                Err(error) => tracing::error!(user, %error, "nobody knows which badges they wear"),
            },
        );
    }

    /// Something has become of somebody's badges.
    pub(super) fn badges_moved(&mut self, news: News) {
        match news {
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
            self.show_worn(id, user);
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
