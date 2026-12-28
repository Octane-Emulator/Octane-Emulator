//! Spinning the wheel of fortune, and looking after it. See [`wheel`](crate::wheel).

use polaris_net::ConnectionId;

use super::entrance::key;
use super::{Hotel, Moment};
use crate::furniture::packet::{BADGE, items_are_new, out_of_date, things_are_new};
use crate::prize::luck;
use crate::purse::Booking;
use crate::session::WheelRequest;
use crate::shop::{NewBadge, Receipt, notice};
use crate::store::{Store, StoreError};
use crate::wheel::{Balance, GIVER, MOST_SPINS, Slice, Spin, Winner, day, packet};

/// The key at the desk for what is on the wheel.
const SLICES: u64 = u64::MAX - 3;
/// Whoever holds this looks after the wheel.
const MANAGES: &str = "acc_wheeladmin";

/// How often somebody can spin, or not at all while nobody knows.
pub(super) fn known(store: &dyn Store, (user, day, free): (i32, i32, i32)) -> Balance {
    let balance = store.wheel_balance(user, day, free);
    balance.unwrap_or_else(|error| {
        tracing::error!(user, %error, "it is not known how often somebody can spin");
        Balance::default()
    })
}

impl Hotel {
    /// A client asks something about the wheel.
    pub(super) fn use_wheel(&mut self, id: ConnectionId, request: WheelRequest, now: Moment) {
        let manages = self
            .guest(id)
            .is_some_and(|guest| guest.account.rank.holds(MANAGES));
        match request {
            WheelRequest::Slices if manages => {
                self.tell(id, packet::slices(&self.wheel.slices));
            }
            WheelRequest::Put(Some(slices)) if manages => self.put_slices(id, slices, now),
            WheelRequest::Open if self.house.wheel.is_on => self.open_wheel(id, now),
            WheelRequest::Spin if self.house.wheel.is_on => self.spin_wheel(id, now),
            WheelRequest::Buy if self.house.wheel.is_on => self.buy_spin(id, now),
            _ => {}
        }
    }

    /// Who somebody is, which day it is and how often they can spin on it for nothing.
    fn spinner(&self, id: ConnectionId, now: Moment) -> Option<(i32, i32, i32)> {
        let user = self.guest(id)?.account.id;
        Some((user, day(now.seconds()), self.house.wheel.free))
    }

    pub(super) fn tell_wheel(&self, id: ConnectionId, balance: Balance) {
        let (care, slices) = (&self.house.wheel, &self.wheel.slices);
        self.tell(id, packet::wheel(balance, care, slices, &self.catalogue));
    }

    fn tell_winners(&self, id: ConnectionId) {
        self.tell(id, packet::winners(self.wheel.winners.iter()));
    }

    /// Has something looked up or done for somebody at the wheel, after whatever else is being done for them.
    fn ask_about_wheel<T: Send + 'static>(
        &self,
        user: i32,
        work: impl FnOnce(&dyn Store) -> T + Send + 'static,
        then: impl FnOnce(&mut Self, T, Moment) + Send + 'static,
    ) {
        self.ask_then(
            key(user),
            move |store| Ok(work(store)),
            move |hotel, answer: Result<T, StoreError>, now| {
                if let Ok(answer) = answer {
                    then(hotel, answer, now);
                }
            },
        );
    }

    fn open_wheel(&self, id: ConnectionId, now: Moment) {
        let Some(who) = self.spinner(id, now) else {
            return;
        };
        self.ask_about_wheel(
            who.0,
            move |store| known(store, who),
            move |hotel, balance, _| {
                hotel.tell_wheel(id, balance);
                hotel.tell_winners(id);
            },
        );
    }

    /// Somebody spins. Where the wheel stops is known before it is known whether they can, and forgotten if not.
    fn spin_wheel(&self, id: ConnectionId, now: Moment) {
        let Some(who) = self.spinner(id, now) else {
            return;
        };
        let Some(guest) = self.guest(id) else { return };
        let Some(slice) = self.wheel.turn(luck()) else {
            self.ask_about_wheel(
                who.0,
                move |store| known(store, who),
                move |hotel, balance, _| hotel.tell_wheel(id, balance),
            );
            return;
        };
        let winner = Winner {
            name: guest.account.name.clone(),
            figure: guest.account.figure.clone(),
            label: slice.label.clone(),
        };
        let (user, day, free) = who;
        let spin = Spin {
            user,
            day,
            free,
            gift: slice.gift(user, &self.catalogue),
            now: now.seconds(),
        };
        let stop = slice.id;
        self.ask_about_wheel(
            user,
            move |store| {
                let outcome = store.spin_wheel(&spin).unwrap_or_else(|error| {
                    tracing::error!(user, %error, "a spin of the wheel is undone");
                    (known(store, who), None)
                });
                if outcome.1.is_some()
                    && let Err(error) = store.note_winner(user, &winner, spin.now)
                {
                    tracing::error!(user, %error, "it is not written down who has won");
                }
                (outcome, winner)
            },
            move |hotel, ((balance, receipt), winner), now| {
                let Some(receipt) = receipt else {
                    hotel.tell_wheel(id, balance);
                    return;
                };
                hotel.wheel.won(winner);
                hotel.hand_winnings(id, receipt, now);
                hotel.tell(id, packet::stopped(stop));
                hotel.tell_wheel(id, balance);
                hotel.tell_winners(id);
            },
        );
    }

    /// Somebody has what they have won.
    fn hand_winnings(&mut self, id: ConnectionId, receipt: Receipt, now: Moment) {
        let items = self.catalogue.items(receipt.furniture, now.seconds());
        self.studio.show(items.iter().map(|item| &item.definition));
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let user = guest.account.id;
        for (currency, _, line) in &receipt.paid {
            guest.account.purse.settle(*currency, line);
        }
        let new: Vec<_> = items.iter().map(|item| item.id).collect();
        for item in items {
            guest.furniture.add(item);
        }
        for (currency, amount, _) in receipt.paid {
            self.tell_balance(user, currency, amount);
        }
        if !new.is_empty() {
            self.tell(id, items_are_new(new.into_iter()));
            self.tell(id, out_of_date());
        }
        self.tell_new_badges(id, &receipt.badges, GIVER);
    }

    /// Tells somebody of badges they have just been given by somebody of this name.
    pub(super) fn tell_new_badges(&self, id: ConnectionId, badges: &[NewBadge], giver: &str) {
        let received = self.texts.say(
            "commands.generic.cmd_badge.received",
            "Yahoooo! You've received a badge!",
        );
        for badge in badges {
            self.tell(id, notice::badge_from(badge, giver));
            self.tell(id, things_are_new(&[(BADGE, vec![badge.id])]));
            self.tell(id, notice::badge_notice(&badge.code, &received));
        }
    }

    /// Somebody pays to spin once more. Whether they can or not, they are told how often they can.
    fn buy_spin(&self, id: ConnectionId, now: Moment) {
        let Some(who) = self.spinner(id, now) else {
            return;
        };
        let Some(guest) = self.guest(id) else { return };
        let (user, day, free) = who;
        let (costs, currency) = (self.house.wheel.costs, self.house.wheel.currency);
        let is_rich = costs > 0 && guest.account.purse.amount(currency) >= costs;
        if !is_rich || guest.account.is_safety_locked {
            self.ask_about_wheel(
                user,
                move |store| known(store, who),
                move |hotel, balance, _| {
                    // They hear of the lock only if there is nothing else in the way.
                    if is_rich && balance.extra < MOST_SPINS {
                        hotel.is_locked(id);
                    }
                    hotel.tell_wheel(id, balance);
                },
            );
            return;
        }
        let reason = if currency == crate::purse::Currency::CREDITS {
            "economy.api.credits"
        } else {
            "economy.api.currency"
        };
        let booking = Booking::grant(user, currency, costs.saturating_neg(), reason);
        self.ask_about_wheel(
            user,
            move |store| {
                store.buy_spin(&booking, day, free).unwrap_or_else(|error| {
                    tracing::error!(user, %error, "nobody has paid to spin the wheel");
                    (known(store, who), None)
                })
            },
            move |hotel, (balance, paid), _| {
                if let Some(paid) = paid {
                    if let Some(guest) = hotel.guest_mut(id) {
                        guest.account.purse.settle(currency, &paid);
                    }
                    hotel.tell_price(id, currency, costs.saturating_neg());
                }
                hotel.tell_wheel(id, balance);
            },
        );
    }

    /// Somebody who looks after the wheel puts these on it.
    fn put_slices(&self, id: ConnectionId, slices: Vec<Slice>, now: Moment) {
        let Some(who) = self.spinner(id, now) else {
            return;
        };
        self.ask_then(
            SLICES,
            move |store| Ok((store.put_slices(&slices), known(store, who))),
            move |hotel, answer: Result<_, StoreError>, _| {
                let Ok((slices, balance)) = answer else {
                    return;
                };
                match slices {
                    Ok(slices) => hotel.wheel.slices = slices,
                    Err(error) => tracing::error!(%error, "the wheel stays as it was"),
                }
                hotel.tell(id, packet::slices(&hotel.wheel.slices));
                hotel.tell_wheel(id, balance);
            },
        );
    }
}
