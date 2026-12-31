//! The window in which people collect what they have earned, for the hotel. See [`earnings`](crate::earnings).

use std::sync::Arc;

use octane_net::ConnectionId;

use super::entrance::key;
use super::ledger::MOVABLES;
use super::market::After;
use super::{Hotel, Moment};
use crate::club::{Bill, Club, Joining};
use crate::earnings::{Category, Claimed, Earner, Entry, Gain, Reward, Window, packet};
use crate::lending::Allotment;
use crate::purse::Currency;
use crate::session::EarningsRequest;
use crate::store::{Store, StoreError};

const SECONDS_IN_A_DAY: i32 = 86_400;

/// Which rows somebody collects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Which {
    One(Category),
    All,
}

impl Hotel {
    /// A client asks something of it.
    pub(super) fn attend_earnings(
        &mut self,
        id: ConnectionId,
        request: EarningsRequest,
        now: Moment,
    ) {
        let which = match request {
            EarningsRequest::Look => {
                return self.at_the_window(id, now, key, |window| window.entries(), {
                    move |hotel, entries: Vec<Entry>, _| hotel.tell(id, packet::window(&entries))
                });
            }
            EarningsRequest::Collect(name) => match Category::called(&name) {
                Some(category) => Which::One(category),
                None => return self.tell(id, packet::claimed(&[Claimed::unknown()])),
            },
            EarningsRequest::CollectAll => Which::All,
        };
        let earner = self.earner(id);
        // While the database is asked about what they have sold, nobody else is to.
        let takes_sales = matches!(which, Which::All | Which::One(Category::Marketplace))
            && self.house.earnings.waits(Category::Marketplace)
            && earner.is_some_and(|earner| earner.sold.1 > 0);
        let currency = self.house.market.currency;
        let held: Vec<i32> = match self.guest_mut(id).filter(|_| takes_sales) {
            Some(guest) => {
                let owed = guest.stall.owed(guest.account.purse.amount(currency)).0;
                guest.stall.hold(|offer| owed.contains(&offer.id));
                owed
            }
            None => Vec::new(),
        };
        let collect = move |window: &mut Window<'_>| match which {
            Which::All => window.claim_all(),
            Which::One(category) => vec![window.claim(category)],
        };
        let sold = held.clone();
        self.at_the_window_with(id, now, (|_| MOVABLES, sold), collect, {
            move |hotel, claimed, now| hotel.hand_earnings(id, &held, claimed, now)
        });
    }

    /// Tells somebody that there is something new in a row, if they can collect it.
    pub(super) fn tell_of_earnings(&self, user: i32, category: Category, now: Moment) {
        let Some(&id) = self.connections.get(&user) else {
            return;
        };
        if !self.house.earnings.is_on || !self.house.earnings.row(category).is_on {
            return;
        }
        self.at_the_window(
            id,
            now,
            key,
            move |window| window.entry(category),
            move |hotel, entry, _| {
                if entry.is_on && entry.is_open {
                    hotel.tell(id, packet::news(category));
                }
            },
        );
    }

    /// The same for somebody whose score or level was this and is that.
    pub(super) fn tell_of_step(&self, user: i32, category: Category, from_to: (i32, i32)) {
        if self.house.earnings.is_step(category, from_to) {
            self.tell_of_earnings(user, category, Moment::now());
        }
    }

    /// Whoever is at the window, as the hotel knows them.
    fn earner(&self, id: ConnectionId) -> Option<Earner> {
        let guest = self.guest(id)?;
        let account = &guest.account;
        let pieces = self.house.earnings.rows.iter().flat_map(|row| &row.rewards);
        let pieces = pieces.filter_map(|reward| match reward {
            Reward::Pieces(_, piece) => self.catalogue.article(*piece).map(|_| *piece),
            _ => None,
        });
        Some(Earner {
            user: account.id,
            score: account.achievement_score,
            level: account.talents.highest(),
            sold: guest
                .stall
                .owed(account.purse.amount(self.house.market.currency)),
            currency: self.house.market.currency,
            pieces: pieces.collect(),
        })
    }

    fn at_the_window<T: Send + 'static>(
        &self,
        id: ConnectionId,
        now: Moment,
        key: fn(i32) -> u64,
        ask: impl FnOnce(&mut Window<'_>) -> T + Send + 'static,
        then: impl FnOnce(&mut Self, T, Moment) + Send + 'static,
    ) {
        let sold = self.earner(id).map(|earner| earner.sold.0);
        self.at_the_window_with(id, now, (key, sold.unwrap_or_default()), ask, then);
    }

    /// Has the database asked about what somebody has earned, who is owed for these things they have sold.
    fn at_the_window_with<T: Send + 'static>(
        &self,
        id: ConnectionId,
        now: Moment,
        (key, sold): (fn(i32) -> u64, Vec<i32>),
        ask: impl FnOnce(&mut Window<'_>) -> T + Send + 'static,
        then: impl FnOnce(&mut Self, T, Moment) + Send + 'static,
    ) {
        let owed = self.guest(id).map(|guest| guest.stall.price_of(&sold));
        let Some((mut earner, owed)) = self.earner(id).zip(owed) else {
            return;
        };
        earner.sold = (sold, owed);
        let user = earner.user;
        let (care, fauna) = (Arc::clone(&self.house.earnings), self.fauna.clone());
        let joining = Joining {
            user,
            payer: user,
            club: Club::Habbo,
            bill: Bill {
                days: 1,
                seconds: SECONDS_IN_A_DAY,
                credits: 0,
                points: 0,
                currency: Currency::CREDITS,
            },
            is_spared: (true, true),
            limits: Some(self.limits_in_club(true)),
            allotment: Allotment::default(),
            counts_from: self.house.payday.counts_from(now.seconds()),
            now: now.seconds(),
        };
        let now = now.seconds();
        self.ask_then(
            key(user),
            move |store: &dyn Store| -> Result<T, StoreError> {
                Ok(ask(&mut Window {
                    store,
                    care: &care,
                    fauna: &fauna,
                    earner,
                    joining,
                    now,
                }))
            },
            move |hotel, answer, now| match answer {
                Ok(answer) => then(hotel, answer, now),
                Err(error) => tracing::error!(user, %error, "nobody has looked at the window"),
            },
        );
    }

    /// Hands somebody what they have collected.
    fn hand_earnings(&mut self, id: ConnectionId, held: &[i32], all: Vec<Claimed>, now: Moment) {
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        let told = packet::claimed(&all);
        let mut is_paid = false;
        for gain in all.into_iter().filter_map(|claimed| claimed.gain) {
            match gain {
                Gain::Prize(mut receipt, club) => {
                    for badge in std::mem::take(&mut receipt.badges) {
                        self.badge_here(id, &badge, "");
                    }
                    self.hand_thanks(id, *receipt, "", now);
                    if let Some((joining, standing)) = club {
                        self.let_in(id, &joining, standing, now);
                    }
                }
                Gain::Sold(offers, amount, line) => {
                    is_paid = true;
                    self.sales_collected(id, &offers, amount, Some(line), After::Nothing, now);
                }
                Gain::Paydays(payments) => self.paid(user, payments),
                Gain::Wired(credits, line) => {
                    if let Some(guest) = self.guest_mut(id) {
                        guest.account.purse.settle(Currency::CREDITS, &line);
                    }
                    self.tell_balance(user, Currency::CREDITS, credits);
                }
            }
        }
        if !is_paid && let Some(guest) = self.guest_mut(id) {
            for &offer in held {
                guest.stall.release(offer, false);
            }
        }
        self.tell(id, told);
    }
}
