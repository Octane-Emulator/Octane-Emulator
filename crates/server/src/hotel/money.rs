//! Money that comes and goes.
//!
//! The database is asked to book each change, and only what it says it has booked is told. See
//! [`purse`](crate::purse).

use std::collections::BTreeSet;
use std::time::Instant;

use polaris_game::furniture::Nature;

use polaris_game::{Command, Item, ItemId, Purpose};
use polaris_net::ConnectionId;

use super::entrance::key;
use super::ledger::MOVABLES;
use super::{Hotel, Message, Moment};
use crate::command::packet::alert;
use crate::furniture::packet::out_of_date;
use crate::purse::{Booking, Currency, MoneyCare, Payout, Verdict, Worth, packet};
use crate::session::MoneyRequest;
use crate::store::StoreError;

/// Something that has become of money.
#[derive(Debug)]
pub enum News {
    /// These changes were asked for.
    Booked {
        /// Which.
        bookings: Vec<Booking>,
        /// What came of them.
        verdict: Result<Verdict, StoreError>,
        /// What is said of it.
        sequel: Sequel,
    },
    /// Somebody who is not in the hotel, and is to be given credits, has been looked up.
    PayeeFound {
        /// The connection of whoever gives them.
        by: ConnectionId,
        /// What was typed for a name.
        name: String,
        /// What was typed for an amount.
        amount: String,
        /// Which user it is, and of which rank, or `None` when there is nobody.
        them: Result<Option<(i32, i32)>, StoreError>,
    },
    /// Somebody has given up furniture for money.
    Exchanged {
        /// Who.
        user: i32,
        /// What, for how much, and what came of it.
        exchanges: Vec<(Item, Worth, Result<Verdict, StoreError>)>,
        /// Whether it was all they had, and they are told what it came to.
        is_told: bool,
    },
}

/// Something to say to somebody.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remark {
    /// To whom.
    pub(super) user: i32,
    /// What.
    pub(super) text: String,
    /// Whether they are told in a window when they are in no room. Otherwise they are not.
    pub(super) reaches_front: bool,
}

/// What is said of a change once it is known what came of it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sequel {
    /// When it is done.
    pub(super) done: Vec<Remark>,
    /// When whoever is to give something does not have it, if that is to be told apart.
    pub(super) not_enough: Option<Remark>,
    /// When nothing came of it.
    pub(super) failed: Option<Remark>,
}

/// When which payout is next.
pub(super) type Payday = (Instant, Payout);

/// The first payday of each of these.
pub(super) fn paydays(payouts: &[Payout], now: Instant) -> Vec<Payday> {
    let first = payouts.iter().filter_map(|payout| {
        let at = now.checked_add(payout.every)?;
        Some((at, payout.clone()))
    });
    first.collect()
}

/// What something is worth to whoever has it. What is rented is not theirs to give up, and what holds
/// other things would take them along.
fn worth(item: &Item, care: &MoneyCare) -> Option<Worth> {
    let holds = matches!(
        item.definition.kind.nature,
        Nature::Wired(_) | Nature::Chest(_)
    );
    if item.rented_for >= 0 || holds {
        return None;
    }
    Worth::of(&item.definition.name, care)
}

impl Hotel {
    pub(super) fn see_to_money(&mut self, id: ConnectionId, request: MoneyRequest) {
        match request {
            MoneyRequest::Purse => {
                if let Some(guest) = self.guest(id) {
                    let purse = &guest.account.purse;
                    self.tell(id, packet::credits(purse));
                    if let Some(all) = packet::all(purse, &self.house.money) {
                        self.tell(id, all);
                    }
                }
            }
            MoneyRequest::Exchange(item) => {
                let care = self.house.money.clone();
                let purpose = Purpose::new(move |item| worth(item, &care).is_some());
                self.act(id, |visit| Command::GiveUp(visit, item, purpose));
            }
        }
    }

    /// Something has become of money.
    pub(super) fn money_moved(&mut self, news: News) {
        match news {
            News::Booked {
                bookings,
                verdict,
                sequel,
            } => self.booked(&bookings, verdict, sequel),
            News::PayeeFound {
                by,
                name,
                amount,
                them,
            } => self.payee_found(by, &name, &amount, them),
            News::Exchanged {
                user,
                exchanges,
                is_told,
            } => self.exchanged(user, exchanges, is_told),
        }
    }

    /// Has the database book something, all of it or nothing.
    pub(super) fn book(&self, bookings: Vec<Booking>, sequel: Sequel) {
        let Some(user) = bookings.first().map(|booking| booking.user) else {
            return;
        };
        let asked = bookings.clone();
        self.desk.ask(
            key(user),
            move |store| store.book(&asked),
            move |verdict| {
                Message::Money(News::Booked {
                    bookings,
                    verdict,
                    sequel,
                })
            },
        );
    }

    fn booked(
        &mut self,
        bookings: &[Booking],
        verdict: Result<Verdict, StoreError>,
        sequel: Sequel,
    ) {
        let remarks = match verdict {
            Ok(Verdict::Done(lines)) => {
                for (booking, line) in bookings.iter().zip(&lines) {
                    if let Some(guest) = self.guest_called(booking.user) {
                        guest.account.purse.settle(booking.currency, line);
                    }
                }
                for booking in bookings {
                    self.tell_balance(booking.user, booking.currency, booking.amount);
                }
                sequel.done
            }
            Ok(Verdict::Refused(0)) if sequel.not_enough.is_some() => {
                sequel.not_enough.into_iter().collect()
            }
            Ok(Verdict::Refused(_)) => sequel.failed.into_iter().collect(),
            Err(error) => {
                tracing::error!(%error, "money did not get where it was to go");
                sequel.failed.into_iter().collect()
            }
        };
        for remark in remarks {
            self.remark(remark);
        }
    }

    /// Whoever is in the hotel as this user, to change something about them.
    pub(super) fn guest_called(&mut self, user: i32) -> Option<&mut crate::session::Guest> {
        self.session_of(user)?.guest()
    }

    /// Tells somebody something in their ear, or in a window if there is nowhere to whisper.
    pub(super) fn remark(&self, remark: Remark) {
        let Some(&id) = self.connections.get(&remark.user) else {
            return;
        };
        if self.whereabouts(id).is_some() {
            self.notify(id, remark.text);
        } else if remark.reaches_front {
            self.tell(id, alert(&remark.text));
        }
    }

    /// Tells somebody what they have of a currency now, after so much came or went.
    pub(super) fn tell_balance(&self, user: i32, currency: Currency, by: i32) {
        let Some(&id) = self.connections.get(&user) else {
            return;
        };
        let Some(guest) = self.guest(id) else {
            return;
        };
        let purse = &guest.account.purse;
        if currency == Currency::CREDITS {
            self.tell(id, packet::credits(purse));
        } else if currency == Currency::DUCKETS {
            if let Some(all) = packet::all(purse, &self.house.money) {
                self.tell(id, all);
            }
        } else {
            self.tell(id, packet::changed(purse, currency, by));
        }
    }

    /// Somebody has given up something that stood in a room.
    pub(super) fn given_up(&mut self, item: Item) {
        let owner = item.owner.id;
        match worth(&item, &self.house.money) {
            Some(worth) => self.exchange(owner, vec![(item, worth)], false),
            None => self.given_back(vec![item]),
        }
    }

    /// Has all of these taken from somebody, and what each is worth given to them.
    fn exchange(&self, user: i32, items: Vec<(Item, Worth)>, is_told: bool) {
        self.desk.ask(
            MOVABLES,
            move |store| {
                let exchange = |(item, worth): (Item, Worth)| {
                    let (id, name) = (item.id.get(), &item.definition.name);
                    let booking = Booking::for_furniture(user, id, worth, name);
                    let verdict = store.exchange(id, &booking);
                    (item, worth, verdict)
                };
                Ok(items.into_iter().map(exchange).collect::<Vec<_>>())
            },
            move |exchanges: Result<_, StoreError>| {
                Message::Money(News::Exchanged {
                    user,
                    exchanges: exchanges.unwrap_or_default(),
                    is_told,
                })
            },
        );
    }

    fn exchanged(
        &mut self,
        user: i32,
        exchanges: Vec<(Item, Worth, Result<Verdict, StoreError>)>,
        is_told: bool,
    ) {
        // What each currency came to, in the order it first came up.
        let mut came_to: Vec<(Currency, i32)> = Vec::new();
        let mut kept = Vec::new();
        for (item, Worth { currency, amount }, verdict) in exchanges {
            let line = match verdict {
                Ok(verdict) => verdict.first(),
                Err(error) => {
                    tracing::error!(user, item = item.id.get(), %error, "not exchanged");
                    None
                }
            };
            let Some(line) = line else {
                kept.push(item);
                continue;
            };
            if let Some(guest) = self.guest_called(user) {
                guest.account.purse.settle(currency, &line);
            }
            match came_to.iter_mut().find(|(known, _)| *known == currency) {
                Some((_, sum)) => *sum = sum.saturating_add(amount),
                None => came_to.push((currency, amount)),
            }
        }

        if is_told {
            self.tell_exchanged(user, &came_to, kept);
            return;
        }
        for (currency, amount) in came_to {
            self.tell_balance(user, currency, amount);
        }
        // The room is rid of it, so it has to be with them.
        for item in &kept {
            let item = item.clone();
            self.desk
                .note(MOVABLES, "whose furniture is", move |store| {
                    store.put_away(&item)
                });
        }
        self.given_back(kept);
    }

    /// Everything somebody had that is worth something is exchanged, but for what they keep.
    fn tell_exchanged(&mut self, user: i32, came_to: &[(Currency, i32)], kept: Vec<Item>) {
        if let Some(guest) = self.guest_called(user) {
            for item in kept {
                guest.furniture.add(item);
            }
        }
        let mut text = self.texts.say("generic.redeemed", "Redeemed: ");
        if !came_to.is_empty() {
            if let Some(&id) = self.connections.get(&user) {
                self.tell(id, out_of_date());
            }
            for &(currency, amount) in came_to {
                self.tell_balance(user, currency, amount);
            }
            self.describe_exchanged(&mut text, came_to);
        }
        self.remark(Remark {
            user,
            text,
            reaches_front: false,
        });
    }

    fn describe_exchanged(&self, text: &mut String, came_to: &[(Currency, i32)]) {
        let sum = |currency| {
            let mut sums = came_to.iter().filter(|&&(known, _)| known == currency);
            sums.next().map(|&(_, sum)| sum)
        };
        let credits = sum(Currency::CREDITS).unwrap_or(0);
        text.push_str(&self.texts.say("generic.credits", "credits"));
        text.extend([": ", &credits.to_string()]);
        if let Some(duckets) = sum(Currency::DUCKETS) {
            let name = self.texts.say("generic.pixels", "pixels");
            text.extend([", ", &name, ": ", &duckets.to_string()]);
        }
        for &(currency, amount) in came_to {
            if currency.get() > 0 {
                let name = self.name_of(currency);
                text.extend([" ,", &name, ": ", &amount.to_string()]);
            }
        }
    }

    /// What the hotel calls a currency.
    pub(super) fn name_of(&self, currency: Currency) -> String {
        let name = format!("seasonal.name.{}", currency.get());
        self.texts.say(&name, "")
    }

    /// Exchanges everything somebody has in no room that is worth something.
    pub(super) fn exchange_all(&mut self, id: ConnectionId) {
        let user = self.guest(id).map(|guest| guest.account.id);
        if user.is_some_and(|user| self.is_trading(user)) {
            let text = self
                .texts
                .say("generic.cannot_do_that", "You cannot do that!");
            return self.notify(id, text);
        }
        let care = &self.house.money;
        let guest = self
            .sessions
            .get_mut(&id)
            .and_then(|session| session.guest());
        let Some(guest) = guest else {
            return;
        };
        let user = guest.account.id;
        let worth_something: Vec<(ItemId, Worth)> = guest
            .furniture
            .look()
            .filter_map(|item| {
                let worth = worth(item, care)?;
                // Of what stands in a room this is asked as well, but not that the currency is one
                // furniture named after duckets has.
                let is_odd = item.definition.name.starts_with("DF_") && worth.currency.get() <= 0;
                (!is_odd).then_some((item.id, worth))
            })
            .collect();
        let items: Vec<(Item, Worth)> = worth_something
            .into_iter()
            .filter_map(|(item, worth)| Some((guest.furniture.discard(item)?, worth)))
            .collect();
        if items.is_empty() {
            self.tell_exchanged(user, &[], Vec::new());
        } else {
            self.exchange(user, items, true);
        }
    }

    /// Gives everybody what is due to them by now.
    pub(super) fn pay_out(&mut self, now: Moment) {
        for index in 0..self.paydays.len() {
            let Some((at, payout)) = self.paydays.get_mut(index) else {
                continue;
            };
            if now.instant < *at {
                continue;
            }
            *at = now.instant.checked_add(payout.every).unwrap_or(now.instant);
            let payout = payout.clone();
            let mut awake_or_not = Vec::new();
            let mut rooms: BTreeSet<i32> = BTreeSet::new();
            for (&user, &id) in &self.connections {
                match self.whereabouts(id) {
                    None if payout.passes_over_the_front => {}
                    // Only the room knows who is asleep.
                    Some((room, _)) if payout.passes_over_the_idle => {
                        rooms.insert(room);
                    }
                    _ => awake_or_not.push(user),
                }
            }
            self.pay(&payout, &awake_or_not, now);
            if let Ok(number) = u32::try_from(index) {
                for room in rooms {
                    self.tell_room(room, Command::CountAwake(number));
                }
            }
        }
    }

    /// These are awake in a room, for one of the payouts.
    pub(super) fn are_awake(&self, number: u32, users: &[i32]) {
        let index = usize::try_from(number).unwrap_or(usize::MAX);
        if let Some((_, payout)) = self.paydays.get(index) {
            self.pay(payout, users, Moment::now());
        }
    }

    fn pay(&self, payout: &Payout, users: &[i32], now: Moment) {
        for user in users {
            let account = self
                .connections
                .get(user)
                .and_then(|&id| self.guest(id))
                .map(|guest| &guest.account);
            let amount = account.and_then(|account| {
                payout.amount(&account.rank.allowance, account.is_in_club(now.seconds()))
            });
            if let Some(amount) = amount {
                let booking = Booking::grant(*user, payout.currency, amount, payout.reason());
                self.book(vec![booking], Sequel::default());
            }
        }
    }
}
