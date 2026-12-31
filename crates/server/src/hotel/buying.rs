//! Buying what is in the shop.
//!
//! What can be told at once is: whether somebody may have it at all, and seems to have the money. The
//! database then does all of it or nothing, and what it says has the last word.

use std::hash::{BuildHasher, RandomState};
use std::time::{Duration, Instant};

use octane_game::room::pet::packet as pet_packet;
use octane_game::room::pet::packet::NameFault;
use octane_game::{Goal, Step};
use octane_net::ConnectionId;

use super::ledger::MOVABLES;
use super::renting::let_rents_run;
use super::voucher::Means;
use super::{Hotel, Message, Moment};
use crate::account::Account;
use crate::badge;
use crate::bot::packet as bot_packet;
use crate::command::packet::closing;
use crate::date::DateFormat;
use crate::furniture::packet::{BADGE, BOT, FURNITURE, PET, out_of_date, things_are_new};
use crate::furniture::{Article, Make, Sort};
use crate::pet::packet as breeds;
use crate::purse::Currency;
use crate::session::Wish;
use crate::shop::notice::{self, Draw, Setback};
use crate::shop::{
    Buyer, Good, Offer, Order, Outcome, Page, PetWish, Receipt, Refusal, Wing, has_recent, pack,
};
use crate::store::StoreError;

/// Whoever holds this never pays credits.
const PAYS_NO_CREDITS: &str = "acc_infinite_credits";
/// Whoever holds this never pays anything else.
const PAYS_NO_POINTS: &str = "acc_infinite_points";
/// Whoever has this pays no duckets for what they give away. For what they buy for themselves the one before counts.
const PAYS_NO_DUCKETS: &str = "acc_infinite_pixels";
/// From which level people may give any group they are in a forum by buying a way into it.
const OPENS_FORUMS: i32 = 4;
/// Whoever holds this may have a bot of the kind that keeps order.
const HAS_FRANK: &str = "acc_bot_frank";
/// What is written on what shows a badge when somebody does not have that.
pub(super) const MOCKERY: &str = "UMAD";
/// How the date is written on a trophy.
const ENGRAVED_DATE: &str = "d-M-yyyy";
/// The page of what somebody has looked up.
const LOOKED_UP: [i32; 2] = [-1, -12_345_678];
const A_DAY: i64 = 86_400;
/// The window that says a group has got its forum.
const HAS_FORUM: &str = "forums.delivered";

/// Something that has become of what somebody buys.
#[derive(Debug)]
pub enum News {
    /// It is known what they have bought before, on the page for that.
    Remembered {
        /// Their connection.
        id: ConnectionId,
        /// What they want.
        wish: Wish,
        /// The offers they have bought from.
        bought: Result<Vec<i32>, StoreError>,
    },
    /// The database is done with it.
    Bought {
        /// What it was.
        order: Box<Order>,
        /// What came of it.
        outcome: Result<Outcome, StoreError>,
        /// The draw that it was for, if it was.
        raffle: Option<Lots>,
    },
}

/// People who want one of what there are not many of, for as long as they are heard.
#[derive(Debug)]
pub(super) struct Raffle {
    /// What it is called.
    what: String,
    /// The connections of those who want it.
    entrants: Vec<ConnectionId>,
    /// When lots are drawn.
    pub(super) drawn_at: Instant,
}

/// A draw that is under way: those who come first in it are asked first.
#[derive(Debug)]
pub struct Lots {
    what: String,
    offer: i32,
    /// Whose turn it is.
    turn: ConnectionId,
    /// Whose turn is after that, the next at the end.
    rest: Vec<ConnectionId>,
    /// How many there are to be had.
    copies: usize,
}

/// Whether somebody has no end of credits and of everything else, and so pays none.
pub(super) fn is_spared(account: &Account) -> (bool, bool) {
    let rank = &account.rank;
    (rank.holds(PAYS_NO_CREDITS), rank.holds(PAYS_NO_POINTS))
}

/// The same for what they give to somebody else, which costs this besides credits.
pub(super) fn is_spared_giving(account: &Account, currency: Currency) -> (bool, bool) {
    let (credits, points) = is_spared(account);
    let points = if currency == Currency::DUCKETS {
        account.rank.holds(PAYS_NO_DUCKETS)
    } else {
        points
    };
    (credits, points)
}

impl Hotel {
    /// Somebody wants to buy something.
    pub(super) fn buy(&mut self, id: ConnectionId, wish: Wish, now: Moment) {
        let pause = self.house.shop.pause;
        let closes_in = self.closes_in(now);
        if self.is_locked(id) {
            return;
        }
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        if now.seconds().saturating_sub(guest.bought_at) < pause {
            return self.tell(id, notice::setback(Setback::Failure));
        }
        guest.bought_at = now.seconds();
        if let Some(minutes) = closes_in {
            return self.tell(id, closing(minutes));
        }
        if self.has_too_much(id) {
            let text = self.texts.say(
                "inventory.full",
                "You've reached the inventory limit. Move furniture out of your inventory before \
                 buying more!",
            );
            return self.refuse_with(id, &text);
        }
        let Some(page) = self.page_of(id, &wish, now) else {
            tracing::info!(
                page = wish.page,
                offer = wish.offer,
                "not sold: no such page"
            );
            return self.tell(id, notice::setback(Setback::Failure));
        };
        if page.sells_room() && !LOOKED_UP.contains(&wish.page) {
            let page = page.record.id;
            return self.buy_room(id, page, now);
        }
        if let Some(window) = page.sells_plans() {
            return self.buy_plan(id, (window, wish.offer), wish.amount, now);
        }
        if !page.sells_offers() {
            return self.tell(id, notice::setback(Setback::Failure));
        }
        if has_recent(page) {
            let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
                return;
            };
            self.desk.ask(
                super::entrance::key(user),
                move |store| store.bought_by(user),
                move |bought| Message::Buying(Box::new(News::Remembered { id, wish, bought })),
            );
            return;
        }
        let offer = self
            .shop
            .meant(page, wish.offer, &self.house.shop)
            .map(|offer| offer.record.id);
        self.buy_offer(id, offer, &wish, now);
    }

    /// In how many minutes the hotel closes, if it does.
    pub(super) fn closes_in(&self, now: Moment) -> Option<u16> {
        self.closes_at.map(|at| {
            let left = at.saturating_duration_since(now.instant).as_secs();
            u16::try_from(left.div_euclid(60)).unwrap_or(u16::MAX)
        })
    }

    /// Whether somebody may buy nothing for the lock on their account. They are told.
    pub(super) fn is_locked(&self, id: ConnectionId) -> bool {
        let is_locked = self
            .guest(id)
            .is_some_and(|guest| guest.account.is_safety_locked);
        if is_locked {
            self.refuse_with(id, &self.lock_text());
        }
        is_locked
    }

    /// What somebody is told whose account has a lock on it.
    pub(super) fn lock_text(&self) -> String {
        self.texts.say(
            "hotel.safety_lock.purchase_blocked",
            "Your account has a safety lock. Unlock it before you buy anything.",
        )
    }

    /// Something has become of what somebody buys.
    pub(super) fn buying_moved(&mut self, news: News, now: Moment) {
        match news {
            News::Remembered { id, wish, bought } => {
                let bought = bought.unwrap_or_else(|error| {
                    tracing::error!(%error, "what somebody has bought is not known");
                    Vec::new()
                });
                let offer = bought
                    .contains(&wish.offer)
                    .then(|| self.shop.offer(Wing::Normal, wish.offer))
                    .flatten()
                    .filter(|offer| self.may_shop_on(id, offer.record.page, now).is_some())
                    .map(|offer| offer.record.id);
                self.buy_offer(id, offer, &wish, now);
            }
            News::Bought {
                mut order,
                outcome,
                raffle,
            } => {
                // The shop was read while that copy was being sold. There may be another.
                let is_taken = matches!(outcome, Ok(Outcome::Refused(Refusal::Taken)));
                if is_taken && self.takes_copy(&mut order) {
                    return self.sell(*order, raffle);
                }
                let has_it = self.bought(&order, outcome, now);
                if let Some(lots) = raffle {
                    self.drawn(lots, has_it, now);
                }
            }
        }
    }

    /// Whether somebody has more than they may who buys anything.
    fn has_too_much(&self, id: ConnectionId) -> bool {
        self.guest(id)
            .is_some_and(|guest| guest.furniture.len() > self.house.shop.most_owned)
    }

    /// Tells somebody why they do not get it, and has their client stop waiting.
    pub(super) fn refuse_with(&self, id: ConnectionId, text: &str) {
        self.put_before(id, text);
        self.tell(id, notice::setback(Setback::Told));
    }

    /// The page somebody buys from, if they may.
    fn page_of(&self, id: ConnectionId, wish: &Wish, now: Moment) -> Option<&Page> {
        let page = if LOOKED_UP.contains(&wish.page) {
            let offer = self.shop.offer(Wing::Normal, wish.offer)?;
            (offer.record.finds > 0).then_some(offer.record.page)?
        } else {
            wish.page
        };
        self.may_shop_on(id, page, now)
    }

    /// A page, if what is on it is for somebody.
    pub(super) fn may_shop_on(&self, id: ConnectionId, page: i32, now: Moment) -> Option<&Page> {
        let shopper = self.shopper(id, now)?;
        self.shop
            .page(Wing::Normal, page)
            .filter(|page| page.serves(shopper.rank, shopper.is_in_club))
    }

    /// Somebody buys an offer, or puts in for it when lots are drawn.
    fn buy_offer(&mut self, id: ConnectionId, offer: Option<i32>, wish: &Wish, now: Moment) {
        let known = offer.and_then(|offer| self.shop.offer(Wing::Normal, offer));
        let Some(offer) = known else {
            tracing::info!(offer = wish.offer, "not sold: no such offer");
            return self.tell(id, notice::setback(Setback::Failure));
        };
        if self.has_no_room_for(id, offer, &wish.text) {
            return;
        }
        let offer = offer.record.id;
        if !self.puts_in(id, offer, now) {
            self.purchase(id, offer, (wish.amount, &wish.text), None, now);
        }
    }

    /// Whether somebody has as many bots or pets as they may already, or wants a pet that cannot be.
    /// They are told.
    fn has_no_room_for(&self, id: ConnectionId, offer: &Offer, text: &str) -> bool {
        let Some(guest) = self.guest(id) else {
            return true;
        };
        let rank = &guest.account.rank;
        let has = |is: fn(&Article) -> bool| self.articles_of(offer).any(is);
        if has(Article::is_bot)
            && !rank.holds(super::bots::HAS_ANY_NUMBER)
            && guest.bots.len() >= self.house.bots.per_person
        {
            self.refuse_with(id, &self.bot_limit());
            return true;
        }
        if !has(Article::is_pet) {
            return false;
        }
        if !rank.holds(super::pets::HAS_ANY_NUMBER)
            && guest.pets.len() >= self.house.pets.per_person
        {
            self.refuse_with(id, &self.pet_limit());
            return true;
        }
        let may_be_called = |wish: PetWish<'_>| {
            let censor = |name: &str| self.cleaned(id, name);
            self.house.pets.check_name(wish.name, censor).is_ok()
        };
        if PetWish::read(text).is_some_and(may_be_called) {
            return false;
        }
        self.tell(id, notice::setback(Setback::Forbidden));
        true
    }

    pub(super) fn articles_of(&self, offer: &Offer) -> impl Iterator<Item = &Article> {
        let articles = offer.articles.iter();
        articles.filter_map(|&article| self.catalogue.article(article))
    }

    /// Has somebody wait for a draw, if there is one for this. Whether they do.
    fn puts_in(&mut self, id: ConnectionId, offer: i32, now: Moment) -> bool {
        let Some(wait) = self.house.shop.draws_after else {
            return false;
        };
        let Some(sold) = self.shop.offer(Wing::Normal, offer) else {
            return false;
        };
        if !sold.is_limited() || self.shop.left_of(offer) == 0 {
            return false;
        }
        let name = self.articles_of(sold).next();
        let what = name.map_or_else(
            || sold.record.name.clone(),
            |article| article.definition.name.clone(),
        );
        let Some(drawn_at) = now.instant.checked_add(Duration::from_secs(wait)) else {
            return false;
        };
        let raffle = self.raffles.entry(offer).or_insert_with(|| Raffle {
            what,
            entrants: Vec::new(),
            drawn_at,
        });
        if !raffle.entrants.contains(&id) {
            raffle.entrants.push(id);
            let packet = notice::drawn_later(&raffle.what);
            self.tell(id, packet);
        }
        true
    }

    /// Draws lots for whatever it is time for.
    pub(super) fn draw_lots(&mut self, now: Moment) {
        let due: Vec<i32> = self
            .raffles
            .iter()
            .filter(|(_, raffle)| raffle.drawn_at <= now.instant)
            .map(|(&offer, _)| offer)
            .collect();
        for offer in due {
            let Some(raffle) = self.raffles.remove(&offer) else {
                continue;
            };
            let mut rest = raffle.entrants;
            let hash = RandomState::new();
            rest.sort_by_cached_key(|id| hash.hash_one(id));
            let copies = usize::try_from(self.shop.left_of(offer)).unwrap_or_default();
            if let Some(turn) = rest.pop() {
                self.offer_to(
                    Lots {
                        what: raffle.what,
                        offer,
                        turn,
                        rest,
                        copies,
                    },
                    now,
                );
            }
        }
    }

    /// Whoever's turn it is in a draw buys what it is for, if there is any.
    fn offer_to(&mut self, mut lots: Lots, now: Moment) {
        loop {
            if self.guest(lots.turn).is_some() {
                let (turn, offer) = (lots.turn, lots.offer);
                let still_left = lots.copies > 0;
                let Some(back) = (if still_left {
                    self.purchase(turn, offer, (1, ""), Some(lots), now)
                } else {
                    Some(lots)
                }) else {
                    return;
                };
                lots = back;
                self.tell(lots.turn, notice::drawn(&lots.what, Draw::Lost));
            }
            let Some(next) = lots.rest.pop() else { return };
            lots.turn = next;
        }
    }

    /// It is known whether whoever's turn it was has got it.
    fn drawn(&mut self, mut lots: Lots, has_it: bool, now: Moment) {
        let draw = if has_it { Draw::Won } else { Draw::Lost };
        self.tell(lots.turn, notice::drawn(&lots.what, draw));
        if has_it {
            lots.copies = lots.copies.saturating_sub(1);
        }
        if let Some(next) = lots.rest.pop() {
            lots.turn = next;
            self.offer_to(lots, now);
        }
    }

    /// Has the database sell something to somebody. When it does not get as far they have been told
    /// why, and the draw it was for is given back.
    fn purchase(
        &mut self,
        id: ConnectionId,
        offer: i32,
        (amount, text): (i32, &str),
        raffle: Option<Lots>,
        now: Moment,
    ) -> Option<Lots> {
        let Some(mut order) = self.made_out(id, offer, (amount, text), Means::Money, now) else {
            return raffle;
        };
        if self.has_no_room_for_all(id, &order) {
            return raffle;
        }
        if !self.takes_copy(&mut order) {
            self.tell(id, notice::sold_out());
            return raffle;
        }
        if let Some(guest) = self.guest_mut(id) {
            guest.is_buying = true;
        }
        self.sell(order, raffle);
        None
    }

    /// Has the database sell what somebody has ordered.
    fn sell(&self, order: Order, raffle: Option<Lots>) {
        let asked = order.clone();
        let fauna = self.fauna.clone();
        self.desk.ask(
            MOVABLES,
            move |store| store.buy(&asked, &fauna),
            move |outcome| {
                Message::Buying(Box::new(News::Bought {
                    order: Box::new(order),
                    outcome,
                    raffle,
                }))
            },
        );
    }

    /// Whether somebody would have more bots or pets than they may by buying so many at once. They are told.
    fn has_no_room_for_all(&self, id: ConnectionId, order: &Order) -> bool {
        let Some(guest) = self.guest(id) else {
            return true;
        };
        let rank = &guest.account.rank;
        let count = |is: fn(&Good) -> bool| order.goods.iter().filter(|good| is(good)).count();
        let is_too_much =
            |has: usize, more: usize, most: usize| more > 0 && has.saturating_add(more) > most;
        let bots = count(|good| matches!(good, Good::Bot { .. }));
        if !rank.holds(super::bots::HAS_ANY_NUMBER)
            && is_too_much(guest.bots.len(), bots, self.house.bots.per_person)
        {
            self.refuse_with(id, &self.bot_limit());
            return true;
        }
        let pets = count(|good| matches!(good, Good::Pet { .. }));
        if !rank.holds(super::pets::HAS_ANY_NUMBER)
            && is_too_much(guest.pets.len(), pets, self.house.pets.per_person)
        {
            self.refuse_with(id, &self.pet_limit());
            return true;
        }
        false
    }

    /// Whether nobody has more of an offer by buying it more than once: there are only badges in it, effects for
    /// good, or nothing but a bubble.
    fn is_had_once(&self, offer: &Offer) -> bool {
        self.articles_of(offer).all(|article| {
            article.sort == Sort::Badge
                || (article.sort == Sort::Effect && offer.effect_lasts() == 0)
        })
    }

    /// Takes the copy of an edition that an order is for, if it is for one. Whether there was any.
    pub(super) fn takes_copy(&mut self, order: &mut Order) -> bool {
        let offer = self.shop.offer(Wing::Normal, order.offer);
        if !offer.is_some_and(Offer::is_limited) {
            return true;
        }
        order.edition = self.shop.take_copy(order.offer);
        order.edition.is_some()
    }

    /// Somebody has bought a habbicon, and hears what they have left even if it cost nothing.
    fn hand_over_icon(
        &mut self,
        id: ConnectionId,
        offer: i32,
        (change, receipt): (crate::habbicon::Change, Receipt),
        now: Moment,
    ) {
        if let Some(guest) = self.guest_mut(id) {
            for (currency, _, line) in &receipt.paid {
                guest.account.purse.settle(*currency, line);
            }
        }
        self.publish_icons(id, change);
        self.tell_all_money(id, true, true);
        let offer = self.shop.offer(Wing::Normal, offer);
        let bought = offer.map_or_else(notice::done, |offer| {
            notice::bought(self.counter(now), offer)
        });
        self.tell(id, bought);
    }

    /// What somebody is about to buy, or to get for nothing. `None` when they cannot, and have been
    /// told.
    pub(super) fn made_out(
        &self,
        id: ConnectionId,
        offer: i32,
        (amount, text): (i32, &str),
        by: Means,
        now: Moment,
    ) -> Option<Order> {
        let guest = self.guest(id)?;
        let account = &guest.account;
        let refuse = |why| {
            self.tell(id, notice::setback(why));
            None
        };
        let offer = self.shop.offer(Wing::Normal, offer)?;
        let record = &offer.record;
        // What is won does not wait for anything, and nothing waits for it.
        let is_busy = guest.is_buying && by != Means::Luck;
        if is_busy || self.has_too_much(id) {
            return refuse(Setback::Failure);
        }
        let is_in_club = account.is_in_club(now.seconds());
        if record.is_for_the_club && !is_in_club {
            return refuse(Setback::ForTheClub);
        }
        let bubble = if record.icon > 0 {
            0
        } else {
            self.editor.bubbles.sold_as(record.id)
        };
        if self.shop.is_sold_out(offer) {
            self.tell(id, notice::sold_out());
            return None;
        }
        let amount = if offer.is_limited() { 1 } else { amount };
        let amount = self.sound_amount(id, offer, amount, now)?;

        let payable = if offer.has_discount {
            self.house.shop.discount.payable(amount)
        } else {
            amount
        };
        let currency = Currency::new(record.currency);
        let price = record.credits.checked_mul(payable);
        let Some((credits, points)) = price.zip(record.points.checked_mul(payable)) else {
            return refuse(Setback::Failure);
        };
        let lacks = (
            credits > account.purse.amount(Currency::CREDITS),
            points > account.purse.amount(currency),
        );
        if by == Means::Money && (lacks.0 || lacks.1) {
            self.tell(id, notice::too_poor(lacks.0, lacks.1, record.currency));
            return None;
        }
        if record.icon > 0 && (amount != 1 || offer.is_limited()) {
            return refuse(Setback::Forbidden);
        }
        let engraved = |text: &str| self.engraving(&account.name, &self.censored(text), now);
        let buyer = Buyer {
            gender: account.gender,
            is_in_club,
            may_have_frank: account.rank.holds(HAS_FRANK),
            guilds: &account.guilds,
            may_open_forums: account.rank.level >= OPENS_FORUMS,
            text,
            engraved: &engraved(text),
            mocked: &engraved(MOCKERY),
            signed: &self.signature(&account.name, now),
            songs: &self.songs,
        };
        let packed = pack(offer, amount, (&self.catalogue, &self.fauna), &buyer);
        let Some((way, goods)) = packed else {
            tracing::info!(offer = record.id, "not sold: what is in it cannot be made");
            return refuse(Setback::Failure);
        };
        if goods.is_empty() && bubble <= 0 {
            tracing::warn!(offer = record.id, "not sold: there is nothing in it");
            return refuse(Setback::Failure);
        }
        let mut articles = self.articles_of(offer);
        if articles.any(|article| article.make == Make::Engraved) {
            self.mute_for_text(id, text);
        }
        let unlocks = self.unlocks_for(account, &goods);
        let rented_for = i64::from(record.rented_for).saturating_mul(A_DAY);
        Some(Order {
            user: account.id,
            offer: record.id,
            name: record.name.clone(),
            amount,
            way,
            goods,
            is_single: offer.articles.len() == 1,
            credits,
            points,
            currency,
            is_spared: is_spared(account),
            is_free: by != Means::Money,
            edition: None,
            daily: self.house.shop.daily.filter(|_| offer.is_limited()),
            rented_until: (rented_for > 0).then(|| now.seconds().saturating_add(rented_for)),
            bubble,
            unlocks,
            now: now.seconds(),
        })
    }

    /// What of this is clothing that somebody does not have, if the hotel puts that into wardrobes as it is bought.
    fn unlocks_for(&self, account: &Account, goods: &[Good]) -> Vec<(i32, i32)> {
        let mut unlocks: Vec<(i32, i32)> = Vec::new();
        for good in goods.iter().filter(|_| self.house.shop.unlocks_clothing) {
            let Good::Furniture { article, .. } = good else {
                continue;
            };
            let sold = self.catalogue.article(*article);
            let cloth = sold.and_then(|sold| self.clothing.in_furniture(&sold.definition.name));
            if let Some(cloth) = cloth
                && !account.clothing.contains(&cloth.id)
                && !unlocks.iter().any(|&(_, known)| known == cloth.id)
            {
                unlocks.push((*article, cloth.id));
            }
        }
        unlocks
    }

    /// How many times an offer is bought by somebody who wants this many. `None` when that cannot be,
    /// and they have been told.
    fn sound_amount(
        &self,
        id: ConnectionId,
        offer: &Offer,
        amount: i32,
        now: Moment,
    ) -> Option<i32> {
        if amount <= 1 || amount == offer.record.amount {
            return Some(1);
        }
        let in_all = i64::from(amount).saturating_mul(offer.record.amount.into());
        if in_all > self.house.shop.discount.most.into() {
            self.refuse_with(
                id,
                &format!(
                    "Whoops! You tried to buy this {in_all} times. This must've been a mistake."
                ),
            );
            return None;
        }
        if !offer.has_discount {
            let about = [("%itemname%", offer.record.name.as_str())];
            self.report_forgery(id, "scripter.warning.catalog.amount", &about, now);
            self.tell(id, notice::setback(Setback::Forbidden));
            return None;
        }
        let is_had_once = self.is_had_once(offer);
        Some(if is_had_once { 1 } else { amount })
    }

    /// What is written on a trophy, without what the hotel does not want to read.
    pub(super) fn censored(&self, text: &str) -> String {
        let text = crate::chat::shorten(text, self.house.shop.longest_engraving);
        self.editor.censor(&text.replace('\t', ""))
    }

    /// What is written on a disc of whoever has it made, and when.
    pub(super) fn signature(&self, name: &str, now: Moment) -> String {
        let date = DateFormat::new("d\nM\nyyyy").write(now.seconds(), &self.house.timezone);
        format!("{name}\n{date}")
    }

    /// What is written on a trophy: by whom, when and what.
    pub(super) fn engraving(&self, name: &str, text: &str, now: Moment) -> String {
        let date = DateFormat::new(ENGRAVED_DATE).write(now.seconds(), &self.house.timezone);
        format!("{name}\t{date}\t{text}")
    }

    /// The database is done with what somebody buys. Whether they have it.
    fn bought(&mut self, order: &Order, outcome: Result<Outcome, StoreError>, now: Moment) -> bool {
        if let Some(guest) = self.guest_called(order.user) {
            guest.is_buying = false;
        }
        let refusal = match outcome {
            Ok(Outcome::Done(receipt)) => {
                self.report_mockery(order.user, &receipt, now);
                self.hand_over(order, *receipt, now);
                return true;
            }
            Ok(Outcome::Refused(refusal)) => refusal,
            Err(error) => {
                tracing::error!(user = order.user, offer = order.offer, %error, "not sold");
                Refusal::Impossible
            }
        };
        self.give_back_unless_taken(order, refusal);
        if let Some(&id) = self.connections.get(&order.user) {
            self.tell_refused(id, order, refusal);
        }
        false
    }

    /// Somebody wanted to show a badge that they do not have, which their client knows.
    pub(super) fn report_mockery(&self, user: i32, receipt: &Receipt, now: Moment) {
        let id = self.connections.get(&user);
        if let Some((&id, badge)) = id.zip(receipt.is_mocked_for.as_ref()) {
            let about = [("%badge%", badge.as_str())];
            self.report_forgery(id, "scripter.warning.catalog.badge_display", &about, now);
        }
    }

    pub(super) fn tell_refused(&self, id: ConnectionId, order: &Order, refusal: Refusal) {
        let limit = |key: &str, usual: &str, limit: i32| {
            let sold = self.shop.offer(Wing::Normal, order.offer);
            let what = sold.and_then(|offer| self.articles_of(offer).next());
            let what = what.map(|article| self.called(article)).unwrap_or_default();
            let text = self.texts.say(key, usual);
            let text = text.replace("%itemname%", &what);
            self.refuse_with(id, &text.replace("%limit%", &limit.to_string()));
        };
        match refusal {
            Refusal::HasBadge => self.tell(id, notice::setback(Setback::HasBadge)),
            Refusal::HasEffect => self.tell(id, notice::setback(Setback::Forbidden)),
            Refusal::HasBubble => {
                let text = self.texts.say(
                    "catalog.chat_style.already_owned",
                    "You already own this chat bubble.",
                );
                self.tell(id, notice::remark(&text));
                self.tell(id, notice::setback(Setback::Told));
            }
            Refusal::EnoughBoxes(enough) => {
                self.tell(id, notice::notice(enough.text(), &[]));
                self.tell(id, notice::setback(Setback::Told));
            }
            Refusal::EnoughToday(most) => limit(
                "error.catalog.buy.limited.daily.total",
                "You cannot purchase any limited furniture as you have reached the limited of \
                 %limit% for today. Come back tomorrow.",
                most,
            ),
            Refusal::EnoughOfItToday(most) => limit(
                "error.catalog.buy.limited.daily.item",
                "You cannot purchase any limited %itemname% for today as you have reached the limt \
                 of %limit%. Come back tomorrow.",
                most,
            ),
            Refusal::TooPoor => {
                let packet =
                    notice::too_poor(order.credits > 0, order.points > 0, order.currency.get());
                self.tell(id, packet);
            }
            Refusal::Taken if self.shop.left_of(order.offer) == 0 => {
                self.tell(id, notice::sold_out());
            }
            Refusal::HasHabbicon | Refusal::Taken | Refusal::Impossible => {
                self.tell(id, notice::setback(Setback::Failure));
            }
        }
    }

    /// Gives somebody what they have bought, and tells them.
    pub(super) fn hand_over(&mut self, order: &Order, mut receipt: Receipt, now: Moment) {
        self.count_sold(order);
        let Some(&id) = self.connections.get(&order.user) else {
            return;
        };
        if let Some(change) = receipt.icons.take() {
            return self.hand_over_icon(id, order.offer, (*change, receipt), now);
        }
        let new = [
            (
                FURNITURE,
                receipt.furniture.iter().map(|item| item.id).collect(),
            ),
            (PET, receipt.pets.iter().map(|pet| pet.id.get()).collect()),
            (BADGE, receipt.badges.iter().map(|badge| badge.id).collect()),
            (BOT, receipt.bots.iter().map(|bot| bot.id.get()).collect()),
        ];
        let pets = i32::try_from(receipt.pets.len()).unwrap_or(i32::MAX);
        let new: Vec<(i32, Vec<i32>)> = new
            .into_iter()
            .filter(|(_, ids): &(i32, Vec<i32>)| !ids.is_empty())
            .collect();
        let mut packets = Vec::new();
        packets.extend(self.unlock_clothing(id, std::mem::take(&mut receipt.unlocked)));
        packets.extend(receipt.bots.iter().map(bot_packet::added));
        for pet in &receipt.pets {
            packets.push(pet_packet::added(pet));
            packets.push(pet_packet::bought(pet, false));
        }
        let received = self.texts.say(
            "commands.generic.cmd_badge.received",
            "Yahoooo! You've received a badge!",
        );
        for badge in &receipt.badges {
            packets.push(badge::packet::new(badge));
            packets.push(notice::badge_notice(&badge.code, &received));
        }
        if let Some(guest) = self.guest_mut(id) {
            receipt
                .badges
                .iter()
                .for_each(|badge| guest.gain_badge(badge.into()));
        }
        for effect in &receipt.effects {
            if let Some(guest) = self.guest_mut(id) {
                guest.closet.add(effect.number, effect.lasts, None);
            }
            packets.push(notice::effect(effect.number, effect.lasts));
        }
        packets.push(things_are_new(&new));
        packets.push(
            self.shop
                .offer(Wing::Normal, order.offer)
                .map_or_else(notice::done, |offer| {
                    notice::bought(self.counter(now), offer)
                }),
        );
        for (guild, name) in &receipt.forums {
            let about = [("GROUPID", &*guild.to_string()), ("GROUPNAME", name)];
            packets.push(notice::notice(HAS_FORUM, &about));
        }
        if order.bubble > 0 {
            packets.push(notice::bubble(order.bubble));
        }
        packets.push(out_of_date());

        let items = self.catalogue.items(receipt.furniture, now.seconds());
        self.studio.show(items.iter().map(|item| &item.definition));
        if let Some(guest) = self.guest_mut(id) {
            for (currency, _, line) in &receipt.paid {
                guest.account.purse.settle(*currency, line);
            }
            let_rents_run(guest, now);
            for item in items {
                guest.furniture.add(item);
            }
            for bot in receipt.bots {
                guest.bots.add(bot);
            }
            for pet in receipt.pets {
                guest.pets.add(pet);
            }
            if order.bubble > 0 {
                guest.account.chat.owned_bubbles.insert(order.bubble);
            }
        }
        for (currency, amount, _) in receipt.paid {
            self.tell_price(id, currency, amount);
        }
        for packet in packets {
            self.tell(id, packet);
        }
        let sold = self.shop.offer(Wing::Normal, order.offer);
        let has_disc =
            sold.is_some_and(|sold| self.articles_of(sold).any(|one| one.make == Make::Disc));
        let is_furniture = |one: &Article| matches!(one.sort, Sort::Floor | Sort::Wall);
        let has_furniture = sold.is_some_and(|sold| self.articles_of(sold).any(is_furniture));
        if has_furniture {
            self.strive(order.user, Goal::BuyFurniture, now);
        }
        self.achieve(order.user, "PetLover", Step::By(pets));
        self.achieve(order.user, "MusicCollector", Step::By(has_disc.into()));
    }

    /// Tells somebody what they have left, who has paid. Of duckets they are told as of any other
    /// currency.
    pub(super) fn tell_price(&self, id: ConnectionId, currency: Currency, by: i32) {
        let Some(guest) = self.guest(id) else { return };
        let purse = &guest.account.purse;
        let packet = if currency == Currency::CREDITS {
            crate::purse::packet::credits(purse)
        } else {
            crate::purse::packet::changed(purse, currency, by)
        };
        self.tell(id, packet);
    }

    /// Somebody wants to know which breeds there are of a pet.
    pub(super) fn show_breeds(&self, id: ConnectionId, pet: &str) {
        let digits = pet.strip_prefix("a0 pet").unwrap_or_default();
        let is_number =
            (1..=3).contains(&digits.len()) && digits.bytes().all(|digit| digit.is_ascii_digit());
        let Some(species) = digits.parse().ok().filter(|_| is_number) else {
            return;
        };
        let sold: Vec<_> = self.fauna.breeds(species).collect();
        if !sold.is_empty() {
            self.tell(id, breeds::breeds(pet, &sold));
        }
    }

    /// Somebody wants to know whether a pet may be called this.
    pub(super) fn check_pet_name(&self, id: ConnectionId, name: &str) {
        let care = &self.house.pets;
        let censor = |name: &str| self.cleaned(id, name);
        let verdict = care.check_name(name, censor);
        let detail = self.name_remark(name, verdict);
        self.tell(id, breeds::name_checked(verdict, &detail));
    }

    /// What there is to say of a verdict on a name for a pet: what is wrong with it.
    pub(super) fn name_remark(&self, name: &str, verdict: Result<(), NameFault>) -> String {
        let care = &self.house.pets;
        match verdict {
            Ok(()) => name.to_owned(),
            Err(NameFault::TooLong) => care.name_length.end().to_string(),
            Err(NameFault::TooShort) => care.name_length.start().to_string(),
            Err(NameFault::BadCharacters) => {
                let mut signs = String::new();
                for sign in name.chars().filter(|sign| !sign.is_alphanumeric()) {
                    if !signs.contains(sign) {
                        signs.push(sign);
                    }
                }
                signs
            }
            Err(NameFault::Unseemly | NameFault::NotYours) => String::new(),
        }
    }
}
