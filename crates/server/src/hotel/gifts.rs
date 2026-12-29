//! Buying something for somebody, and opening what somebody has been given.
//!
//! Who is meant is for the database to say, so whether something can be given is only known once it
//! has. What the wrapping is like can be told before.

use std::hash::{BuildHasher, RandomState};

use octane_game::furniture::Gift;
use octane_game::{Item, ItemId, Step};
use octane_net::ConnectionId;

use super::ledger::MOVABLES;
use super::{Hotel, Message, Moment, buying, club};
use crate::club::packet::Occasion;
use crate::club::{self as clubs, Club, Joined, Joining, window};
use crate::command::packet::closing;
use crate::furniture::packet as furniture_packet;
use crate::furniture::{Sort, StoredItem};
use crate::lending::Allotment;
use crate::purse::{Booking, Currency};
use crate::session::{Wish, Wrap};
use crate::shop::notice::{self, Setback};
use crate::shop::{
    Addressee, Buyer, Offer, Order, Outcome, Page, Parcel, Receipt, Refusal, Unwrapped, Way, Wing,
    piece,
};
use crate::store::StoreError;

/// Whoever holds this need not say whom a gift is from.
const NEED_NOT_SIGN: &str = "acc_gift_hide_sender";
/// The gifts of whoever holds this can be trusted.
const IS_TRUSTED: &str = "acc_supporttool";
/// How the name of an offer begins that is for a bot.
const RENTABLE_BOT: &str = "rentable_bot_";

/// Something that has become of what somebody gives somebody.
#[derive(Debug)]
pub enum News {
    /// It is known who is meant.
    Addressed {
        /// The connection of whoever gives it.
        id: ConnectionId,
        /// What they want to give.
        wish: Wish,
        /// How it is wrapped. `None` for time in the club, which is not.
        parcel: Option<Parcel>,
        /// Who gets it.
        found: Result<Option<Addressee>, StoreError>,
    },
    /// The database is done with it.
    Given {
        /// What it was.
        order: Box<Order>,
        /// How it was wrapped.
        parcel: Parcel,
        /// What came of it.
        outcome: Result<Outcome, StoreError>,
    },
    /// Somebody has what was in a gift.
    Unwrapped {
        /// Who.
        user: i32,
        /// The money that was in it, and how much.
        money: Option<(Currency, i32)>,
        /// What was in it.
        unwrapped: Result<Option<Unwrapped>, StoreError>,
    },
}

/// The window with time in the club that a page has to give away. That of a page for the loyal is only for whoever buys it.
fn plans_to_give(page: &Page) -> Option<i32> {
    page.sells_plans().filter(|&window| window != window::LOYAL)
}

impl Hotel {
    /// Somebody wants to buy something for somebody.
    pub(super) fn buy_for(&mut self, id: ConnectionId, wish: Wish, wrap: Wrap, now: Moment) {
        if self.is_locked(id) {
            return;
        }
        let Some(guest) = self.guest(id) else { return };
        if now.seconds().saturating_sub(guest.gave_at) < self.house.shop.pause {
            return self.tell(id, notice::setback(Setback::Failure));
        }
        if let Some(minutes) = self.closes_in(now) {
            self.tell(id, closing(minutes));
            return self.tell(id, notice::setback(Setback::Failure));
        }
        if guest.is_buying {
            return self.tell(id, notice::setback(Setback::Failure));
        }

        let user = guest.account.id;
        let page = self.shop.page(Wing::Normal, wish.page);
        let parcel = if page.and_then(plans_to_give).is_some() {
            if let Err(why) = self.check_plan(id, &wish, now) {
                return self.tell_setback(id, why);
            }
            None
        } else if let Some(parcel) = self.wrapped(id, &wrap) {
            Some(parcel)
        } else {
            return self.tell(id, notice::setback(Setback::Failure));
        };
        let offer = page.and_then(|page| self.shop.meant(page, wish.offer, &self.house.shop));
        let badges: Vec<String> = offer.map_or_else(Vec::new, |offer| {
            self.articles_of(offer)
                .filter(|article| article.sort == Sort::Badge)
                .map(|article| article.definition.name.clone())
                .collect()
        });

        if let Some(guest) = self.guest_mut(id) {
            guest.is_buying = true;
        }
        // Whoever is in the hotel is found however their name is written. The older structure of the
        // database only finds them as it is spelled.
        let there = self.person(&wrap.to).and_then(|there| self.guest(there));
        let to = there.map_or(wrap.to, |guest| guest.account.name.clone());
        self.desk.ask(
            MOVABLES,
            move |store| store.addressee(&to, user, &badges),
            move |found| {
                Message::Gift(Box::new(News::Addressed {
                    id,
                    wish,
                    parcel,
                    found,
                }))
            },
        );
    }

    /// Something has become of what somebody gives somebody.
    pub(super) fn gift_moved(&mut self, news: News, now: Moment) {
        match news {
            News::Addressed {
                id,
                wish,
                parcel,
                found,
            } => {
                if let Some(guest) = self.guest_mut(id) {
                    guest.is_buying = false;
                    self.addressed(id, &wish, parcel, found, now);
                }
            }
            News::Given {
                order,
                parcel,
                outcome,
            } => self.given(&order, &parcel, outcome, now),
            News::Unwrapped {
                user,
                money,
                unwrapped,
            } => match unwrapped {
                Ok(Some(unwrapped)) => self.unwrapped(user, money, unwrapped, now),
                Ok(None) => {}
                Err(error) => tracing::error!(user, %error, "a gift is not opened"),
            },
        }
    }

    /// It is known who is to get something.
    fn addressed(
        &mut self,
        id: ConnectionId,
        wish: &Wish,
        parcel: Option<Parcel>,
        found: Result<Option<Addressee>, StoreError>,
        now: Moment,
    ) {
        let found = found.unwrap_or_else(|error| {
            tracing::error!(%error, "it is not known who is to get a gift");
            None
        });
        let minds_blocks = self.house.trading.minds_blocks;
        let found = found.filter(|them| !(minds_blocks && them.blocks_sender));
        let Some(them) = found else {
            return self.tell(id, notice::nobody_there());
        };
        let Some(mut parcel) = parcel else {
            return self.give_plan(id, wish, them.id, now);
        };
        parcel.to = them.id;
        let mut order = match self.made_out_for(id, wish, them, &parcel, now) {
            Ok(order) => order,
            Err(why) => return self.tell_setback(id, why),
        };
        if !self.takes_copy(&mut order) {
            return self.tell(id, notice::sold_out());
        }
        if let Some(guest) = self.guest_mut(id) {
            guest.is_buying = true;
        }
        let (asked, sent, fauna) = (order.clone(), parcel.clone(), self.fauna.clone());
        self.desk.ask(
            MOVABLES,
            move |store| store.give(&asked, &sent, &fauna),
            move |outcome| {
                Message::Gift(Box::new(News::Given {
                    order: Box::new(order),
                    parcel,
                    outcome,
                }))
            },
        );
    }

    /// The box for something, if there is such a one. Whom it is for is not known yet.
    fn wrapped(&self, id: ConnectionId, wrap: &Wrap) -> Option<Parcel> {
        let account = &self.guest(id)?.account;
        let (care, wrapping) = (&self.house.shop, self.shop.wrapping());
        let mut all = wrapping.paper.iter().chain(&wrapping.boxes);
        let &(_, article) = all.find(|(look, _)| *look == wrap.paper)?;
        if !care.boxes.contains(&wrap.colour) || !care.ribbons.contains(&wrap.ribbon) {
            return None;
        }
        let wrapping = if self.catalogue.article(article).is_some() {
            article
        } else {
            let boxes = &wrapping.boxes;
            let any = RandomState::new().hash_one(id);
            let any = any.checked_rem(u64::try_from(boxes.len()).ok()?)?;
            let &(_, any) = boxes.get(usize::try_from(any).ok()?)?;
            self.catalogue.article(any).map(|_| any)?
        };
        let message = crate::chat::shorten(&wrap.message, care.longest_card);
        let rank = &account.rank;
        let mut paper = self.shop.wrapping().paper.iter();
        let is_paper = paper.any(|(look, _)| *look == wrap.paper);
        Some(Parcel {
            to: 0,
            wrapping,
            costs: if is_paper { care.wrapping_costs } else { 0 },
            card: Gift {
                contents: None,
                colour: wrap.colour,
                ribbon: wrap.ribbon,
                is_signed: wrap.is_signed || !rank.holds(NEED_NOT_SIGN),
                message: self.editor.censor_for(message, account),
                sender: (account.name.clone(), account.figure.clone()),
                is_trusted: rank.holds(IS_TRUSTED),
                money: None,
            },
        })
    }

    /// An offer on a page that somebody wants to give, if they may buy it and it can be given.
    fn giftable(&self, id: ConnectionId, wish: &Wish, now: Moment) -> Result<&Offer, Why> {
        let page = self.shop.page(Wing::Normal, wish.page).ok_or(FAILURE)?;
        let shopper = self.shopper(id, now).ok_or(FAILURE)?;
        let is_open = page.serves(shopper.rank, shopper.is_in_club) && page.record.is_visible;
        if !is_open || page.has_club_gifts() {
            return Err(FORBIDDEN);
        }
        let offer = self
            .shop
            .meant(page, wish.offer, &self.house.shop)
            .ok_or(FAILURE)?;
        let record = &offer.record;
        if record.icon > 0 || record.rented_for > 0 {
            return Err(FORBIDDEN);
        }
        if record.is_for_the_club && !shopper.is_in_club {
            return Err(Why::Setback(Setback::ForTheClub));
        }
        if !self.articles_of(offer).all(|article| article.is_giftable) {
            return Err(FORBIDDEN);
        }
        if self.shop.is_sold_out(offer) {
            return Err(Why::SoldOut);
        }
        Ok(offer)
    }

    /// What somebody is about to buy for somebody, or why they cannot.
    fn made_out_for(
        &self,
        id: ConnectionId,
        wish: &Wish,
        them: Addressee,
        parcel: &Parcel,
        now: Moment,
    ) -> Result<Order, Why> {
        let offer = self.giftable(id, wish, now)?;
        let account = &self.guest(id).ok_or(FAILURE)?.account;
        let record = &offer.record;
        let care = &self.house.shop;
        let credits = record.credits.checked_add(parcel.costs).ok_or(FORBIDDEN)?;
        let currency = Currency::new(record.currency);
        if credits < 0 || record.points < 0 {
            return Err(FORBIDDEN);
        }
        self.check_purse(id, (credits, record.points), currency)?;
        // Lots are not drawn for who gets a gift.
        if offer.is_limited() && care.draws_after.is_some() {
            return Err(FORBIDDEN);
        }
        if them.has_badge {
            return Err(Why::Setback(Setback::HasBadge));
        }
        if !offer.is_single() {
            return Err(FAILURE);
        }
        let article = self.articles_of(offer).next().ok_or(FAILURE)?;
        if !offer.fits_a_box(article) {
            return Err(FORBIDDEN);
        }
        if record.name.starts_with(RENTABLE_BOT) {
            return Err(FAILURE);
        }

        let engraved = |text: &str| self.engraving(&account.name, text, now);
        let good = piece(
            article,
            &Buyer {
                gender: account.gender,
                is_in_club: account.is_in_club(now.seconds()),
                may_have_frank: false,
                guilds: &[],
                may_open_forums: false,
                text: &wish.text,
                engraved: &engraved(&wish.text),
                mocked: &engraved(buying::MOCKERY),
                signed: "",
                songs: &self.songs,
            },
        );
        Ok(Order {
            user: account.id,
            offer: record.id,
            name: record.name.clone(),
            amount: 1,
            way: Way::Mixed,
            goods: vec![good],
            is_single: true,
            credits,
            points: record.points,
            currency,
            is_spared: buying::is_spared_giving(account, currency),
            is_free: false,
            edition: None,
            daily: care.daily.filter(|_| offer.is_limited()),
            rented_until: None,
            bubble: 0,
            unlocks: Vec::new(),
            now: now.seconds(),
        })
    }

    /// Whether somebody has this much. Even who does not pay has to have it.
    fn check_purse(
        &self,
        id: ConnectionId,
        (credits, points): (i32, i32),
        currency: Currency,
    ) -> Result<(), Why> {
        let purse = &self.guest(id).ok_or(FAILURE)?.account.purse;
        let lacks = (
            credits > purse.amount(Currency::CREDITS),
            points > purse.amount(currency),
        );
        if lacks.0 || lacks.1 {
            return Err(Why::TooPoor(lacks, currency));
        }
        Ok(())
    }

    fn tell_setback(&self, id: ConnectionId, why: Why) {
        let packet = match why {
            Why::Setback(setback) => notice::setback(setback),
            Why::SoldOut => notice::sold_out(),
            Why::TooPoor((credits, points), currency) => {
                notice::too_poor(credits, points, currency.get())
            }
        };
        self.tell(id, packet);
    }

    /// The database is done with something that somebody gives.
    fn given(
        &mut self,
        order: &Order,
        parcel: &Parcel,
        outcome: Result<Outcome, StoreError>,
        now: Moment,
    ) {
        if let Some(guest) = self.guest_called(order.user) {
            guest.is_buying = false;
        }
        let giver = self.connections.get(&order.user).copied();
        let refusal = match outcome {
            Ok(Outcome::Done(receipt)) => {
                self.report_mockery(order.user, &receipt, now);
                let Receipt {
                    furniture, paid, ..
                } = *receipt;
                if let Some(id) = giver {
                    self.settle_price(id, paid);
                    if let Some(guest) = self.guest_mut(id) {
                        guest.gave_at = now.seconds();
                    }
                }
                let is_for_another = order.user != parcel.to;
                if is_for_another {
                    self.achieve(order.user, "GiftGiver", Step::By(1));
                }
                self.deliver(parcel, furniture, now);
                if is_for_another {
                    self.achieve(parcel.to, "GiftReceiver", Step::By(1));
                }
                if let Some(id) = giver {
                    let offer = self.shop.offer(Wing::Normal, order.offer);
                    let done = offer.map_or_else(notice::done, |offer| {
                        notice::bought(self.counter(now), offer)
                    });
                    self.tell(id, done);
                }
                return;
            }
            Ok(Outcome::Refused(refusal)) => refusal,
            Err(error) => {
                tracing::error!(user = order.user, offer = order.offer, %error, "not given");
                Refusal::Impossible
            }
        };
        if let Some(copy) = order.edition {
            self.shop.return_copy(order.offer, copy);
        }
        let Some(id) = giver else { return };
        if refusal == Refusal::TooPoor {
            self.tell(id, notice::setback(Setback::Forbidden));
        } else {
            self.tell_refused(id, order, refusal);
        }
    }

    /// Puts all of this with what somebody has, and tells them once.
    pub(super) fn pocket(&mut self, id: ConnectionId, gift: Vec<StoredItem>, now: Moment) {
        let new: Vec<ItemId> = gift.iter().map(|item| ItemId::new(item.id)).collect();
        let items = self.catalogue.items(gift, now.seconds());
        self.studio.show(items.iter().map(|item| &item.definition));
        self.tell(id, furniture_packet::items_are_new(new.into_iter()));
        if let Some(guest) = self.guest_mut(id) {
            for item in items {
                guest.furniture.add(item);
            }
        }
        self.tell(id, furniture_packet::out_of_date());
    }

    /// Somebody has got a gift. If they are in the hotel they hear of it.
    pub(super) fn deliver(&mut self, parcel: &Parcel, gift: Vec<StoredItem>, now: Moment) {
        let Some(&id) = self.connections.get(&parcel.to) else {
            return;
        };
        self.pocket(id, gift, now);
        let text = if parcel.card.is_signed {
            let text = self
                .texts
                .say("generic.gift.received", "%username% gave you a gift!");
            text.replace("%username%", &parcel.card.sender.0)
        } else {
            self.texts
                .say("generic.gift.received.anonymous", "You've received a gift!")
        };
        self.tell(id, notice::gift_notice(false, &text));
    }

    /// Whether somebody may give time in the club that is offered on a page, as far as it does not
    /// matter to whom.
    fn check_plan(&self, id: ConnectionId, wish: &Wish, now: Moment) -> Result<(), Why> {
        let page = self.shop.page(Wing::Normal, wish.page).ok_or(FAILURE)?;
        let shopper = self.shopper(id, now).ok_or(FAILURE)?;
        if !page.serves(shopper.rank, shopper.is_in_club) {
            return Err(FORBIDDEN);
        }
        let window = plans_to_give(page).ok_or(FAILURE)?;
        let plan = self.shop.plans.get(wish.offer);
        let plan = plan
            .filter(|plan| plan.is_in(window, &self.house.club))
            .ok_or(FAILURE)?;
        if !plan.is_giftable || window == window::MORE_FURNITURE {
            return Err(FORBIDDEN);
        }
        let bill = plan
            .times(1)
            .filter(|bill| bill.days > 0)
            .ok_or(FORBIDDEN)?;
        self.check_purse(id, (bill.credits, bill.points), bill.currency)?;
        Ok(())
    }

    /// Has the database put somebody in the club for somebody else's money.
    fn give_plan(&mut self, id: ConnectionId, wish: &Wish, to: i32, now: Moment) {
        if let Err(why) = self.check_plan(id, wish, now) {
            return self.tell_setback(id, why);
        }
        let plan = self.shop.plans.get(wish.offer);
        let club = match plan.map(|plan| plan.sort) {
            Some(clubs::Sort::Builders) => Club::Builders,
            _ => Club::Habbo,
        };
        let bill = plan.and_then(|plan| plan.times(1));
        let limits = self.limits_in_club(true);
        let limits = self.connections.contains_key(&to).then_some(limits);
        let counts_from = self.house.payday.counts_from(now.seconds());
        let (Some(guest), Some(bill)) = (self.guest_mut(id), bill) else {
            return;
        };
        let payer = guest.account.id;
        if payer == to {
            return self.tell_setback(id, FORBIDDEN);
        }
        let joining = Joining {
            user: to,
            payer,
            club,
            bill,
            is_spared: buying::is_spared_giving(&guest.account, bill.currency),
            limits,
            allotment: Allotment::default(),
            counts_from,
            now: now.seconds(),
        };
        guest.is_buying = true;
        self.desk.ask(
            MOVABLES,
            move |store| store.join_club(&joining),
            move |joined| Message::Club(Box::new(club::News { joining, joined })),
        );
    }

    /// The database is done with time in the club that somebody gives.
    pub(super) fn plan_given(
        &mut self,
        joining: &Joining,
        joined: Result<Joined, StoreError>,
        now: Moment,
    ) {
        let giver = self.connections.get(&joining.payer).copied();
        let (membership, is_new, paid) = match joined {
            Ok(Joined::Done {
                membership,
                is_new,
                paid,
            }) => (membership, is_new, paid),
            Ok(Joined::TooPoor) => {
                return giver
                    .into_iter()
                    .for_each(|id| self.tell_setback(id, FORBIDDEN));
            }
            Err(error) => {
                tracing::error!(user = joining.user, %error, "somebody is not given the club");
                return giver
                    .into_iter()
                    .for_each(|id| self.tell_setback(id, FAILURE));
            }
        };
        if let Some(id) = giver {
            self.settle_price(id, paid);
            if let Some(guest) = self.guest_mut(id) {
                guest.gave_at = now.seconds();
            }
        }
        if let Some(&id) = self.connections.get(&joining.user) {
            self.let_in(id, joining, (membership, is_new), now);
            self.tell_standing(id, joining.club.name(), Occasion::Any, now);
            let received = self
                .texts
                .say("prereg.reward.you.received", "You have received:");
            let days = self.texts.say("generic.days", "days");
            let club = match joining.club {
                Club::Habbo => "HC",
                Club::Builders => "Builders Club",
            };
            let text = format!("{received} {club} ({} {days})", joining.bill.days);
            self.tell(id, notice::gift_notice(true, &text));
        }
        if joining.payer != joining.user {
            self.achieve(joining.payer, "GiftGiver", Step::By(1));
        }
        if let Some(id) = giver {
            self.tell(id, notice::done());
        }
    }

    /// Somebody has opened a gift in a room.
    pub(super) fn unwrap(&self, item: &Item) {
        let gift = Gift::read(&item.state);
        let (id, user) = (item.id.get(), item.owner.id);
        let money = gift
            .money
            .map(|(kind, amount)| (Currency::new(kind), amount));
        let booking = money.map(|(currency, amount)| {
            let reason = if currency == Currency::CREDITS {
                "economy.gift.credits"
            } else {
                "economy.gift.currency"
            };
            Booking::grant(user, currency, amount, reason)
        });
        let contents = gift.contents.unwrap_or_default();
        self.desk.ask(
            MOVABLES,
            move |store| store.unwrap_gift(id, user, &contents, booking.as_ref()),
            move |unwrapped| {
                Message::Gift(Box::new(News::Unwrapped {
                    user,
                    money,
                    unwrapped,
                }))
            },
        );
    }

    /// Somebody has what was in a gift.
    fn unwrapped(
        &mut self,
        user: i32,
        money: Option<(Currency, i32)>,
        unwrapped: Unwrapped,
        now: Moment,
    ) {
        let Some(&id) = self.connections.get(&user) else {
            return;
        };
        let mut items = self.catalogue.items(unwrapped.furniture, now.seconds());
        self.studio.show(items.iter().map(|item| &item.definition));
        if let Some(first) = items.first_mut() {
            first.stage = octane_game::furniture::Stage::Unwrapped;
        }
        let new: Vec<i32> = items.iter().map(Item::shown_id).collect();
        let first = items.first().cloned();
        if let Some(guest) = self.guest_mut(id) {
            for item in items {
                guest.furniture.add(item);
            }
        }
        self.tell(id, furniture_packet::out_of_date());
        let new = if new.is_empty() {
            Vec::new()
        } else {
            vec![(furniture_packet::FURNITURE, new)]
        };
        self.tell(id, furniture_packet::things_are_new(&new));
        if let Some(first) = &first {
            if let Some(article) = self.catalogue.article(first.definition.id) {
                self.tell(id, furniture_packet::item_changed(first, article));
            }
            self.tell(id, furniture_packet::unwrapped(first, None));
        }
        let Some((currency, amount)) = money else {
            return;
        };
        if let Some(line) = unwrapped.money {
            if let Some(guest) = self.guest_mut(id) {
                guest.account.purse.settle(currency, &line);
            }
            self.tell_balance(user, currency, amount);
        }
        if first.is_none() {
            self.tell(id, furniture_packet::money_unwrapped(currency, amount));
        }
    }
}

/// Why something cannot be given.
#[derive(Debug, Clone, Copy)]
enum Why {
    Setback(Setback),
    SoldOut,
    /// They lack credits, or the other currency, or both.
    TooPoor((bool, bool), Currency),
}

const FAILURE: Why = Why::Setback(Setback::Failure);
const FORBIDDEN: Why = Why::Setback(Setback::Forbidden);
