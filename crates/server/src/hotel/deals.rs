//! The deal the hotel holds out to everybody, and those who take it.

use polaris_net::ConnectionId;

use super::entrance::key;
use super::ledger::MOVABLES;
use super::voucher::Means;
use super::{Hotel, Message, Moment};
use crate::command::packet::alert;
use crate::purse::Currency;
use crate::shop::deal::{deal as window, no_deal};
use crate::shop::notice::{self, Setback};
use crate::shop::{Bargain, Deal, Dealings, Good, Order, Refusal, Struck, Wing};
use crate::store::StoreError;

/// Something has become of a deal.
#[derive(Debug)]
pub enum News {
    /// It is known what somebody has done with one that they are to see.
    Shown {
        /// Their connection.
        id: ConnectionId,
        /// Which.
        deal: i32,
        /// What they have done with it.
        dealings: Result<Dealings, StoreError>,
    },
    /// It is known what somebody has done with one that they want.
    Wanted {
        /// Their connection.
        id: ConnectionId,
        /// Which.
        deal: i32,
        /// How many times they want it.
        times: i32,
        /// What they have done with it.
        dealings: Result<Dealings, StoreError>,
    },
    /// The database is done with it.
    Struck {
        /// What they get every time.
        order: Box<Order>,
        /// Whether they wanted more than they have room for.
        is_cut: bool,
        /// What came of it.
        struck: Result<Struck, StoreError>,
    },
}

impl Hotel {
    /// Shows somebody who comes in what the hotel holds out, if it does.
    pub(super) fn hold_out_deal(&self, id: ConnectionId, now: Moment) {
        if self.running_deal(now).is_some() {
            self.look_up_deal(id, self.deal);
        }
    }

    /// Somebody wants to see what the hotel holds out.
    pub(super) fn see_deal(&self, id: ConnectionId, now: Moment) {
        if self.deal <= 0 {
            return;
        }
        if self.running_deal(now).is_none() {
            return self.tell(id, no_deal());
        }
        self.look_up_deal(id, self.deal);
    }

    fn running_deal(&self, now: Moment) -> Option<&Deal> {
        let deal = self.shop.deal(self.deal)?;
        (!deal.is_over(now.seconds())).then_some(deal)
    }

    /// Has somebody shown a deal as soon as it is known what they have done with it.
    pub(super) fn look_up_deal(&self, id: ConnectionId, deal: i32) {
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        self.desk.ask(
            key(user),
            move |store| store.dealings(user, deal),
            move |dealings| Message::Deal(Box::new(News::Shown { id, deal, dealings })),
        );
    }

    /// Somebody leaves the window with a deal.
    pub(super) fn leave_deal(&self, id: ConnectionId, deal: i32, state: i32) {
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        self.desk
            .note(key(user), "how a deal was left", move |store| {
                store.leave_deal(user, deal, state)
            });
    }

    /// Somebody wants a deal so many times.
    pub(super) fn want_deal(&mut self, id: ConnectionId, deal: i32, times: i32, now: Moment) {
        if times <= 0 || deal <= 0 {
            return;
        }
        // Only what is held out is sold at that price.
        if deal != self.deal || self.running_deal(now).is_none() {
            self.tell(id, no_deal());
            return self.tell(id, notice::setback(Setback::Failure));
        }
        let pause = self.house.shop.pause;
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        if now.seconds().saturating_sub(guest.bought_at) < pause {
            return self.tell(id, notice::setback(Setback::Failure));
        }
        guest.bought_at = now.seconds();
        let user = guest.account.id;
        self.desk.ask(
            key(user),
            move |store| store.dealings(user, deal),
            move |dealings| {
                Message::Deal(Box::new(News::Wanted {
                    id,
                    deal,
                    times,
                    dealings,
                }))
            },
        );
    }

    /// Something has become of a deal.
    pub(super) fn deal_moved(&mut self, news: News, now: Moment) {
        match news {
            News::Shown { id, deal, dealings } => match dealings {
                Ok(dealings) => {
                    if let Some(deal) = self.shop.deal(deal) {
                        self.tell(id, window(deal, dealings, now.seconds()));
                    }
                }
                Err(error) => tracing::error!(%error, "a deal is not shown"),
            },
            News::Wanted {
                id,
                deal,
                times,
                dealings,
            } => match dealings {
                Ok(dealings) => self.strike(id, deal, times, dealings, now),
                Err(error) => {
                    tracing::error!(%error, "it is not known who has had a deal");
                    self.tell(id, notice::setback(Setback::Failure));
                }
            },
            News::Struck {
                order,
                is_cut,
                struck,
            } => self.struck(&order, is_cut, struck, now),
        }
    }

    /// Has the database give somebody a deal, as often as there is for them.
    fn strike(&mut self, id: ConnectionId, deal: i32, times: i32, dealings: Dealings, now: Moment) {
        let failure = notice::setback(Setback::Failure);
        let found = self.shop.deal(deal).and_then(|deal| {
            let offer = self.shop.offer(Wing::Normal, deal.offer)?;
            Some((deal, offer))
        });
        let (Some((deal, offer)), Some(guest)) = (found, self.guest(id)) else {
            return self.tell(id, failure);
        };
        let times = deal.left_for(times, dealings.had);
        if times == 0 {
            self.tell(id, window(deal, dealings, now.seconds()));
            return self.tell(id, failure);
        }
        let times = if offer.is_limited() { 1 } else { times };
        let bargain = Bargain {
            deal: deal.id,
            times,
            most: deal.most,
            credits: deal.credits.max(0),
            points: deal.points.max(0),
            currency: Currency::new(deal.currency),
        };
        let price = bargain.credits.checked_mul(times);
        let Some((credits, points)) = price.zip(bargain.points.checked_mul(times)) else {
            return self.tell(id, failure);
        };
        let purse = &guest.account.purse;
        let lacks = (
            credits > purse.amount(Currency::CREDITS),
            points > 0 && points > purse.amount(bargain.currency),
        );
        if lacks.0 || lacks.1 {
            return self.tell(id, notice::too_poor(lacks.0, lacks.1, deal.currency));
        }
        if guest.account.is_safety_locked && (credits > 0 || points > 0) {
            self.tell(id, alert(&self.lock_text()));
            return self.tell(id, failure);
        }
        let offer = offer.record.id;
        let Some(order) = self.order_for(id, offer, Means::Code, now) else {
            return;
        };
        let room = self.room_for(id, &order);
        let is_cut = room < times;
        let bargain = Bargain {
            times: times.min(room),
            ..bargain
        };
        let (asked, fauna) = (order.clone(), self.fauna.clone());
        self.desk.ask(
            MOVABLES,
            move |store| store.strike(&asked, &bargain, &fauna),
            move |struck| {
                Message::Deal(Box::new(News::Struck {
                    order: Box::new(order),
                    is_cut,
                    struck,
                }))
            },
        );
    }

    /// How often somebody can be given what is in an order before they have too much. They have room for
    /// it once.
    fn room_for(&self, id: ConnectionId, order: &Order) -> i32 {
        let pieces: usize = order
            .goods
            .iter()
            .map(|good| match good {
                Good::Furniture { is_pair: true, .. } => 2,
                Good::Furniture { .. } => 1,
                Good::Badge(_)
                | Good::Effect(_)
                | Good::Habbicon(_)
                | Good::Bot { .. }
                | Good::Pet { .. } => 0,
            })
            .sum();
        let has = self.guest(id).map_or(0, |guest| guest.furniture.len());
        let left = self.house.shop.most_owned.saturating_sub(has);
        left.checked_div(pieces).map_or(i32::MAX, |more| {
            i32::try_from(more).unwrap_or(i32::MAX).saturating_add(1)
        })
    }

    /// The database is done with a deal.
    fn struck(
        &mut self,
        order: &Order,
        is_cut: bool,
        struck: Result<Struck, StoreError>,
        now: Moment,
    ) {
        if let Some(guest) = self.guest_called(order.user) {
            guest.is_buying = false;
        }
        let Struck {
            receipts,
            paid,
            refusal,
        } = struck.unwrap_or_else(|error| {
            tracing::error!(user = order.user, offer = order.offer, %error, "no deal");
            Struck {
                refusal: Some(Refusal::Impossible),
                ..Struck::default()
            }
        });
        if receipts.is_empty() {
            self.give_back(Some(order));
        }
        if let Some(&id) = self.connections.get(&order.user) {
            self.settle_price(id, paid);
        }
        for receipt in receipts {
            self.hand_over(order, receipt, now);
        }
        let refusal = refusal.or_else(|| is_cut.then_some(Refusal::Impossible));
        if let (Some(refusal), Some(&id)) = (refusal, self.connections.get(&order.user)) {
            self.tell_refused(id, order, refusal);
        }
    }
}
