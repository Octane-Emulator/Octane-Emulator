//! Which badges people have, and which they wear.

use polaris_game::Goal;
use polaris_net::ConnectionId;

use super::entrance::key;
use super::{Hotel, Moment};
use crate::achievement::packet::worn;
use crate::insignia::{Outcome, packet};
use crate::session::InsigniaRequest;
use crate::store::StoreError;

impl Hotel {
    /// Somebody wants something with badges.
    pub(super) fn see_to_insignia(&self, id: ConnectionId, request: InsigniaRequest) {
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        match request {
            InsigniaRequest::All => self.ask_then(
                key(user),
                move |store| store.insignia(user),
                move |hotel, badges, _| match badges {
                    Ok(badges) => hotel.tell(id, packet::all(&badges)),
                    Err(error) => {
                        tracing::error!(%error, "nobody can say which badges somebody has");
                    }
                },
            ),
            InsigniaRequest::Wear(Some(choice)) => self.ask_then(
                key(user),
                move |store| store.wear_insignia(user, &choice),
                move |hotel, outcome, now| hotel.insignia_worn(user, outcome, now),
            ),
            InsigniaRequest::Worn(whom) if whom > 0 => self.ask_then(
                key(whom),
                move |store| store.insignia_worn(whom),
                move |hotel, badges, _| match badges {
                    Ok(badges) => hotel.tell(id, worn(whom, &badges)),
                    Err(error) => {
                        tracing::error!(%error, "nobody can say which badges somebody wears");
                    }
                },
            ),
            InsigniaRequest::One(code) if !code.is_empty() => {
                let which = code.clone();
                self.ask_then(
                    key(user),
                    move |store| store.insignia_of(user, &which),
                    move |hotel, found, _| match found {
                        Ok((own, owners)) => hotel.tell(id, packet::one(own, &code, owners)),
                        Err(error) => {
                            tracing::error!(%error, "nobody can say how rare a badge is");
                        }
                    },
                );
            }
            InsigniaRequest::Wear(None) | InsigniaRequest::Worn(_) | InsigniaRequest::One(_) => {}
        }
    }

    /// Somebody wears other badges now.
    fn insignia_worn(&mut self, user: i32, outcome: Result<Outcome, StoreError>, now: Moment) {
        let outcome = match outcome {
            Ok(outcome) => outcome,
            Err(error) => {
                tracing::error!(%error, "somebody could not put on their badges");
                return;
            }
        };
        let Some(id) = self.here(user) else {
            return;
        };
        if outcome.is_new {
            self.strive(user, Goal::WearBadge, now);
        }
        let told = worn(user, &outcome.worn);
        match self.guest(id).and_then(|guest| guest.stay()) {
            Some(stay) => self.tell_each(self.people_in(stay.room), &told),
            None => self.tell(id, told),
        }
    }

    /// Has somebody who comes in lose the badges of ranks that are not theirs.
    pub(super) fn strip_of_ranks(&self, id: ConnectionId) {
        let Some(account) = self.guest(id).map(|guest| &guest.account) else {
            return;
        };
        let badges = self.ranks.iter().map(|rank| &rank.badge);
        let codes: Vec<String> = badges
            .filter(|code| !code.is_empty() && **code != account.rank.badge)
            .cloned()
            .collect();
        let user = account.id;
        if !codes.is_empty() {
            self.desk.note(
                key(user),
                "which badges of ranks somebody has",
                move |store| store.strip_insignia(user, &codes),
            );
        }
    }
}
