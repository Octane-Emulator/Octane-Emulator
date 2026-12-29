//! People dealing by contracts.
//!
//! A room says who is to deal by what. They put what they give on a counter as they would before a chest, and once they mean it all
//! of it changes hands at once, or nothing does. The room is told what has come of it, for its triggers.

use std::sync::Arc;
use std::time::Duration;

use polaris_game::furniture::chest::{Keeps, Refusal, Settled, Stowed, refused, settled};
use polaris_game::furniture::wired::contract::{Outcome, Totals, Withdrawal};
use polaris_game::{ChestCall, Invitation, ItemId, Moved, VisitId, Who, WiredCommand};
use polaris_net::ConnectionId;

use super::chests::{Hand, Movement, News, amount_of, page, take_out};
use super::ledger::MOVABLES;
use super::{Hotel, Message, Moment};
use crate::account::packet::may_trade;
use crate::chest::counter::{Counter, Mistake, Offer};
use crate::chest::exchange::{Exchange, Given};
use crate::chest::ledger::{Deed, write_goods};
use crate::chest::{Emptied, Emptying, Filling, Part, Payment, Settlement, packet};
use crate::earnings::{Category, EarningsCare};
use crate::furniture::packet::{item_removed, out_of_date};
use crate::shop::notice::notice;
use crate::store::{Store, StoreError};

/// How long somebody's client waits to hear that something comes in place of what they were dealing by.
const PATIENCE: Duration = Duration::from_secs(1);

/// The notice for somebody whose chests are full, and who got the rest of what was given.
const EARNED: &str = "wired_chests.earnings";

/// What was done with a chest, by the client's numbers.
const PAID_BY_CONTRACT: i32 = 2;
const TRADED_BY_CONTRACT: i32 = 4;
const PASSED_ON: i32 = 5;

/// How much is kept for somebody whose deal the database is busy with. Whatever comes after that is too much.
const MOST_KEPT: usize = 16;

/// Somebody whose counter is empty, as the database is busy with what was on it. Their client shows it still, so nothing else goes
/// on until it has been told what has come of that.
#[derive(Debug)]
pub(super) struct Settling {
    user: i32,
    /// What has been wanted of them meanwhile, the first of it first.
    kept: Vec<Kept>,
}

/// Something that somebody is to do once their client is ready for it.
#[derive(Debug)]
pub(super) enum Kept {
    /// They are to deal by something, or nothing more is to come in place of what they were dealing by.
    Invitation(i32, VisitId, Option<Box<Invitation>>),
    /// They are not to deal any more.
    Withdrawal(i32, VisitId, Withdrawal),
    /// They want to put something in a chest.
    Chest(i32, VisitId, ChestCall),
}

impl Settling {
    pub(super) const fn of(user: i32) -> Self {
        Self {
            user,
            kept: Vec::new(),
        }
    }

    pub(super) fn keep(&mut self, what: Kept) {
        if self.kept.len() < MOST_KEPT {
            self.kept.push(what);
        }
    }
}

/// Everything of a deal while the database is busy with it.
#[derive(Debug)]
pub struct Deal {
    /// Who deals, and what they give.
    counter: Counter,
    /// What goes where.
    exchange: Exchange,
    /// What it comes into the chests with.
    batch: i64,
}

/// The owners who have to be allowed to trade, if the hotel says that they have to be.
#[derive(Debug, Clone, Default)]
pub(super) struct Vouched {
    owners: Vec<i32>,
    is_earned: bool,
    now: i64,
}

impl Vouched {
    /// Whether all of them are.
    pub(super) fn hold(&self, store: &dyn Store) -> Result<bool, StoreError> {
        Ok(
            self.owners.is_empty()
                || store.may_all_trade(&self.owners, self.is_earned, self.now)?,
        )
    }
}

impl Deal {
    /// The coins and the furniture that somebody gives.
    fn given(&self) -> (i32, i32) {
        let furniture = self.counter.offers.iter().filter(|offer| offer.coins <= 0);
        let furniture = i32::try_from(furniture.count()).unwrap_or(i32::MAX);
        (furniture, self.counter.coins())
    }

    fn has_returns(&self) -> bool {
        !self.exchange.got.is_empty()
    }

    fn coins_got(&self) -> i32 {
        let coins = self.exchange.got.iter().map(|share| share.coins);
        coins.fold(0, i32::saturating_add)
    }

    /// The same for the database.
    fn settlement(&self, care: &EarningsCare) -> Settlement {
        let user = self.counter.user;
        let grant = |user: i32, coins: i32, row: Category| {
            (coins > 0).then(|| Payment::from_wired(user, coins, row, care))
        };
        // What is worth coins goes with the first of them.
        let worth = self.counter.offers.iter().filter(|offer| offer.coins > 0);
        let mut worth: Vec<i32> = worth.map(|offer| offer.item.id.get()).collect();
        let fillings = self.exchange.given.iter().map(|given| Filling {
            page: page(&given.chest),
            user,
            items: match given.chest.size.keeps {
                Keeps::Coins => std::mem::take(&mut worth),
                Keeps::Furniture => given.items.iter().map(|id| id.get()).collect(),
            },
            coins: given.coins,
            batch: self.batch,
        });
        let fillings = fillings.collect();
        let mut emptyings = Vec::new();
        if self.has_returns() {
            let parts = self.exchange.got.iter().map(|share| Part {
                chest: share.chest.id,
                items: share.furniture.iter().map(|stowed| stowed.id).collect(),
                coins: share.coins,
            });
            emptyings.push(Emptying {
                user,
                parts: parts.collect(),
                payment: grant(user, self.coins_got(), Category::Games),
            });
        }
        emptyings.extend(self.passed_on().map(|given| Emptying {
            user: given.owner.0,
            parts: vec![Part {
                chest: given.chest.id,
                items: given.furniture_past().iter().map(|id| id.get()).collect(),
                coins: given.coins_past(),
            }],
            payment: grant(given.owner.0, given.coins_past(), Category::WiredChest),
        }));
        Settlement {
            fillings,
            emptyings,
        }
    }

    /// What goes through a chest to its owner.
    fn passed_on(&self) -> impl Iterator<Item = &Given> {
        let given = self.exchange.given.iter();
        given.filter(|given| given.past > 0)
    }
}

impl Hotel {
    /// The owners of some chests, as far as it matters whether they may trade.
    pub(super) fn vouched(&self, owners: impl Iterator<Item = i32>, now: Moment) -> Vouched {
        if !self.house.chests.needs_trading_owner {
            return Vouched::default();
        }
        let mut owners: Vec<i32> = owners.collect();
        owners.sort_unstable();
        owners.dedup();
        Vouched {
            owners,
            is_earned: self.house.trading_is_earned,
            now: now.seconds(),
        }
    }

    /// Whether everybody here may trade who has to. The database is asked about the others once it matters.
    fn may_owners_here(&self, counter: &Counter, now: Moment) -> bool {
        let chests = counter.usable();
        let vouched = self.vouched(chests.iter().map(|(_, owner)| *owner), now);
        let ids = vouched.owners.iter();
        let mut guests = ids
            .filter_map(|owner| self.connections.get(owner))
            .filter_map(|&id| self.guest(id));
        guests.all(|guest| may_trade(&guest.account, &self.house))
    }

    /// What is kept for somebody, if the database is busy with what was on their counter.
    pub(super) fn settling_of(&mut self, user: i32) -> Option<&mut Settling> {
        let mut settling = self.settling.iter_mut();
        settling.find(|settling| settling.user == user)
    }

    /// Somebody's client has been told what has come of it. What has been wanted of them meanwhile goes on.
    pub(super) fn end_settling(&mut self, user: i32, now: Moment) {
        let mut settling = self.settling.iter();
        let Some(place) = settling.position(|settling| settling.user == user) else {
            return;
        };
        for kept in self.settling.swap_remove(place).kept {
            match kept {
                Kept::Invitation(room, visit, invitation) => {
                    self.proposed(room, visit, invitation, now);
                }
                Kept::Withdrawal(room, visit, withdrawal) => {
                    self.withdrawn(room, visit, withdrawal, now);
                }
                Kept::Chest(room, visit, call) => self.chest_called(room, visit, call, now),
            }
        }
    }

    /// Triggers of a room hear what has come of a deal.
    pub(super) fn conclude(&self, room: i32, who: Option<Who>, item: ItemId, outcome: Outcome) {
        self.tell_room(room, WiredCommand::Conclude(who, item, outcome).into());
    }

    /// Whoever builds with wired reads in the monitor of a room why nothing has come of a deal.
    pub(super) fn note_no_deal(&self, room: i32, why: Refusal, item: ItemId) {
        self.tell_room(room, WiredCommand::NoteNoDeal(why, item).into());
    }

    /// Somebody is to deal by a contract, or whatever was to come in place of what they were dealing by has come.
    pub(super) fn proposed(
        &mut self,
        room: i32,
        visit: VisitId,
        invitation: Option<Box<Invitation>>,
        now: Moment,
    ) {
        let Some(id) = self.visits.get(&visit).map(|visit| visit.id) else {
            return;
        };
        let Some(guest) = self.guest(id) else {
            return;
        };
        let who = (guest.account.id, guest.account.name.clone());
        if let Some(settling) = self.settling_of(who.0) {
            return settling.keep(Kept::Invitation(room, visit, invitation));
        }
        let Some(invitation) = invitation else {
            return self.stop_waiting_for_a_deal(id);
        };
        // They may have left before the room had heard of it.
        if self.whereabouts(id) != Some((room, visit)) {
            return;
        }
        let Invitation {
            proposal,
            by,
            is_quiet,
            dealer,
        } = *invitation;
        let contract = proposal.contract;
        let is_busy = self.counters.iter().any(|counter| counter.user == who.0);
        let counter = Counter::dealing(who, (room, visit), Box::new(proposal), now.instant);
        let why = if is_busy {
            Refusal::Busy
        } else if !self.may_owners_here(&counter, now) {
            Refusal::OwnerMayNotTrade
        } else {
            return self.open_counter(id, counter, now);
        };
        self.tell(id, refused(why));
        self.note_no_deal(room, why, dealer);
        if !is_quiet {
            self.conclude(room, by, contract, Outcome::Failed(why));
        }
    }

    /// Somebody is not to deal any more by what they are dealing by.
    pub(super) fn withdrawn(
        &mut self,
        room: i32,
        visit: VisitId,
        withdrawal: Withdrawal,
        now: Moment,
    ) {
        let id = self.visits.get(&visit).map(|visit| visit.id);
        let user = self.visits.get(&visit).map(|visit| visit.user);
        if let Some(settling) = user.and_then(|user| self.settling_of(user)) {
            return settling.keep(Kept::Withdrawal(room, visit, withdrawal));
        }
        let who = Some(Who::Visitor(visit));
        let is_meant = |contract: ItemId| {
            let contracts = withdrawal.contracts.as_ref();
            contracts.is_none_or(|contracts| contracts.contains(&contract))
        };
        let counter = id.and_then(|id| self.counter_of(id));
        let contract = counter
            .and_then(|counter| counter.deal())
            .filter(|(by, proposal)| *by == visit && is_meant(proposal.contract))
            .map(|(_, proposal)| proposal.contract);
        let (Some(id), Some(contract)) = (id, contract) else {
            if let Some(item) = withdrawal.otherwise {
                self.conclude(room, who, item, Outcome::Failed(Refusal::CalledOff));
            }
            return;
        };
        if !withdrawal.is_replaced {
            return self.close_counter_for(id, Refusal::CalledOff, withdrawal.is_quiet);
        }
        if let Some(counter) = self.clear_counter(id) {
            let until = now.instant.checked_add(PATIENCE).unwrap_or(now.instant);
            self.replaced.push((until, counter.user));
            if !withdrawal.is_quiet {
                self.conclude(room, who, contract, Outcome::Failed(Refusal::CalledOff));
            }
        }
    }

    /// Whether something comes in place of what somebody was dealing by, as their client has yet to hear. It is not waited for any
    /// longer.
    pub(super) fn is_waiting_for_a_deal(&mut self, user: i32) -> bool {
        let before = self.replaced.len();
        self.replaced.retain(|&(_, waiting)| waiting != user);
        self.replaced.len() < before
    }

    /// Nothing has come in place of what they were dealing by, or it has, and they know.
    fn stop_waiting_for_a_deal(&mut self, id: ConnectionId) {
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        if self.is_waiting_for_a_deal(user) {
            self.tell(id, packet::closed(Refusal::CalledOff));
        }
    }

    /// Whoever has waited long enough is told that nothing comes.
    pub(super) fn end_waiting_for_deals(&mut self, now: Moment) {
        let is_over = |&(until, _): &(std::time::Instant, i32)| until <= now.instant;
        let over = self.replaced.iter().filter(|waiting| is_over(waiting));
        let over: Vec<ConnectionId> = over
            .filter_map(|(_, user)| self.connections.get(user).copied())
            .collect();
        for id in over {
            self.stop_waiting_for_a_deal(id);
        }
        // Nobody is left to be told.
        self.replaced.retain(|waiting| !is_over(waiting));
    }

    /// Somebody may have agreed to what they cannot have.
    pub(super) fn look_over_deal(&mut self, id: ConnectionId) {
        let Some(counter) = self.counter_of(id) else {
            return;
        };
        if counter.is_enough() && !counter.is_covered() {
            counter.disagree();
            self.tell(id, packet::mistake(Mistake::NothingForIt));
        }
    }

    /// Somebody means it, and is right to.
    pub(super) fn settle_deal(&mut self, id: ConnectionId, now: Moment) {
        let Some(counter) = self.counter_of(id) else {
            return;
        };
        let owners: Vec<i32> = counter.usable().iter().map(|(_, owner)| *owner).collect();
        let exchange = match Exchange::of(counter) {
            Ok(exchange) => exchange,
            Err(why) => return self.close_counter(id, why),
        };
        let Some(counter) = self.leave_counter(id) else {
            return exchange.undo();
        };
        for share in &exchange.got {
            self.show_chest_moved(counter.room, &share.chest, take_out(&share.furniture));
        }
        let vouched = self.vouched(owners.into_iter(), now);
        self.settling.push(Settling::of(counter.user));
        let deal = Deal {
            counter,
            exchange,
            batch: self.next_batch(now),
        };
        let settlement = deal.settlement(&self.house.earnings);
        self.ask_to_settle(deal, settlement, vouched);
    }

    fn ask_to_settle(&self, deal: Deal, settlement: Settlement, vouched: Vouched) {
        self.desk.ask(
            MOVABLES,
            move |store| {
                if !vouched.hold(store)? {
                    return Ok(Err(Refusal::OwnerMayNotTrade));
                }
                let settled = store.settle_deal(&settlement)?;
                Ok(settled.ok_or(Refusal::FundsGone))
            },
            move |settled| {
                Message::Chest(Box::new(News::Dealt {
                    deal: Box::new(deal),
                    settled,
                }))
            },
        );
    }

    /// Everything has changed hands, or nothing has.
    pub(super) fn dealt(
        &mut self,
        deal: Deal,
        settled: Result<Result<Vec<Emptied>, Refusal>, StoreError>,
        now: Moment,
    ) {
        let settled = settled.unwrap_or_else(|error| {
            tracing::error!(user = deal.counter.user, %error, "nothing comes of a deal");
            Err(Refusal::FundsGone)
        });
        let user = deal.counter.user;
        match settled {
            Ok(emptied) => self.deal_done(&deal, emptied, now),
            Err(why) => self.deal_undone(deal, why),
        }
        self.end_settling(user, now);
    }

    fn deal_undone(&mut self, deal: Deal, why: Refusal) {
        deal.exchange.undo();
        let counter = deal.counter;
        for share in &deal.exchange.got {
            let moved = Moved {
                out: Vec::new(),
                into: share.furniture.clone(),
            };
            self.show_chest_moved(counter.room, &share.chest, moved);
        }
        let contract = counter
            .deal()
            .map(|(visit, proposal)| (visit, proposal.contract));
        if let Some(&id) = self.connections.get(&counter.user) {
            self.hand_back_offers(id, counter.offers);
            self.tell(id, packet::closed(why));
        }
        if let Some((visit, contract)) = contract {
            let who = Some(Who::Visitor(visit));
            self.note_no_deal(counter.room, why, contract);
            self.conclude(counter.room, who, contract, Outcome::Failed(why));
        }
    }

    fn deal_done(&mut self, deal: &Deal, emptied: Vec<Emptied>, now: Moment) {
        let user = deal.counter.user;
        let mut emptied = emptied.into_iter();
        self.take_from_dealer(deal);

        let times = deal.counter.times();
        let deal_of = deal.counter.deal();
        let contract = deal_of.map(|(visit, proposal)| (visit, proposal.contract));
        let number = contract.map_or(0, |(_, contract)| contract.get());
        let deed = Deed {
            key: self.next_batch(now),
            method: if deal.has_returns() {
                TRADED_BY_CONTRACT
            } else {
                PAID_BY_CONTRACT
            },
            about: format!("{number}, x{times}"),
        };
        self.note_deal(deal, &deed, now);
        if deal.has_returns()
            && let Some(got) = emptied.next()
        {
            self.pay_out_of_chest(user, got, deal.coins_got(), now);
        }
        let passed_on: Vec<Given> = deal.passed_on().cloned().collect();
        let mut owners = Vec::new();
        for (given, got) in passed_on.iter().zip(emptied) {
            self.pass_on_to_owner(deal, given, now);
            let (owner, _) = given.owner;
            self.pay_out_of_chest(owner, got, given.coins_past(), now);
            if !owners.contains(&owner) {
                owners.push(owner);
            }
        }
        for owner in owners {
            if let Some(&id) = self.connections.get(&owner) {
                self.tell(id, notice(EARNED, &[("display", "BUBBLE")]));
            }
        }

        if let Some(&id) = self.connections.get(&user) {
            self.tell(id, packet::done());
            self.tell(
                id,
                settled(if deal.has_returns() {
                    Settled::Traded
                } else {
                    Settled::Paid
                }),
            );
        }
        if let Some((visit, contract)) = contract {
            let got = deal.counter.due().terms();
            let totals = Totals::new(times, deal.given(), &got);
            let who = Some(Who::Visitor(visit));
            self.conclude(deal.counter.room, who, contract, Outcome::Done(totals));
        }
    }

    /// Whoever has dealt does not have any more what they gave.
    fn take_from_dealer(&self, deal: &Deal) {
        let Some(&id) = self.connections.get(&deal.counter.user) else {
            return;
        };
        let is_furniture = |offer: &&Offer| offer.coins <= 0;
        for offer in deal.counter.offers.iter().filter(is_furniture) {
            self.tell(id, item_removed(offer.item.shown_id()));
        }
        self.tell(id, out_of_date());
    }

    /// Puts into the chests what goes there, and has it written down what became of each.
    fn note_deal(&self, deal: &Deal, deed: &Deed, now: Moment) {
        let counter = &deal.counter;
        let movement = |chest: &Arc<_>, owner: i32| Movement {
            room: counter.room,
            chest: Arc::clone(chest),
            owner,
            user: counter.user,
            name: counter.name.clone(),
            amount: 0,
            after: 0,
            goods: String::new(),
            part_of: Some(deed.clone()),
            by: Hand::Theirs,
            moved: Moved::default(),
        };
        for given in &deal.exchange.given {
            let chest = &given.chest;
            let stays = given.stays();
            chest.expect(stays.saturating_neg());
            // What there is no room for is its owner's already, so nobody finds it in there.
            chest.put_coins(given.coins.saturating_sub(given.coins_past()));
            let stowed = self.stow_given(deal, given);
            let past = given.furniture_past();
            let is_past = |stowed: &Stowed| past.contains(&ItemId::new(stowed.id));
            chest.put(stowed.iter().filter(|stowed| !is_past(stowed)).cloned());
            // What came out had come out before.
            let mut came_out = deal.exchange.got.iter();
            let came_out = came_out.find(|share| share.chest.id == chest.id);
            let came_out = came_out.map_or(0, amount_of);
            let after = chest.amount().saturating_add(came_out);
            let after = after.saturating_add(given.past);
            let (owner, _) = given.owner;
            if given.coins > 0 {
                let movement = Movement {
                    amount: given.coins,
                    after,
                    ..movement(chest, owner)
                };
                self.note_movement(movement, now);
                continue;
            }
            // It takes as much as there is room for, and then the rest.
            let over = given.furniture_over();
            let is_over = |stowed: &Stowed| over.contains(&ItemId::new(stowed.id));
            let (over, fits): (Vec<Stowed>, Vec<Stowed>) = stowed.into_iter().partition(is_over);
            let before_the_rest = after.saturating_sub(given.over);
            for (part, after) in [(fits, before_the_rest), (over, after)] {
                if part.is_empty() {
                    continue;
                }
                let movement = Movement {
                    amount: i32::try_from(part.len()).unwrap_or(i32::MAX),
                    after,
                    goods: write_goods(&part),
                    moved: Moved {
                        out: Vec::new(),
                        into: part.into_iter().filter(|stowed| !is_past(stowed)).collect(),
                    },
                    ..movement(chest, owner)
                };
                self.note_movement(movement, now);
            }
        }
        for share in &deal.exchange.got {
            let movement = Movement {
                amount: amount_of(share).saturating_neg(),
                after: share.chest.amount(),
                goods: write_goods(&share.furniture),
                by: Hand::Wired,
                ..movement(&share.chest, share.owner)
            };
            self.note_movement(movement, now);
        }
    }

    /// The furniture that somebody has given to a chest, as it would be in there.
    fn stow_given(&self, deal: &Deal, given: &Given) -> Vec<Stowed> {
        let is_in_it = |offer: &&Offer| given.items.contains(&offer.item.id);
        let offers = deal.counter.offers.iter().filter(is_in_it);
        let stowed = offers.map(|offer| self.catalogue.stow_item(&offer.item, deal.batch));
        stowed.collect()
    }

    /// Has it written down that an owner has what there was no room for in their chest.
    fn pass_on_to_owner(&mut self, deal: &Deal, given: &Given, now: Moment) {
        let past = given.furniture_past();
        let mut goods = self.stow_given(deal, given);
        goods.retain(|stowed| past.contains(&ItemId::new(stowed.id)));
        let (owner, name) = &given.owner;
        let guest = self.connections.get(owner).and_then(|&id| self.guest(id));
        let movement = Movement {
            room: deal.counter.room,
            chest: Arc::clone(&given.chest),
            owner: *owner,
            user: *owner,
            // They may have another name since the room was opened.
            name: guest.map_or_else(|| name.to_string(), |guest| guest.account.name.clone()),
            amount: given.past.saturating_neg(),
            after: given.chest.amount(),
            goods: write_goods(&goods),
            part_of: Some(Deed {
                key: self.next_batch(now),
                method: PASSED_ON,
                about: String::new(),
            }),
            by: Hand::Nobody,
            moved: Moved::default(),
        };
        self.note_movement(movement, now);
    }
}
