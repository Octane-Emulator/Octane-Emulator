//! What boxes give people, and take from them.

use std::collections::HashMap;
use std::collections::hash_map::Entry as Slot;
use std::hash::{BuildHasher, RandomState};

use octane_game::furniture::wired::{Boon, Raffle};
use octane_game::{Command, ItemId, Pocket, Step, VisitId, WiredCommand};

use super::badges::ask_for_badge;
use super::entrance::key;
use super::ledger::MOVABLES;
use super::rooms::Visit;
use super::voucher::Means;
use super::{Hotel, Message, Moment};
use crate::furniture::StoredItem;
use crate::furniture::packet::{items_are_new, out_of_date};
use crate::handout::{Draw, Drawn, Winnings, packet};
use crate::purse::{Booking, Currency, Verdict};
use crate::rcon::{Reply, Waiting};
use crate::shop::notice;
use crate::store::{Desk, Store, StoreError};

/// How often somebody can have tried their luck with a box and not know yet what came of it. Beyond that a box that goes
/// off faster than the database can answer does nothing for them.
const MOST_DRAWS: u8 = 8;

/// Something has become of what a box gives.
#[derive(Debug)]
pub enum News {
    /// Somebody has won something, or not.
    Drawn {
        /// The room the box is in.
        room: i32,
        /// Who, and out of what.
        draw: Box<Draw>,
        /// What comes of it.
        drawn: Result<Drawn, StoreError>,
        /// The hotel's own website, if that has them try their luck and waits to hear of it.
        by: Option<Waiting>,
    },
    /// So much of something is written down as somebody's.
    Given {
        /// Who.
        user: i32,
        /// Of what.
        what: Ware,
        /// How much.
        amount: i32,
        /// What the books say of it, if they have anything to say.
        given: Result<Option<Verdict>, StoreError>,
    },
}

/// Something there can be more or less of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ware {
    /// A currency, and why somebody gets it, as it stands in the books.
    Money(Currency, &'static str),
    /// The currency that the rare thing at the front of the hotel is for.
    Rare(Currency),
    /// Respect.
    Respect,
    /// Points for what they have achieved.
    Score,
    /// Points for the best people of the hotel.
    Fame,
}

/// What boxes are giving people that is not written down yet.
///
/// There is one errand at a time for each person and thing, however often a box goes off. What comes meanwhile is written
/// down with the next.
#[derive(Debug, Default)]
pub(crate) struct Handouts {
    /// How much of what is on its way to whom.
    wares: HashMap<(i32, Ware), Sum>,
    /// What is becoming of whose badges, by their codes in small letters.
    badges: HashMap<(i32, String), Turn>,
    /// Who is trying their luck with which box.
    draws: HashMap<(i32, ItemId), Tries>,
    /// How many times furniture is on its way to whom.
    parcels: HashMap<i32, u8>,
}

/// How much of something is on its way to somebody.
#[derive(Debug, Clone, Copy, Default)]
struct Sum {
    /// What is being written down.
    written: i32,
    /// What has come since.
    more: i32,
}

/// What is becoming of a badge of somebody's: whether they get it, or else lose it.
#[derive(Debug, Clone, Copy)]
struct Turn {
    /// What is being written down.
    written: bool,
    /// What is to become of it now.
    wanted: bool,
}

/// How somebody tries their luck with a box.
#[derive(Debug, Clone, Copy, Default)]
struct Tries {
    /// How many times it is not known yet what came of it.
    open: u8,
    /// Whether there are other prizes to win since. What was drawn before then is not given any more, if it was not yet.
    is_void: bool,
}

impl Ware {
    /// What a box gives, and how much of it, if there can be more or less of that. These are the
    /// diamonds of the hotel, and what the rare thing at its front is for.
    fn of(boon: &Boon, [diamonds, rare]: [Currency; 2]) -> Option<(Self, i32)> {
        let other = |currency| Self::Money(currency, "economy.api.currency");
        Some(match *boon {
            Boon::Badge(_) | Boon::BadgeLost(_) => return None,
            Boon::Credits(amount) => {
                let what = Self::Money(Currency::CREDITS, "economy.api.credits");
                (what, amount)
            }
            Boon::Duckets(amount) => {
                let what = Self::Money(Currency::DUCKETS, "economy.api.pixels");
                (what, amount)
            }
            Boon::Diamonds(amount) => (other(diamonds), amount),
            Boon::Points { of, amount } => (other(Currency::new(of)), amount),
            Boon::Respect(amount) => (Self::Respect, amount),
            Boon::Score(amount) => (Self::Score, amount),
            Boon::Fame(amount) => (Self::Fame, amount),
            Boon::Rare(amount) => (Self::Rare(rare), amount),
        })
    }

    /// Which money it is, if it is any.
    const fn currency(self) -> Option<Currency> {
        match self {
            Self::Money(currency, _) | Self::Rare(currency) => Some(currency),
            Self::Respect | Self::Score | Self::Fame => None,
        }
    }

    /// Writes down that somebody has more of it.
    fn give(
        self,
        store: &dyn Store,
        user: i32,
        amount: i32,
    ) -> Result<Option<Verdict>, StoreError> {
        let why = match self {
            Self::Money(_, why) => why,
            _ => "economy.api.currency",
        };
        match self {
            Self::Money(currency, _) | Self::Rare(currency) => {
                let booking = Booking::grant(user, currency, amount, why);
                store.book(&[booking]).map(Some)
            }
            Self::Respect => store.add_respect(user, amount).map(|()| None),
            Self::Score => store.add_score(user, amount).map(|_| None),
            Self::Fame => store.add_fame(user, amount).map(|()| None),
        }
    }
}

impl Handouts {
    /// Somebody gets so much more of something.
    fn give(&mut self, desk: &Desk, user: i32, (what, amount): (Ware, i32)) {
        match self.wares.entry((user, what)) {
            Slot::Occupied(mut sum) => {
                let sum = sum.get_mut();
                sum.more = sum.more.saturating_add(amount);
            }
            Slot::Vacant(slot) => {
                slot.insert(Sum {
                    written: amount,
                    more: 0,
                });
                write_down(desk, user, what, amount);
            }
        }
    }

    /// Something is written down. Goes on with what has come since.
    fn go_on(&mut self, desk: &Desk, user: i32, what: Ware) {
        let sum = self.wares.remove(&(user, what)).unwrap_or_default();
        if sum.more > 0 {
            self.give(desk, user, (what, sum.more));
        }
    }

    /// Somebody gets a badge, or loses it.
    fn turn_badge(&mut self, desk: &Desk, user: i32, code: String, is_given: bool) {
        match self.badges.entry((user, code.to_lowercase())) {
            Slot::Occupied(mut turn) => turn.get_mut().wanted = is_given,
            Slot::Vacant(slot) => {
                slot.insert(Turn {
                    written: is_given,
                    wanted: is_given,
                });
                ask_for_badge(desk, user, code, is_given);
            }
        }
    }

    /// That is written down. Says whether nothing more is to become of the badge.
    pub(super) fn badge_turned(&mut self, desk: &Desk, user: i32, code: &str) -> bool {
        let turn = self.badges.remove(&(user, code.to_lowercase()));
        let further = turn.filter(|turn| turn.wanted != turn.written);
        if let Some(turn) = further {
            self.turn_badge(desk, user, code.to_owned(), turn.wanted);
        }
        further.is_none()
    }

    /// Has a pocket know what is on its way to whoever it belongs to.
    pub(crate) fn announce(&self, user: i32, pocket: &Pocket) {
        for (&(whose, what), sum) in &self.wares {
            if let Some(currency) = what.currency()
                && whose == user
            {
                pocket.expect_money(currency.get(), sum.written.saturating_add(sum.more));
            }
        }
        for ((whose, code), turn) in &self.badges {
            if *whose == user {
                pocket.expect_badge(code, turn.wanted);
            }
        }
    }

    /// Furniture is about to be on its way to somebody. Says whether it may, for it can only be so many times at once.
    pub(super) fn expect_parcel(&mut self, user: i32, most: u8) -> bool {
        let parcels = self.parcels.entry(user).or_default();
        let may = *parcels < most;
        if may {
            *parcels += 1;
        }
        may
    }

    /// It has come, or will not.
    pub(super) fn parcel_came(&mut self, user: i32) {
        if let Slot::Occupied(mut parcels) = self.parcels.entry(user) {
            *parcels.get_mut() = parcels.get().saturating_sub(1);
            if *parcels.get() == 0 {
                parcels.remove();
            }
        }
    }

    /// Somebody tries their luck with a box. Says whether they may.
    fn draw(&mut self, user: i32, item: ItemId) -> bool {
        let tries = self.draws.entry((user, item)).or_default();
        let may = tries.open < MOST_DRAWS;
        if may {
            tries.open = tries.open.saturating_add(1);
        }
        may
    }

    /// It is known what has come of that.
    fn drawn(&mut self, user: i32, item: ItemId) {
        if let Slot::Occupied(mut tries) = self.draws.entry((user, item)) {
            tries.get_mut().open = tries.get().open.saturating_sub(1);
            if tries.get().open == 0 {
                tries.remove();
            }
        }
    }

    /// There are other prizes in a box now.
    pub(super) fn void(&mut self, item: ItemId) {
        for ((_, from), tries) in &mut self.draws {
            tries.is_void |= *from == item;
        }
    }

    fn is_void(&self, user: i32, item: ItemId) -> bool {
        let tries = self.draws.get(&(user, item));
        tries.is_some_and(|tries| tries.is_void)
    }

    /// Writes down what a box has given in a hotel that closes.
    pub(super) fn give_last(&mut self, desk: &Desk, user: i32, boon: Boon, meant: [Currency; 2]) {
        if let Some(what) = Ware::of(&boon, meant) {
            self.give(desk, user, what);
        }
        match boon {
            Boon::Badge(code) => self.turn_badge(desk, user, code, true),
            Boon::BadgeLost(code) => self.turn_badge(desk, user, code, false),
            _ => {}
        }
    }

    /// Writes down whatever is left to be, before the hotel closes.
    pub(super) fn write_rest(self, desk: &Desk) {
        for ((user, what), sum) in self.wares {
            if sum.more > 0 {
                write_down(desk, user, what, sum.more);
            }
        }
        for ((user, code), turn) in self.badges {
            if turn.wanted != turn.written {
                ask_for_badge(desk, user, code, turn.wanted);
            }
        }
    }
}

/// Tells a website whether somebody has won anything.
fn answer(by: Option<Waiting>, has_won: bool) {
    if let Some(by) = by {
        by.tell(if has_won {
            Reply::done()
        } else {
            Reply::refused("no reward given")
        });
    }
}

fn write_down(desk: &Desk, user: i32, what: Ware, amount: i32) {
    desk.ask(
        key(user),
        move |store| what.give(store, user, amount),
        move |given| {
            Message::Handout(Box::new(News::Given {
                user,
                what,
                amount,
                given,
            }))
        },
    );
}

impl Hotel {
    /// What boxes mean by diamonds, and by what the rare thing at the front is for.
    pub(super) const fn gift_money(&self) -> [Currency; 2] {
        [self.house.money.diamonds, self.house.front.bonus.given]
    }

    /// A box gives somebody something, or takes it from them.
    pub(super) fn endow_from_box(&mut self, visit: VisitId, boon: Boon) {
        let Some(user) = self.visits.get(&visit).map(|visit| visit.user) else {
            return;
        };
        let ware = Ware::of(&boon, self.gift_money());
        match boon {
            Boon::Badge(code) => self.handouts.turn_badge(&self.desk, user, code, true),
            Boon::BadgeLost(code) => self.handouts.turn_badge(&self.desk, user, code, false),
            Boon::Respect(amount) => {
                self.respect(user, amount);
                self.achieve(user, "RespectEarned", Step::By(amount));
            }
            Boon::Score(amount) => {
                if let Some(guest) = self.guest_called(user) {
                    let score = &mut guest.account.achievement_score;
                    *score = score.saturating_add(amount);
                }
            }
            _ => {}
        }
        if let Some(ware) = ware {
            self.handouts.give(&self.desk, user, ware);
        }
    }

    /// Something has become of what a box gives.
    pub(super) fn prize_moved(&mut self, news: News, now: Moment) {
        match news {
            News::Drawn {
                room,
                draw,
                drawn,
                by,
            } => self.prize_drawn(room, *draw, drawn, by, now),
            News::Given {
                user,
                what,
                amount,
                given,
            } => self.handed_out(user, what, amount, given),
        }
    }

    fn handed_out(
        &mut self,
        user: i32,
        what: Ware,
        amount: i32,
        given: Result<Option<Verdict>, StoreError>,
    ) {
        self.handouts.go_on(&self.desk, user, what);
        let line = match given {
            Ok(Some(Verdict::Done(lines))) => lines.into_iter().next(),
            Ok(_) => None,
            Err(error) => {
                tracing::error!(user, ?what, amount, %error, "somebody does not get what a box gives");
                None
            }
        };
        let Some(currency) = what.currency() else {
            return;
        };
        if let Some(line) = line {
            if let Some(guest) = self.guest_called(user) {
                guest.account.purse.settle_gift(currency, &line, amount);
            }
            self.tell_balance(user, currency, amount);
            if matches!(what, Ware::Rare(_))
                && let Some(&id) = self.connections.get(&user)
            {
                self.tell_bonus(id);
            }
        } else if let Some(guest) = self.guest_called(user)
            && let Some(pocket) = guest.account.purse.shown_in()
        {
            pocket.settle_money(currency.get(), amount, None);
        }
    }

    fn respect(&mut self, user: i32, amount: i32) {
        if let Some(guest) = self.guest_called(user) {
            let received = &mut guest.account.respect.received;
            *received = received.saturating_add(amount);
        }
    }

    /// Somebody may win something out of a box.
    pub(super) fn raffled(&mut self, visit: VisitId, item: ItemId, raffle: Raffle, now: Moment) {
        let Some(&Visit { user, room, .. }) = self.visits.get(&visit) else {
            return;
        };
        self.have_drawn((user, room), item, raffle, None, now);
    }

    /// Has it seen what somebody wins out of a box in this room. A website that waits for that hears whether it is anything.
    pub(super) fn have_drawn(
        &mut self,
        (user, room): (i32, i32),
        item: ItemId,
        raffle: Raffle,
        by: Option<Waiting>,
        now: Moment,
    ) {
        if !self.handouts.draw(user, item) {
            return answer(by, false);
        }
        let luck = RandomState::new().hash_one(user).rem_euclid(100);
        let draw = Draw {
            user,
            item,
            raffle,
            luck: i32::try_from(luck).unwrap_or_default(),
            now: now.seconds(),
            order: None,
        };
        self.draw_prize(room, draw, by);
    }

    fn draw_prize(&self, room: i32, draw: Draw, by: Option<Waiting>) {
        let fauna = self.fauna.clone();
        let asked = Box::new(draw);
        let draw = asked.clone();
        self.desk.ask(
            MOVABLES,
            move |store| store.draw_prize(&asked, &fauna),
            move |drawn| {
                Message::Handout(Box::new(News::Drawn {
                    room,
                    draw,
                    drawn,
                    by,
                }))
            },
        );
    }

    /// The database has seen what somebody wins.
    fn prize_drawn(
        &mut self,
        room: i32,
        draw: Draw,
        drawn: Result<Drawn, StoreError>,
        by: Option<Waiting>,
        now: Moment,
    ) {
        let user = draw.user;
        let drawn = drawn.unwrap_or_else(|error| {
            tracing::error!(user, item = draw.item.get(), %error, "nobody can win anything");
            Drawn::Void
        });
        let id = self.connections.get(&user).copied();
        if let Drawn::Offer(offer) = drawn
            && draw.order.is_none()
            && !self.handouts.is_void(user, draw.item)
            && let Some(order) = id.and_then(|id| self.order_for(id, offer, Means::Luck, now))
        {
            let order = Some(order);
            return self.draw_prize(room, Draw { order, ..draw }, by);
        }
        self.handouts.drawn(user, draw.item);
        answer(by, matches!(drawn, Drawn::Won(_)));
        let told = match drawn {
            Drawn::Won(winnings) => {
                if let Some(order) = &draw.order {
                    self.count_sold(order);
                }
                let told = packet::won(&winnings);
                self.count_prize(room, &draw);
                self.hand_out(&draw, winnings, now);
                told
            }
            Drawn::Unlucky(why) => {
                self.give_back(draw.order.as_ref());
                packet::unlucky(why)
            }
            Drawn::Refused(refusal) => {
                if let Some(order) = &draw.order {
                    self.not_ordered(order, refusal);
                }
                return;
            }
            Drawn::Offer(_) | Drawn::Void => return self.give_back(draw.order.as_ref()),
        };
        if let Some(id) = id {
            self.tell(id, told);
        }
    }

    /// Has the room know that something has been won, if there is only so much.
    fn count_prize(&self, room: i32, draw: &Draw) {
        if draw.raffle.limit > 0 {
            let raffle = Box::new(draw.raffle.clone());
            let won = WiredCommand::CountPrize(draw.item, raffle);
            self.tell_room(room, Command::Wired(won));
        }
    }

    fn hand_out(&mut self, draw: &Draw, winnings: Winnings, now: Moment) {
        let user = draw.user;
        match winnings {
            Winnings::Badge(badge) => self.badge_given(user, &badge),
            Winnings::Money(currency, amount, line) => {
                if let Some(guest) = self.guest_called(user) {
                    guest.account.purse.settle(currency, &line);
                }
                self.tell_balance(user, currency, amount);
            }
            Winnings::Goods(receipt) => match &draw.order {
                Some(order) => self.hand_over(order, *receipt, now),
                None => self.hand_furniture(user, receipt.furniture, now),
            },
            Winnings::Respect(amount) => self.respect(user, amount),
        }
    }

    pub(super) fn hand_furniture(&mut self, user: i32, furniture: Vec<StoredItem>, now: Moment) {
        let Some(&id) = self.connections.get(&user) else {
            return;
        };
        let items = self.catalogue.items(furniture, now.seconds());
        self.studio.show(items.iter().map(|item| &item.definition));
        self.tell(id, items_are_new(items.iter().map(|item| item.id)));
        self.tell(id, notice::done());
        self.tell(id, out_of_date());
        if let Some(guest) = self.guest_mut(id) {
            for item in items {
                guest.furniture.add(item);
            }
        }
    }
}
