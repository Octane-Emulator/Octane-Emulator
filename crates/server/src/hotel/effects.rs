//! The effects people have, some of them from furniture.

use std::time::Duration;

use polaris_game::{Command, Endowment, Order, VisitId};
use polaris_net::ConnectionId;

use super::ledger::MOVABLES;
use super::{Hotel, Message, Moment};
use crate::effect::{Gift, Given, Owned, packet};
use crate::session::EffectRequest;
use crate::shop::notice;
use crate::store::StoreError;

/// Somebody was to have an effect.
#[derive(Debug)]
pub struct Endowing {
    visit: VisitId,
    user: i32,
    room: i32,
    endowment: Endowment,
    given: Result<Given, StoreError>,
}

impl Hotel {
    /// Something in a room lets somebody have an effect.
    pub(super) fn endow(&mut self, visit: VisitId, endowment: Endowment, now: Moment) {
        self.end_effects(now);
        let Some(known) = self.visits.get(&visit) else {
            return;
        };
        let room = known.room;
        let Some(guest) = self.guest(known.id) else {
            if let Some(item) = endowment.from {
                self.tell_room(room, Command::Spent(item, false));
            }
            return;
        };
        if let Some(item) = endowment.from {
            // What is in a box is only worn, and by nobody who has it already.
            if guest.closet.find(endowment.effect).is_none() {
                self.tell_room(room, Command::Endow(visit, endowment));
                return;
            }
            self.tell_room(room, Command::Spent(item, false));
            self.notify(
                known.id,
                self.texts.say(
                    "furniture.effectbox.already_owned",
                    "You already have this effect, so the box stays closed.",
                ),
            );
            return;
        }
        let user = guest.account.id;
        let gift = Gift {
            user,
            effect: endowment.effect,
            lasts: endowment.lasts,
            now: now.seconds(),
        };
        self.desk.ask(
            MOVABLES,
            move |store| store.give_effect(&gift),
            move |given| {
                Message::Endowed(Endowing {
                    visit,
                    user,
                    room,
                    endowment,
                    given,
                })
            },
        );
    }

    /// It is written down.
    pub(super) fn endowed(&mut self, endowing: Endowing, now: Moment) {
        let Endowing {
            visit,
            user,
            room,
            endowment,
            given,
        } = endowing;
        let Endowment { effect, lasts, .. } = endowment;
        let given = match given {
            Ok(given) => given,
            Err(error) => {
                tracing::error!(user, effect, %error, "somebody does not get an effect");
                return;
            }
        };
        let id = self.connections.get(&user).copied();
        let (lasts, left) = match given {
            Given::New => (lasts, lasts),
            Given::Known { lasts, left } => (lasts, left),
        };
        if let Some(guest) = self.guest_called(user) {
            // It has been going since what it lasts and what is left of that differ by.
            let gone_by = i64::from(lasts.saturating_sub(left));
            guest
                .closet
                .add(effect, lasts, Some(now.seconds().saturating_sub(gone_by)));
            guest.closet.wear(effect);
            guest.effect = 0;
        }
        self.await_effects(now);
        if let Some(id) = id.filter(|_| given == Given::New) {
            self.tell(id, notice::effect(effect, lasts));
        }
        let worn = Endowment {
            effect,
            lasts: left,
            from: None,
        };
        self.tell_room(room, Command::Endow(visit, worn));
        if let Some(id) = id {
            self.tell(id, packet::worn(effect, lasts));
        }
    }

    /// Somebody does something with an effect they have.
    pub(super) fn with_effect(&mut self, id: ConnectionId, request: EffectRequest, now: Moment) {
        self.end_effects(now);
        // Whoever plays wears the effect of their team.
        let plays = self
            .visits
            .values()
            .any(|visit| visit.id == id && visit.plays);
        if plays && !matches!(request, EffectRequest::Begin(_)) {
            return;
        }
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let user = guest.account.id;
        let (effect, puts_on) = match request {
            EffectRequest::Begin(effect) => (effect, false),
            EffectRequest::Wear(effect) => (effect, true),
            EffectRequest::TakeOff => {
                guest.closet.wear(0);
                guest.effect = 0;
                self.have(id, Order::Wear(0));
                return;
            }
        };
        if guest.closet.find(effect).is_none() {
            return;
        }
        let begun = guest.closet.begin(effect, now.seconds());
        let owned = guest.closet.find(effect);
        if puts_on {
            guest.closet.wear(effect);
            guest.effect = 0;
        }
        if begun.is_some() {
            let at = now.seconds();
            self.desk
                .note(MOVABLES, "an effect that begins", move |store| {
                    store.begin_effect(user, effect, at)
                });
            self.await_effects(now);
        }
        if let Some(owned) = owned.filter(|_| puts_on) {
            let worn = Endowment {
                effect,
                lasts: owned.left(now.seconds()),
                from: None,
            };
            self.act(id, |visit| Command::Endow(visit, worn));
            self.tell(id, packet::worn(effect, owned.lasts));
        }
    }

    /// Tells people what of their effects is over, and has that written down.
    pub(super) fn end_effects(&mut self, now: Moment) {
        if self.effects_at.is_none_or(|at| now.instant < at) {
            return;
        }
        let ids: Vec<ConnectionId> = self.connections.values().copied().collect();
        for id in ids {
            let Some(guest) = self.guest_mut(id) else {
                continue;
            };
            let over = guest.closet.end(now.seconds());
            let user = guest.account.id;
            for owned in &over {
                self.tell(id, packet::over(owned.effect));
            }
            self.write_down_ends(user, over);
        }
        self.await_effects(now);
    }

    /// Has it written down which effects of somebody are over.
    pub(super) fn write_down_ends(&self, user: i32, over: Vec<Owned>) {
        for owned in over {
            self.desk
                .note(MOVABLES, "an effect that is over", move |store| {
                    store.end_effect(user, owned.effect, owned.since)
                });
        }
    }

    /// Finds out when the next effect of anybody is over.
    pub(super) fn await_effects(&mut self, now: Moment) {
        let ids = self.connections.values();
        let ends = ids.filter_map(|&id| self.guest(id)?.closet.next_end());
        self.effects_at = ends.min().and_then(|end| {
            let left = u64::try_from(end.saturating_sub(now.seconds())).unwrap_or(0);
            now.instant.checked_add(Duration::from_secs(left))
        });
    }
}
