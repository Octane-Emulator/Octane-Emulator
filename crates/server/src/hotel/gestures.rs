//! Dancing, waving, holding up signs, and respecting people.

use std::time::Duration;

use polaris_game::{Command, Gesture, Goal, Step, VisitId};
use polaris_net::ConnectionId;

use super::entrance::key;
use super::{Hotel, Moment};
use crate::account::packet as account_packet;
use crate::purse::{Booking, Currency, Name};
use crate::rcon::order::Respects;
use crate::respect::{
    LAST_SIGN, Refilled, Replenished, is_action, is_action_of_club, is_dance, is_dance_of_club,
    packet,
};
use crate::session::GestureRequest;
use crate::store::StoreError;

/// How long the hotel waits before it looks again whether a day is over, however short one is.
const LOOKS_AGAIN: Duration = Duration::from_secs(10);

impl Hotel {
    /// Somebody does something for the others to see.
    pub(super) fn gesture(&mut self, id: ConnectionId, request: GestureRequest, now: Moment) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let is_in_club = guest.account.is_in_club(now.seconds());
        let (user, left) = (guest.account.id, guest.account.respect.for_people);
        match request {
            GestureRequest::Dance(dance) => {
                if is_dance(dance) && (is_in_club || !is_dance_of_club(dance)) {
                    self.act(id, |visit| Command::Gesture(visit, Gesture::Dance(dance)));
                }
            }
            GestureRequest::Act(action) => {
                if is_action(action) && (is_in_club || !is_action_of_club(action)) {
                    self.act(id, |visit| Command::Gesture(visit, Gesture::Act(action)));
                }
            }
            GestureRequest::Sign(sign) => {
                if let Some(sign) = u8::try_from(sign).ok().filter(|&sign| sign <= LAST_SIGN) {
                    self.act(id, |visit| Command::Gesture(visit, Gesture::Sign(sign)));
                }
            }
            GestureRequest::Settle(sits) => {
                self.act(id, |visit| Command::Gesture(visit, Gesture::Settle(sits)));
            }
            GestureRequest::Respect(whom) => {
                if whom != user && left > 0 {
                    self.act(id, |visit| Command::WantToRespect(visit, whom));
                }
            }
            GestureRequest::Replenish => self.replenish(id),
            GestureRequest::Tags(unit) => self.act(id, |visit| Command::AskTags(visit, unit)),
        }
    }

    /// Somebody respects somebody who is in the room with them, if they still may. Since they asked they may have
    /// respected others.
    pub(super) fn respects(&mut self, room: i32, by: VisitId, whom: VisitId, now: Moment) {
        let id_of = |visit| self.visits.get(&visit).map(|visit| visit.id);
        let Some((giver, taker)) = id_of(by).zip(id_of(whom)) else {
            return;
        };
        let taker = self.guest(taker).map(|guest| guest.account.id);
        let Some((taker, guest)) = taker.zip(self.guest_mut(giver)) else {
            return;
        };
        let left = &mut guest.account.respect.for_people;
        if *left <= 0 {
            return;
        }
        *left -= 1;
        let giver = guest.account.id;
        let Some(guest) = self.guest_called(taker) else {
            return;
        };
        let received = &mut guest.account.respect.received;
        *received = received.saturating_add(1);
        let received = *received;

        self.tell_room(room, Command::Respected(by, taker, received));
        let one_given = Respects {
            given: 1,
            received: 0,
            left: -1,
        };
        let one_received = Respects {
            given: 0,
            received: 1,
            left: 0,
        };
        for (user, respects) in [(giver, one_given), (taker, one_received)] {
            self.desk.note(key(user), "a respect", move |store| {
                store.add_respects(user, respects).map(drop)
            });
        }
        self.achieve(giver, "RespectGiven", Step::By(1));
        self.achieve(taker, "RespectEarned", Step::By(1));
        self.strive(giver, Goal::GiveRespect, now);
    }

    /// Somebody buys their respects back.
    fn replenish(&self, id: ConnectionId) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let account = &guest.account;
        let costs = self.house.respect.costs;
        let is_free = costs <= 0;
        let can_pay = account.purse.amount(Currency::DUCKETS) >= costs && !account.is_safety_locked;
        if account.respect.replenishes_left <= 0 || !(is_free || can_pay) {
            return;
        }
        let (user, to) = (account.id, self.house.respect.daily.for_people);
        let reason = "economy.respect.replenish";
        let price = (!is_free).then(|| Booking {
            name: Name::New(format!("respect_replenish:{user}"), String::new()),
            ..Booking::grant(user, Currency::DUCKETS, costs.saturating_neg(), reason)
        });
        self.ask_then(
            key(user),
            move |store| store.replenish(user, to, price.as_ref()),
            move |hotel, done, now| hotel.replenished(id, (user, to), done, now),
        );
    }

    fn replenished(
        &mut self,
        id: ConnectionId,
        (user, to): (i32, i32),
        done: Result<Option<Replenished>, StoreError>,
        now: Moment,
    ) {
        let paid = match done {
            Ok(Some(paid)) => paid,
            Ok(None) => return,
            Err(error) => {
                tracing::error!(user, %error, "nobody has the respects back that they wanted");
                return;
            }
        };
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let respect = &mut guest.account.respect;
        respect.for_people = to;
        respect.replenishes_left = respect.replenishes_left.saturating_sub(1);
        if let Some(line) = paid {
            let costs = line
                .after
                .saturating_sub(guest.account.purse.amount(Currency::DUCKETS));
            self.settle_price(id, vec![(Currency::DUCKETS, costs, line)]);
        }
        self.show_themselves(user);
        self.strive(user, Goal::ReplenishRespect, now);
    }

    /// Somebody wants to know what this user says of themselves, who goes by this number in the room.
    pub(super) fn tell_tags(&self, visit: VisitId, unit: i32, user: i32) {
        let Some(id) = self.visits.get(&visit).map(|visit| visit.id) else {
            return;
        };
        self.ask_then(
            key(user),
            move |store| store.own_tags(user),
            move |hotel, tags, _| match tags {
                Ok(tags) => hotel.tell(id, packet::tags(unit, &tags.unwrap_or_default())),
                Err(error) => {
                    tracing::error!(user, %error, "nobody knows what they say of themselves");
                }
            },
        );
    }

    /// Asks whether everybody is to have their day's worth of respects again, if it is time to look.
    pub(super) fn begin_day(&mut self, now: Moment) {
        if self.day_ends_at.is_none_or(|at| at > now.instant) {
            return;
        }
        // Until it is answered it is not asked again.
        self.day_ends_at = None;
        let (daily, every) = (self.house.respect.daily, self.house.respect.every);
        self.ask_then(
            key(0),
            move |store| store.refill(daily, every, now.seconds()),
            Self::day_begun,
        );
    }

    fn day_begun(&mut self, refilled: Result<Refilled, StoreError>, now: Moment) {
        let wait = match refilled {
            Ok(refilled) => {
                let least = if refilled.is_new {
                    self.refill();
                    LOOKS_AGAIN
                } else {
                    Duration::ZERO
                };
                let ends = refilled.at.saturating_add(self.house.respect.every);
                let left = ends.saturating_sub(now.seconds()).saturating_add(1);
                Duration::from_secs(u64::try_from(left).unwrap_or_default()).max(least)
            }
            Err(error) => {
                tracing::error!(%error, "it is not known whether anybody is to have their respects again");
                LOOKS_AGAIN
            }
        };
        self.day_ends_at = now.instant.checked_add(wait);
    }

    /// Everybody who is here has their day's worth again.
    fn refill(&mut self) {
        let daily = self.house.respect.daily;
        let ids: Vec<ConnectionId> = self.connections.values().copied().collect();
        for id in ids {
            let Some(guest) = self.guest_mut(id) else {
                continue;
            };
            let respect = &mut guest.account.respect;
            respect.for_people = daily.for_people;
            respect.for_pets = daily.for_pets;
            respect.replenishes_left = daily.replenishes;
            if let Some(guest) = self.guest(id) {
                self.tell(id, account_packet::user_data(&guest.account, &self.house));
            }
        }
    }
}
