//! Handing in codes that stand for something.

use octane_net::ConnectionId;

use super::entrance::key;
use super::ledger::MOVABLES;
use super::{Hotel, Message, Moment};
use crate::command::packet::closing;
use crate::shop::notice::{self, Setback};
use crate::shop::{Order, Refusal, Wing};
use crate::store::StoreError;
use crate::voucher::{Redeemed, Redemption, Tries, Validity, Voucher, packet};

/// Something has become of a code.
#[derive(Debug)]
pub enum News {
    /// It is known what it stands for, if anything.
    Found {
        /// The connection of whoever hands it in.
        id: ConnectionId,
        /// What it stands for, and how it stands for them.
        found: Result<Option<(Voucher, Validity)>, StoreError>,
    },
    /// The database is done with it.
    Redeemed {
        /// What was handed in.
        redemption: Box<Redemption>,
        /// What comes of it.
        redeemed: Result<Redeemed, StoreError>,
    },
}

/// What somebody gets something out of the shop for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Means {
    /// Money.
    Money,
    /// A code, or whatever else they have paid for it by.
    Code,
    /// Nothing: they have won it.
    Luck,
}

impl Hotel {
    /// Somebody hands in a code.
    pub(super) fn hand_in(&mut self, id: ConnectionId, code: String, now: Moment) {
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        if let Some(at) = self.closes_at {
            let left = at.saturating_duration_since(now.instant).as_secs();
            let minutes = u16::try_from(left.div_euclid(60)).unwrap_or(u16::MAX);
            return self.tell(id, closing(minutes));
        }
        let mut tries = self.codes_tried.remove(&user);
        let may = Tries::one_more(&mut tries, now.instant);
        self.codes_tried.extend(tries.map(|tries| (user, tries)));
        if !may || code.contains(' ') {
            return self.tell(id, packet::failed());
        }
        self.desk.ask(
            key(user),
            move |store| store.voucher(&code, user),
            move |found| Message::Voucher(News::Found { id, found }),
        );
    }

    /// Something has become of a code.
    pub(super) fn voucher_moved(&mut self, news: News, now: Moment) {
        match news {
            News::Found { id, found } => match found {
                Ok(None) => self.tell(id, packet::unknown()),
                Ok(Some((voucher, standing))) => self.redeem(id, voucher, standing, now),
                Err(error) => {
                    tracing::error!(%error, "a code could not be looked up");
                    self.tell(id, packet::failed());
                }
            },
            News::Redeemed {
                redemption,
                redeemed,
            } => self.redeemed(&redemption, redeemed, now),
        }
    }

    /// Has the database give somebody what a code is good for.
    fn redeem(&mut self, id: ConnectionId, voucher: Voucher, standing: Validity, now: Moment) {
        let Some(guest) = self.guest(id) else { return };
        let user = guest.account.id;
        let is_sold = voucher.offer <= 0 || self.shop.offer(Wing::Normal, voucher.offer).is_some();
        if !is_sold {
            tracing::warn!(
                code = voucher.id,
                offer = voucher.offer,
                "a code is for no offer there is"
            );
        }
        if !is_sold || !voucher.fits(&guest.account.purse) {
            return self.tell(id, packet::failed());
        }
        if standing == Validity::EnoughForThem {
            return self.tell(id, packet::enough());
        }
        let mut order = None;
        // One that is used up only has to be thrown away.
        if standing == Validity::Good && voucher.offer > 0 {
            order = self.order_for(id, voucher.offer, Means::Code, now);
            if order.is_none() {
                return;
            }
        }
        let redemption = Box::new(Redemption {
            voucher,
            user,
            order,
            now: now.seconds(),
        });
        let asked = redemption.clone();
        let fauna = self.fauna.clone();
        self.desk.ask(
            MOVABLES,
            move |store| store.take_voucher(&asked, &fauna),
            move |redeemed| {
                Message::Voucher(News::Redeemed {
                    redemption,
                    redeemed,
                })
            },
        );
    }

    /// The database is done with a code.
    fn redeemed(
        &mut self,
        redemption: &Redemption,
        redeemed: Result<Redeemed, StoreError>,
        now: Moment,
    ) {
        let user = redemption.user;
        let order = redemption.order.as_ref();
        if order.is_some()
            && let Some(guest) = self.guest_called(user)
        {
            guest.is_buying = false;
        }
        let outcome = match redeemed {
            Ok(Redeemed::Done { receipt, given }) => {
                if let Some(order) = order {
                    self.hand_over(order, *receipt, now);
                }
                for (currency, much, line) in given {
                    if let Some(guest) = self.guest_called(user) {
                        guest.account.purse.settle(currency, &line);
                    }
                    self.tell_balance(user, currency, much);
                }
                packet::taken()
            }
            Ok(Redeemed::Refused(refusal)) => {
                if let Some(order) = order {
                    self.not_ordered(order, refusal);
                }
                return;
            }
            Ok(Redeemed::Not(standing)) => {
                self.give_back(order);
                if standing == Validity::EnoughForThem {
                    packet::enough()
                } else {
                    packet::unknown()
                }
            }
            Ok(Redeemed::TooMuch) => {
                self.give_back(order);
                packet::failed()
            }
            Err(error) => {
                tracing::error!(user, %error, "a code is not taken");
                self.give_back(order);
                packet::failed()
            }
        };
        if let Some(&id) = self.connections.get(&user) {
            self.tell(id, outcome);
        }
    }

    /// Puts back the copy that was for somebody who does not get it.
    pub(super) fn give_back(&mut self, order: Option<&Order>) {
        if let Some((order, copy)) = order.and_then(|order| Some((order, order.edition?))) {
            self.shop.return_copy(order.offer, copy);
        }
    }

    /// The same unless somebody else has that very copy, as the database says.
    pub(super) fn give_back_unless_taken(&mut self, order: &Order, refusal: Refusal) {
        if refusal != Refusal::Taken {
            self.give_back(Some(order));
        }
    }

    /// Has the copy that was for somebody be theirs.
    pub(super) fn count_sold(&mut self, order: &Order) {
        if let Some(copy) = order.edition {
            self.shop.count_sold(order.offer, copy);
        }
    }

    pub(super) fn not_ordered(&mut self, order: &Order, refusal: Refusal) {
        self.give_back_unless_taken(order, refusal);
        if let Some(&id) = self.connections.get(&order.user) {
            self.tell_refused(id, order, refusal);
        }
    }

    /// Something out of the shop that somebody has paid for some other way. `None` when they cannot
    /// have it, and have been told.
    pub(super) fn order_for(
        &mut self,
        id: ConnectionId,
        offer: i32,
        by: Means,
        now: Moment,
    ) -> Option<Order> {
        let mut order = self.made_out(id, offer, (1, ""), by, now)?;
        if !self.takes_copy(&mut order) {
            self.tell(id, notice::sold_out());
            return None;
        }
        let Some(guest) = self.guest_mut(id) else {
            self.tell(id, notice::setback(Setback::Failure));
            return None;
        };
        guest.is_buying |= by != Means::Luck;
        Some(order)
    }
}
