//! Which badges people have, and which they wear.

use std::collections::HashMap;

use polaris_game::Goal;
use polaris_net::ConnectionId;

use super::entrance::key;
use super::{Hotel, Moment};
use crate::achievement::Worn;
use crate::achievement::packet::worn;
use crate::insignia::records::InsigniaRecords;
use crate::insignia::{Insignia, Outcome, packet};
use crate::session::InsigniaRequest;
use crate::store::StoreError;

/// What asks who has how many badges, at the desk.
const DECORATED: u64 = u64::MAX - 4;
/// For how many seconds that is known.
const KNOWN_FOR: i64 = 60;

/// How everybody stands by the badges they have, as it was a while ago.
#[derive(Debug, Default)]
pub(super) struct Decorated {
    places: HashMap<i32, i32>,
    known_until: i64,
}

impl Decorated {
    /// At which place somebody is, from 1, if they have a badge and that is known.
    pub(super) fn place(&self, user: i32) -> Option<i32> {
        self.places.get(&user).copied()
    }
}

impl Hotel {
    /// Asks how everybody stands by their badges, unless that is known. Nobody waits for it.
    pub(super) fn look_up_decorated(&mut self, now: Moment) {
        if self.decorated.known_until > now.seconds() {
            return;
        }
        self.decorated.known_until = now.seconds().saturating_add(KNOWN_FOR);
        self.ask_then(
            DECORATED,
            InsigniaRecords::most_decorated,
            move |hotel, people, _| match people {
                Ok(people) => hotel.decorated.places = people.into_iter().zip(1..).collect(),
                Err(error) => {
                    tracing::error!(%error, "nobody can say who has the most badges");
                }
            },
        );
    }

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
            InsigniaRequest::ThrowAway(code) => self.throw_insignia_away(id, user, code),
            InsigniaRequest::Wear(None) | InsigniaRequest::Worn(_) | InsigniaRequest::One(_) => {}
        }
    }

    /// Does away with a badge of somebody's, if they have it.
    fn throw_insignia_away(&self, id: ConnectionId, user: i32, code: String) {
        self.ask_then(
            key(user),
            move |store| {
                let has = |badge: &Insignia| badge.code.eq_ignore_ascii_case(&code);
                let Some(badge) = store.insignia(user)?.into_iter().find(has) else {
                    return Ok(None);
                };
                store.strip_insignia(user, std::slice::from_ref(&badge.code))?;
                Ok(Some((
                    badge.code,
                    store.insignia(user)?,
                    store.insignia_worn(user)?,
                )))
            },
            move |hotel, left, _| match left {
                Ok(Some((gone, all, worn))) => {
                    if let Some(guest) = hotel.guest_mut(id) {
                        guest.lose_badge(&gone);
                    }
                    hotel.tell(id, packet::all(&all));
                    hotel.show_insignia(id, user, &worn);
                }
                Ok(None) => {}
                Err(error) => tracing::error!(user, %error, "a badge is not thrown away"),
            },
        );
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
        if let Some(guest) = self.guest_mut(id) {
            guest.wear_badges(&outcome.worn);
        }
        if outcome.is_new {
            self.strive(user, Goal::WearBadge, now);
        }
        self.show_insignia(id, user, &outcome.worn);
    }

    /// Whoever is where somebody is sees what they wear, or they alone do when they are nowhere.
    pub(super) fn show_insignia(&self, id: ConnectionId, user: i32, badges: &[Worn]) {
        let told = worn(user, badges);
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
