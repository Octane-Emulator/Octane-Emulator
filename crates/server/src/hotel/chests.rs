//! What goes into chests and comes out of them.
//!
//! The rooms say who may do what with a chest. What comes out is out from the moment somebody is to get it, so that nobody
//! else does, and goes back if the database does not have it. What goes in is in there once the database says so.

use std::sync::Arc;

use polaris_game::furniture::chest::{
    self, Alert, Chest, Entry as Line, Keeps, Refusal, Settled, Stowed, Watch, sum_up,
};
use polaris_game::furniture::wired::Earnings;
use polaris_game::furniture::wired::contract::{Outcome, Totals};
use polaris_game::{
    ChestCall, ChestCommand, ChestDeed, ChestGift, ChestInsight, ChestQuestion, ChestShare,
    ChestWish, Coming, Command, GiftReason, Item, ItemId, Moved, Ongoing, VisitId, Wanted, Who,
};
use polaris_net::ConnectionId;

use super::contracts::{Deal, Kept, Settling, Vouched};
use super::entrance::key;
use super::ledger::MOVABLES;
use super::{Hotel, Message, Moment};
use crate::account::packet::may_trade;
use crate::chest::counter::{Aim, Counter, Offer, is_kept};
use crate::chest::ledger::{self, Deed, Details, Overview, Query, write_goods};
use crate::chest::{
    Emptied, Emptying, Enlarging, Filling, Notice, Page, Part, Payment, packet, settings,
};
use crate::command::packet::alert;
use crate::earnings::packet::news;
use crate::earnings::{Category, EarningsCare};
use crate::furniture::packet::{item_removed, items_are_new, out_of_date};
use crate::purse::{Booking, Currency, Name, Verdict, Worth};
use crate::session::ChestRequest;
use crate::store::{Desk, StoreError};

/// The key at the desk for what was done with chests, which is written down as it comes and read a page at a time.
const LOG: u64 = u64::MAX - 1;

/// What comes of making a chest larger, by the client's numbers.
const ENLARGED: i32 = 0;
const LOCKED_ACCOUNT: i32 = 1;
const AS_LARGE_AS_IT_GETS: i32 = 2;
const GONE: i32 = 4;
const TOO_FEW_CREDITS: i32 = 5;
const TOO_FEW_DIAMONDS: i32 = 6;

/// How wired gives something out of a chest, by the client's numbers for it.
const BY_BOX: i32 = 1;
const BY_CONTRACT: i32 = 3;

/// The names of the texts that say what is wrong with what a chest is to be called.
const BAD_NAME: &str = "wiredfurni.error.unacceptable_chest_name";
const BAD_DESCRIPTION: &str = "wiredfurni.error.unacceptable_chest_desc";

/// Something has become of what goes into a chest or comes out of one.
#[derive(Debug)]
pub enum News {
    /// Something is in there, or not.
    Filled {
        /// Who puts it there, and what else they do not.
        counter: Box<Counter>,
        /// The chest, and whose it is.
        into: (Arc<Chest>, i32),
        /// What of it is on its way, and for how much there is no room left meanwhile.
        offers: Vec<Offer>,
        /// How much that is.
        amount: i32,
        /// What it comes in with.
        batch: i64,
        /// Which of it is in there.
        filled: Result<Vec<i32>, StoreError>,
    },
    /// Somebody has what was in chests, or not.
    Emptied {
        /// Who gets what.
        outing: Box<Outing>,
        /// What of it they have, or why they do not.
        emptied: Result<Result<Emptied, Refusal>, StoreError>,
    },
    /// Somebody has dealt by a contract, or not.
    Dealt {
        /// Everything about it.
        deal: Box<Deal>,
        /// What has come of it, or why nothing has.
        settled: Result<Result<Vec<Emptied>, Refusal>, StoreError>,
    },
    /// A chest is larger, or not.
    Enlarged {
        /// Whose it is.
        user: i32,
        /// The room it is in.
        room: i32,
        /// The chest.
        chest: Arc<Chest>,
        /// How often it has been made larger.
        level: i32,
        /// What was paid.
        paid: Vec<(Currency, i32)>,
        /// What the books say of it.
        verdict: Result<Verdict, StoreError>,
    },
    /// Something has run out. If it was a chest with anything in it, somebody has that now.
    Released(Result<Option<(i32, Emptied)>, StoreError>),
    /// A page of what was done with chests has been looked up.
    Page(ConnectionId, Query, Result<Overview, StoreError>),
    /// Everything about one thing has been.
    Details(
        ConnectionId,
        ChestInsight,
        Result<Option<Details>, StoreError>,
    ),
    /// What somebody was to be told once they are back has been.
    Notices(ConnectionId, Result<Vec<Notice>, StoreError>),
}

/// Something that comes out of chests.
#[derive(Debug)]
pub struct Outing {
    /// Who gets it.
    user: i32,
    /// What they are called.
    name: String,
    /// The room.
    room: i32,
    /// What, and out of which chest.
    parts: Vec<ChestShare>,
    /// If wired gives it to them, how it does.
    gift: Option<Giving>,
}

/// How wired gives somebody something.
#[derive(Debug)]
struct Giving {
    /// Whom triggers hear of it about, if anybody.
    by: Option<Who>,
    /// The owners who may have to be allowed to trade.
    owners: Vec<i32>,
    /// What they are told with it.
    text: String,
    /// Whether that is shown at once.
    is_shown: bool,
    /// What gives it, and how much of it, for whoever reads what was done.
    about: String,
    /// What gives it.
    why: GiftReason,
    /// What the coins among it are earned by.
    earned_by: Earnings,
    /// How many times they get it.
    times: i32,
    /// It is on its way until this is gone.
    _coming: Coming,
    /// Whether triggers do not hear of it, or, if a contract says so, not of nothing coming of it.
    is_quiet: bool,
}

impl Outing {
    /// What wired gives somebody.
    fn of_gift(user: i32, room: i32, gift: ChestGift) -> Self {
        Self {
            user,
            name: gift.name,
            room,
            parts: gift.parts,
            gift: Some(Giving {
                by: gift.by,
                owners: gift.owners,
                _coming: gift.coming,
                text: gift.text,
                is_shown: gift.is_shown,
                about: gift.about,
                why: gift.why,
                earned_by: gift.earned_by,
                times: gift.times,
                is_quiet: gift.is_quiet,
            }),
        }
    }

    fn coins(&self) -> i32 {
        let coins = self.parts.iter().map(|part| part.coins);
        coins.fold(0, i32::saturating_add)
    }

    /// The same for the database. What wired gives in coins waits in the window for that, where the hotel has it so.
    fn emptying(&self, care: &EarningsCare) -> Emptying {
        let parts = self.parts.iter().map(|part| Part {
            chest: part.chest.id,
            items: part.furniture.iter().map(|stowed| stowed.id).collect(),
            coins: part.coins,
        });
        let coins = self.coins();
        let payment = match (&self.gift, self.parts.first()) {
            _ if coins <= 0 => None,
            (Some(giving), _) => {
                let row = match giving.earned_by {
                    Earnings::Games => Category::Games,
                    Earnings::Agency => Category::Agency,
                };
                Some(Payment::from_wired(self.user, coins, row, care))
            }
            (None, Some(part)) => {
                let booking = taken_out(self.user, part.chest.id, coins);
                Some(Payment::AtOnce(booking))
            }
            (None, None) => None,
        };
        Emptying {
            user: self.user,
            parts: parts.collect(),
            payment,
        }
    }

    /// What becomes of each chest.
    fn movements(&self, key: i64) -> impl Iterator<Item = Movement> {
        let deed = self.gift.as_ref().map(|giving| Deed {
            key,
            method: match giving.why {
                GiftReason::Box(_) => BY_BOX,
                GiftReason::Contract(..) => BY_CONTRACT,
            },
            about: giving.about.clone(),
        });
        self.parts.iter().map(move |part| Movement {
            room: self.room,
            chest: Arc::clone(&part.chest),
            owner: part.owner,
            user: self.user,
            name: self.name.clone(),
            amount: amount_of(part).saturating_neg(),
            after: part.left,
            goods: write_goods(&part.furniture),
            by: if deed.is_some() {
                Hand::Wired
            } else {
                Hand::Theirs
            },
            part_of: deed.clone(),
            moved: take_out(&part.furniture),
        })
    }
}

/// How much comes out of a chest.
pub(super) fn amount_of(part: &ChestShare) -> i32 {
    match part.chest.size.keeps {
        Keeps::Coins => part.coins,
        Keeps::Furniture => i32::try_from(part.furniture.len()).unwrap_or(i32::MAX),
    }
}

/// This is not in a chest any more.
pub(super) fn take_out(furniture: &[Stowed]) -> Moved {
    Moved {
        out: furniture.iter().map(|stowed| stowed.id).collect(),
        into: Vec::new(),
    }
}

/// By whose hand something goes into a chest or comes out of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hand {
    /// By that of whoever puts it in or gets it.
    Theirs,
    /// Wired gives it to them.
    Wired,
    /// It is passed on to the owner, as there is no room for it.
    Nobody,
}

/// Something that has gone into a chest, or come out of it.
pub(super) struct Movement {
    pub(super) room: i32,
    pub(super) chest: Arc<Chest>,
    pub(super) owner: i32,
    pub(super) user: i32,
    pub(super) name: String,
    /// How much went in, or, below zero, came out.
    pub(super) amount: i32,
    /// How much there was then. By now more may have come out for somebody else.
    pub(super) after: i32,
    pub(super) goods: String,
    /// The transaction it was a part of, if it was of one.
    pub(super) part_of: Option<Deed>,
    pub(super) by: Hand,
    pub(super) moved: Moved,
}

impl Movement {
    /// The line that says so.
    fn line(&self, now: i64) -> ledger::Line {
        ledger::Line {
            room: self.room,
            chest: self.chest.id,
            keeps: self.chest.size.keeps,
            user: self.user,
            name: self.name.clone(),
            amount: self.amount,
            is_by_wired: self.by != Hand::Theirs,
            goods: self.goods.clone(),
            at: now,
            part_of: self.part_of.clone(),
        }
    }

    /// Writes it into the history of the chest as well.
    fn note(&self, now: Moment) {
        self.chest.note(Line {
            at: now.millis,
            name: self.name.clone(),
            amount: self.amount,
        });
    }

    /// What the owner of the chest wants to be told of it, if that is so at all.
    fn notices(&self) -> Vec<Notice> {
        if self.by == Hand::Nobody {
            return Vec::new();
        }
        let much = self.amount.saturating_abs();
        let capacity = self.chest.capacity();
        let before = self.after.saturating_sub(self.amount);
        let nobody = String::new;
        let done = if self.by == Hand::Wired {
            Some((Alert::ByWired, nobody(), much))
        } else if self.user == self.owner {
            None
        } else if self.amount > 0 {
            Some((Alert::Given, self.name.clone(), much))
        } else {
            Some((Alert::Taken, self.name.clone(), much))
        };
        let is_full = self.after >= capacity && before < capacity;
        let full = is_full.then(|| (Alert::Full, nobody(), self.after));
        let is_empty = self.after <= 0 && before > 0;
        let empty = is_empty.then(|| (Alert::Empty, nobody(), 0));

        let inside = self.chest.inside();
        let alerts = inside.care.alerts;
        let news = [done, full, empty].into_iter().flatten();
        news.filter(|(alert, ..)| alerts.has(*alert) && alerts.when != Watch::Never)
            .map(|(alert, by, amount)| Notice {
                chest: self.chest.id,
                reason: alert.number(),
                name: inside.care.name.clone(),
                by,
                amount,
                room: self.room,
            })
            .collect()
    }
}

fn taken_out(user: i32, chest: ItemId, coins: i32) -> Booking {
    let chest = chest.get();
    Booking {
        name: Name::New(format!("wired-chest-withdraw:{chest}"), String::new()),
        user,
        by: Some(user),
        what: "wired_chest_withdraw",
        reason: "wired.chest.withdraw".to_owned(),
        currency: Currency::CREDITS,
        amount: coins,
        item: Some(chest),
        note: "Coins taken out of a wired coin chest".to_owned(),
    }
}

/// A chest as it is to be written down.
pub(super) fn page(chest: &Chest) -> Page {
    let inside = chest.inside();
    Page {
        chest: chest.id,
        keeps: chest.size.keeps,
        level: inside.level,
        settings: settings::write(chest.size, &inside),
    }
}

/// Has it written down how a chest is set. However often that changes meanwhile, it is written once.
pub(super) fn keep_chest(desk: &Desk, chest: &Arc<Chest>) {
    if !chest.is_to_be_written(true) {
        let chest = Arc::clone(chest);
        desk.note(MOVABLES, "how a chest is set", move |store| {
            chest.is_to_be_written(false);
            store.keep_chest(&page(&chest))
        });
    }
}

impl Hotel {
    /// Somebody's client asks something of a chest.
    pub(super) fn see_to_chests(&mut self, id: ConnectionId, request: ChestRequest, now: Moment) {
        match request {
            ChestRequest::Wish(chest, wish) => {
                let wish = self.word_wish(id, wish);
                self.act(id, |visit| {
                    Command::Chests(ChestCommand::Wish(visit, chest, wish))
                });
            }
            ChestRequest::LockAll(is_locked, of_everybody) => self.act(id, |visit| {
                Command::Chests(if is_locked {
                    ChestCommand::LockAll(visit, of_everybody)
                } else {
                    ChestCommand::UnlockAll(visit, of_everybody)
                })
            }),
            ChestRequest::Log((size, number, about), chest) => {
                let question = ChestQuestion::Page {
                    size,
                    number,
                    about,
                    chest,
                };
                self.act(id, |visit| {
                    Command::Chests(ChestCommand::Ask(visit, question))
                });
            }
            ChestRequest::Details(deed) => {
                self.act(id, |visit| {
                    Command::Chests(ChestCommand::Ask(visit, ChestQuestion::Details(deed)))
                });
            }
            ChestRequest::Offer(items) => self.put_on_counter(id, &items),
            ChestRequest::TakeBack(items) => self.take_off_counter(id, &items),
            ChestRequest::Agree => {
                if let Some(counter) = self.counter_of(id) {
                    counter.agree(now.instant);
                    self.show_counter(id);
                }
            }
            ChestRequest::Confirm => self.fill_chest(id, now),
            ChestRequest::CallOff => self.close_counter(id, Refusal::NotAgreed),
        }
    }

    /// Says what is wrong with what somebody wants a chest to be called.
    fn word_wish(&self, id: ConnectionId, wish: ChestWish) -> ChestWish {
        let ChestWish::Arrange(plan, _) = wish else {
            return wish;
        };
        let author = self.guest(id).map(|guest| &guest.account);
        let is_fine =
            |text: &str| author.is_none_or(|author| self.editor.censor_for(text, author) == text);
        let fault = if !is_fine(&plan.name) {
            Some(BAD_NAME)
        } else if !is_fine(&plan.description) {
            Some(BAD_DESCRIPTION)
        } else {
            None
        };
        ChestWish::Arrange(plan, fault)
    }

    /// Somebody wants something with a chest that the room has left to the hotel.
    pub(super) fn chest_called(&mut self, room: i32, visit: VisitId, call: ChestCall, now: Moment) {
        let Some(id) = self.visits.get(&visit).map(|visit| visit.id) else {
            return;
        };
        if let ChestDeed::Enlarge(levels) = call.deed {
            return self.enlarge_chest(id, room, &call.chest, levels);
        }
        let Some(guest) = self.guest(id) else {
            return;
        };
        let refusal = if !may_trade(&guest.account, &self.house) {
            Some(Refusal::MayNotTrade)
        } else if !call.is_allowed {
            Some(Refusal::Forbidden)
        } else {
            None
        };
        if let Some(refusal) = refusal {
            return self.tell(id, chest::refused(refusal));
        }
        let user = guest.account.id;
        if matches!(call.deed, ChestDeed::Fill)
            && let Some(settling) = self.settling_of(user)
        {
            return settling.keep(Kept::Chest(room, visit, call));
        }
        let Some(guest) = self.guest(id) else {
            return;
        };
        match call.deed {
            // They may have left before the room had heard of it.
            ChestDeed::Fill if self.whereabouts(id) != Some((room, visit)) => {}
            ChestDeed::Fill if self.is_dealing(guest.account.id) => {
                self.tell(id, chest::refused(Refusal::Busy));
            }
            ChestDeed::Fill => {
                let who = (guest.account.id, guest.account.name.clone());
                let counter = Counter::new(who, room, call.chest, now.instant);
                self.open_counter(id, counter, now);
            }
            ChestDeed::Take(what) => {
                self.take_from_chest(id, room, (call.chest, call.owner), &what, now);
            }
            ChestDeed::Enlarge(_) => {}
        }
    }

    /// Somebody takes something out of a chest.
    fn take_from_chest(
        &self,
        id: ConnectionId,
        room: i32,
        (chest, owner): (Arc<Chest>, i32),
        what: &Wanted,
        now: Moment,
    ) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let (coins, furniture) = match (chest.size.keeps, what) {
            (Keeps::Coins, Wanted::Coins(most)) => (chest.take_coins(*most), Vec::new()),
            (Keeps::Coins, Wanted::Everything) => (chest.take_coins(i32::MAX), Vec::new()),
            (Keeps::Furniture, Wanted::Everything) => (0, chest.take(usize::MAX, |_| true)),
            (
                Keeps::Furniture,
                Wanted::Furniture {
                    is_wall,
                    sprite,
                    poster,
                    count,
                },
            ) => {
                let most = usize::try_from(*count).unwrap_or(0);
                let is_like = |stowed: &Stowed| {
                    stowed.is_wall == *is_wall
                        && stowed.sprite == *sprite
                        && (!is_wall || stowed.poster == *poster)
                };
                (0, chest.take(most, is_like))
            }
            _ => return,
        };
        if coins == 0 && furniture.is_empty() {
            return;
        }
        let left = chest.amount();
        let outing = Outing {
            user: guest.account.id,
            name: guest.account.name.clone(),
            room,
            parts: vec![ChestShare {
                chest,
                owner,
                coins,
                furniture,
                left,
            }],
            gift: None,
        };
        self.empty_chests(outing, now);
    }

    /// Wired gives somebody what was in chests.
    pub(super) fn chest_gave(&self, room: i32, visit: VisitId, gift: ChestGift, now: Moment) {
        let user = self.visits.get(&visit).map(|visit| visit.user);
        let outing = Outing::of_gift(user.unwrap_or_default(), room, gift);
        if user.is_some() {
            self.empty_chests(outing, now);
        } else {
            self.put_back(&outing);
        }
    }

    /// Nobody gets anything: it is in the chests again.
    fn put_back(&self, outing: &Outing) {
        for part in &outing.parts {
            part.put_back();
            let ids = part.furniture.iter().map(|stowed| stowed.id);
            let moved = Moved {
                out: ids.collect(),
                into: part.furniture.clone(),
            };
            self.show_chest_moved(outing.room, &part.chest, moved);
        }
    }

    /// Somebody has got something out of chests in a hotel that closes. It is written down with all that comes of it.
    pub(super) fn chest_gave_last(&mut self, room: i32, user: i32, gift: ChestGift, now: Moment) {
        let outing = Outing::of_gift(user, room, gift);
        let emptying = outing.emptying(&self.house.earnings);
        let vouched = self.vouched_for(&outing, now);
        let movements: Vec<Movement> = outing.movements(self.next_batch(now)).collect();
        self.desk
            .note(MOVABLES, "what comes out of chests", move |store| {
                if !vouched.hold(store)? || store.empty_chests(&emptying)?.is_none() {
                    return Ok(());
                }
                let at = now.seconds();
                let lines: Vec<ledger::Line> = movements.iter().map(|one| one.line(at)).collect();
                store.log_chests(&lines)?;
                for movement in &movements {
                    movement.note(now);
                    store.keep_chest(&page(&movement.chest))?;
                    for notice in movement.notices() {
                        store.leave_notice(movement.owner, &notice, at)?;
                    }
                }
                Ok(())
            });
    }

    /// The owners who have to be allowed to trade for somebody to get this.
    fn vouched_for(&self, outing: &Outing, now: Moment) -> Vouched {
        let owners = outing.gift.as_ref().map(|giving| &*giving.owners);
        let owners = owners.unwrap_or_default().iter();
        self.vouched(owners.copied(), now)
    }

    fn empty_chests(&self, outing: Outing, now: Moment) {
        let emptying = outing.emptying(&self.house.earnings);
        let vouched = self.vouched_for(&outing, now);
        self.desk.ask(
            MOVABLES,
            move |store| {
                if !vouched.hold(store)? {
                    return Ok(Err(Refusal::OwnerMayNotTrade));
                }
                let emptied = store.empty_chests(&emptying)?;
                Ok(emptied.ok_or(Refusal::FundsGone))
            },
            move |emptied| {
                Message::Chest(Box::new(News::Emptied {
                    outing: Box::new(outing),
                    emptied,
                }))
            },
        );
    }

    /// Something has become of a chest.
    pub(super) fn chest_moved(&mut self, news: News, now: Moment) {
        match news {
            News::Filled {
                counter,
                into,
                offers,
                amount,
                batch,
                filled,
            } => {
                into.0.expect(amount.saturating_neg());
                let ids = filled.unwrap_or_else(|error| {
                    tracing::error!(user = counter.user, %error, "nothing goes into a chest");
                    Vec::new()
                });
                self.chest_filled(&counter, into, (offers, batch), &ids, now);
                self.end_settling(counter.user, now);
            }
            News::Dealt { deal, settled } => self.dealt(*deal, settled, now),
            News::Emptied { outing, emptied } => self.chest_emptied(&outing, emptied, now),
            News::Enlarged {
                user,
                room,
                chest,
                level,
                paid,
                verdict,
            } => self.chest_enlarged(user, room, &chest, level, &paid, verdict),
            News::Released(released) => match released {
                Ok(Some((owner, emptied))) => self.chest_released(owner, emptied, now),
                Ok(None) => {}
                Err(error) => tracing::error!(%error, "what has run out is still there"),
            },
            News::Page(id, query, page) => match page {
                Ok(page) => {
                    let timezone = &self.house.timezone;
                    self.tell(id, packet::log(query.room, query.chest, &page, timezone));
                }
                Err(error) => tracing::error!(%error, "nobody can say what was done with chests"),
            },
            News::Details(id, insight, details) => match details {
                Ok(Some(details)) => {
                    let is_theirs = |chest: &ItemId| insight.theirs.contains(chest);
                    if insight.is_whole || details.chests.iter().any(is_theirs) {
                        self.tell(id, packet::details(&details, &self.house.timezone));
                    }
                }
                Ok(None) => {}
                Err(error) => tracing::error!(%error, "nobody can say what was done with chests"),
            },
            News::Notices(id, notices) => match notices {
                Ok(notices) => {
                    for notice in &notices {
                        self.tell(id, packet::notice(notice));
                    }
                }
                Err(error) => tracing::error!(%error, "nobody knows what became of chests"),
            },
        }
    }

    /// Somebody has what was in chests, or it is back in there.
    fn chest_emptied(
        &mut self,
        outing: &Outing,
        emptied: Result<Result<Emptied, Refusal>, StoreError>,
        now: Moment,
    ) {
        let user = outing.user;
        let coins = outing.coins();
        let emptied = match emptied {
            Ok(Ok(emptied)) => emptied,
            refused => {
                tracing::error!(user, ?refused, "nothing comes out of a chest");
                self.put_back(outing);
                if coins > 0
                    && let Some(guest) = self.guest_called(user)
                    && let Some(pocket) = guest.account.purse.shown_in()
                    && outing.gift.is_some()
                {
                    pocket.settle_money(Currency::CREDITS.get(), coins, None);
                }
                if let Some(giving) = &outing.gift {
                    let why = refused.ok().and_then(Result::err);
                    self.gift_kept(outing, giving, why.unwrap_or(Refusal::FundsGone));
                }
                return;
            }
        };
        if emptied.waits.is_some()
            && let Some(guest) = self.guest_called(user)
            && let Some(pocket) = guest.account.purse.shown_in()
        {
            pocket.settle_money(Currency::CREDITS.get(), coins, None);
        }
        if outing.gift.is_some()
            && let Some(line) = &emptied.line
            && let Some(guest) = self.guest_called(user)
        {
            guest
                .account
                .purse
                .settle_gift(Currency::CREDITS, line, coins);
            self.tell_balance(user, Currency::CREDITS, coins);
            self.hand_out_of_chest(user, emptied, now);
        } else {
            self.pay_out_of_chest(user, emptied, coins, now);
        }

        let key = self.next_batch(now);
        for movement in outing.movements(key) {
            self.note_movement(movement, now);
        }
        let id = self.connections.get(&user).copied();
        let Some(giving) = &outing.gift else {
            if let Some(id) = id {
                self.tell(id, chest::settled(Settled::TakenOut));
            }
            return;
        };
        let furniture = outing.parts.iter().flat_map(|part| &part.furniture);
        let given = sum_up(coins, furniture);
        if let Some(id) = id {
            let rewarded = Settled::Rewarded(&given, &giving.text, giving.is_shown);
            self.tell(id, chest::settled(rewarded));
        }
        let totals = Totals::new(giving.times, (0, 0), &given);
        self.gift_concluded(outing, giving, Outcome::Done(totals));
    }

    /// Wired does not give somebody anything after all.
    fn gift_kept(&self, outing: &Outing, giving: &Giving, why: Refusal) {
        if let GiftReason::Contract(_, dealer) = giving.why {
            if let Some(&id) = self.connections.get(&outing.user) {
                self.tell(id, chest::refused(why));
            }
            self.note_no_deal(outing.room, why, dealer);
        }
        self.gift_concluded(outing, giving, Outcome::Failed(why));
    }

    /// Triggers of the room hear of it, unless they are not to.
    fn gift_concluded(&self, outing: &Outing, giving: &Giving, outcome: Outcome) {
        // There is an end to what a contract gives, and to how much of it is on its way, so triggers can hear of that.
        let is_heard = matches!(
            (giving.why, outcome),
            (GiftReason::Contract(..), Outcome::Done(_))
        );
        if is_heard || !giving.is_quiet {
            self.conclude(outing.room, giving.by, giving.why.item(), outcome);
        }
    }

    /// Somebody has coins and furniture out of chests, by this line in the books.
    pub(super) fn pay_out_of_chest(
        &mut self,
        user: i32,
        emptied: Emptied,
        coins: i32,
        now: Moment,
    ) {
        if let Some(category) = emptied.waits {
            self.tell_what_waits(user, category);
        }
        if let Some(line) = &emptied.line {
            if let Some(guest) = self.guest_called(user) {
                guest.account.purse.settle(Currency::CREDITS, line);
            }
            self.tell_balance(user, Currency::CREDITS, coins);
        }
        self.hand_out_of_chest(user, emptied, now);
    }

    /// Tells somebody that there are coins from wired for them in the window for what they have earned.
    fn tell_what_waits(&self, user: i32, category: Category) {
        if let Some(&id) = self.connections.get(&user) {
            self.tell(id, news(category));
        }
    }

    /// A chest is gone, and whoever it belonged to has what was in it.
    pub(super) fn chest_released(&mut self, owner: i32, emptied: Emptied, now: Moment) {
        self.pay_out_of_chest(owner, emptied, 0, now);
    }

    /// Some of this may have been chests, and all of it is used up. What was in them goes back to whoever they belonged to.
    pub(super) fn release_used_up(&self, user: i32, items: &[Item]) {
        let chests = items.iter().filter(|item| item.chest.is_some());
        let chests: Vec<ItemId> = chests.map(|item| item.id).collect();
        if chests.is_empty() {
            return;
        }
        self.ask_then(
            MOVABLES,
            move |store| store.release_chests(user, &chests),
            |hotel, released, now| match released {
                Ok(released) => {
                    for (owner, emptied) in released {
                        hotel.chest_released(owner, emptied, now);
                    }
                }
                Err(error) => {
                    tracing::error!(%error, "what was in chests is only given back once the hotel opens again");
                }
            },
        );
    }

    fn hand_out_of_chest(&mut self, user: i32, emptied: Emptied, now: Moment) {
        let items = self.catalogue.items(emptied.items, now.seconds());
        let Some(&id) = self.connections.get(&user).filter(|_| !items.is_empty()) else {
            return;
        };
        self.studio.show(items.iter().map(|item| &item.definition));
        self.tell(id, items_are_new(items.iter().map(|item| item.id)));
        self.tell(id, out_of_date());
        if let Some(guest) = self.guest_mut(id) {
            for item in items {
                guest.furniture.add(item);
            }
        }
    }

    /// Something has gone into a chest or come out of it, which is written down, and which people are told of.
    pub(super) fn note_movement(&self, movement: Movement, now: Moment) {
        movement.note(now);
        let line = movement.line(now.seconds());
        self.desk
            .note(LOG, "what was done with a chest", move |store| {
                store.log_chests(&[line])
            });
        let (notices, owner) = (movement.notices(), movement.owner);
        self.show_chest_moved(movement.room, &movement.chest, movement.moved);
        keep_chest(&self.desk, &movement.chest);
        let when = movement.chest.inside().care.alerts.when;
        for notice in notices {
            self.tell_owner(owner, notice, when, now);
        }
    }

    pub(super) fn show_chest_moved(&self, room: i32, chest: &Chest, moved: Moved) {
        self.tell_room(room, Command::Chests(ChestCommand::Moved(chest.id, moved)));
    }

    /// Tells whoever a chest belongs to what has become of it. They are told once they are back if they are not in the hotel.
    fn tell_owner(&self, owner: i32, notice: Notice, when: Watch, now: Moment) {
        let Some(&id) = self.connections.get(&owner) else {
            let now = now.seconds();
            return self
                .desk
                .note(key(owner), "what becomes of a chest", move |store| {
                    store.leave_notice(owner, &notice, now)
                });
        };
        let is_here = self
            .whereabouts(id)
            .is_some_and(|(where_to, _)| where_to == notice.room);
        if !(is_here && when == Watch::FromAfar) {
            self.tell(id, packet::notice(&notice));
        }
    }

    /// Has it looked up what somebody who comes in is to be told of their chests.
    pub(super) fn find_notices(&self, id: ConnectionId, user: i32) {
        self.desk.ask(
            key(user),
            move |store| store.take_notices(user),
            move |notices| Message::Chest(Box::new(News::Notices(id, notices))),
        );
    }

    /// Somebody wants to know what was done with chests.
    pub(super) fn chests_asked(
        &self,
        room: i32,
        visit: VisitId,
        question: ChestQuestion,
        insight: ChestInsight,
        now: Moment,
    ) {
        let Some(id) = self.visits.get(&visit).map(|visit| visit.id) else {
            return;
        };
        match question {
            ChestQuestion::Page {
                size,
                number,
                about,
                chest,
            } => {
                let page = (size, number, about);
                if !insight.is_whole && !insight.theirs.contains(&chest) {
                    return;
                }
                let query = Query::of(room, page, chest, now.seconds());
                self.desk.ask(
                    LOG,
                    move |store| store.chest_log(&query),
                    move |page| Message::Chest(Box::new(News::Page(id, query, page))),
                );
            }
            ChestQuestion::Details(deed) => {
                if deed <= 0 || (!insight.is_whole && insight.theirs.is_empty()) {
                    return;
                }
                self.desk.ask(
                    LOG,
                    move |store| store.chest_details(room, deed),
                    move |details| Message::Chest(Box::new(News::Details(id, insight, details))),
                );
            }
        }
    }

    /// Somebody makes a chest of theirs larger.
    fn enlarge_chest(&self, id: ConnectionId, room: i32, chest: &Arc<Chest>, levels: i32) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        if guest.account.is_safety_locked {
            self.tell(id, alert(&self.lock_text()));
            return self.tell(id, chest::upgraded(chest.id, LOCKED_ACCOUNT));
        }
        let user = guest.account.id;
        let before = chest.inside().level;
        let level = before.saturating_add(levels);
        if levels <= 0 || level > chest.size.most_levels() {
            return self.tell(id, chest::upgraded(chest.id, AS_LARGE_AS_IT_GETS));
        }
        let (credits, diamonds) = self.house.chests.price;
        let mut paid = Vec::new();
        for (currency, price, refusal) in [
            (Currency::CREDITS, credits, TOO_FEW_CREDITS),
            (self.house.money.diamonds, diamonds, TOO_FEW_DIAMONDS),
        ] {
            let price = price.saturating_mul(levels);
            if guest.account.purse.amount(currency) < price {
                return self.tell(id, chest::upgraded(chest.id, refusal));
            }
            if price > 0 {
                paid.push((currency, price.saturating_neg()));
            }
        }
        let bookings = paid.iter().map(|&(currency, amount)| {
            let reason = if currency == Currency::CREDITS {
                "economy.api.credits"
            } else {
                "economy.api.currency"
            };
            Booking::grant(user, currency, amount, reason)
        });
        let mut page = page(chest);
        page.level = level;
        let enlarging = Enlarging {
            page,
            before,
            bookings: bookings.collect(),
        };
        let chest = Arc::clone(chest);
        self.desk.ask(
            MOVABLES,
            move |store| store.enlarge_chest(&enlarging),
            move |verdict| {
                Message::Chest(Box::new(News::Enlarged {
                    user,
                    room,
                    chest,
                    level,
                    paid,
                    verdict,
                }))
            },
        );
    }

    fn chest_enlarged(
        &mut self,
        user: i32,
        room: i32,
        chest: &Arc<Chest>,
        level: i32,
        paid: &[(Currency, i32)],
        verdict: Result<Verdict, StoreError>,
    ) {
        let outcome = match verdict {
            Ok(Verdict::Done(lines)) => {
                chest.inside_mut().level = level;
                for (&(currency, amount), line) in paid.iter().zip(&lines) {
                    if let Some(guest) = self.guest_called(user) {
                        guest.account.purse.settle(currency, line);
                    }
                    self.tell_balance(user, currency, amount);
                }
                keep_chest(&self.desk, chest);
                self.tell_room(room, Command::Chests(ChestCommand::Show(chest.id)));
                ENLARGED
            }
            Ok(Verdict::Refused(which)) => match paid.get(which) {
                Some((Currency::CREDITS, _)) => TOO_FEW_CREDITS,
                Some(_) => TOO_FEW_DIAMONDS,
                None => GONE,
            },
            Err(error) => {
                tracing::error!(user, chest = %chest.id, %error, "a chest does not become larger");
                GONE
            }
        };
        if let Some(&id) = self.connections.get(&user) {
            self.tell(id, chest::upgraded(chest.id, outcome));
        }
    }
}

/// Putting something in.
impl Hotel {
    pub(super) fn counter_of(&mut self, id: ConnectionId) -> Option<&mut Counter> {
        let user = self.guest(id)?.account.id;
        self.counters
            .iter_mut()
            .find(|counter| counter.user == user)
    }

    /// Whether somebody deals by a contract.
    fn is_dealing(&self, user: i32) -> bool {
        let mut counters = self.counters.iter();
        counters.any(|counter| counter.user == user && counter.deal().is_some())
    }

    pub(super) fn open_counter(&mut self, id: ConnectionId, mut counter: Counter, now: Moment) {
        let is_waiting = self.is_waiting_for_a_deal(counter.user);
        let replaces_another = self.clear_counter(id).is_some() || is_waiting;
        counter.since = now.seconds();
        let told = packet::opened(&counter, replaces_another);
        self.counters.push(counter);
        self.tell(id, told);
        self.show_counter(id);
    }

    fn show_counter(&mut self, id: ConnectionId) {
        self.look_over_deal(id);
        let catalogue = Arc::clone(&self.catalogue);
        if let Some(counter) = self.counter_of(id) {
            let told = packet::counter(counter, &catalogue);
            let ongoing = counter.ongoing();
            self.tell(id, told);
            self.note_ongoing(id, Some(ongoing));
        }
    }

    /// The rooms can say what somebody deals by, or puts into a chest.
    fn note_ongoing(&mut self, id: ConnectionId, ongoing: Option<Ongoing>) {
        let guest = self.guest_mut(id);
        if let Some(pocket) = guest.and_then(|guest| guest.account.purse.shown_in()) {
            pocket.deal_by(ongoing);
        }
    }

    fn put_on_counter(&mut self, id: ConnectionId, items: &[ItemId]) {
        if items.is_empty() {
            return;
        }
        let (catalogue, money) = (Arc::clone(&self.catalogue), &self.house.money);
        let Some(guest) = self
            .sessions
            .get_mut(&id)
            .and_then(|session| session.guest())
        else {
            return;
        };
        let user = guest.account.id;
        let Some(counter) = self
            .counters
            .iter_mut()
            .find(|counter| counter.user == user)
        else {
            return;
        };
        let asked = counter.asked();
        let mut tally = asked.as_ref().map(|asked| counter.tally(asked));
        let (mut mistake, mut has_changed) = (None, false);
        for &item in items {
            let offer = guest.furniture.find(item).and_then(|item| {
                let article = catalogue.article(item.definition.id)?;
                let coins = coins_in(item, money);
                is_kept(item, article).then(|| Offer::new(item.clone(), article, coins))
            });
            let taken = offer
                .ok_or(crate::chest::counter::Mistake::Unfit)
                .and_then(|offer| counter.takes(&offer, tally.as_ref()).map(|()| offer));
            match taken {
                Ok(offer) => {
                    if counter.is_open() && guest.furniture.discard(item).is_some() {
                        if let Some(tally) = &mut tally {
                            tally.add(&offer.offered());
                        }
                        counter.put(offer);
                        has_changed = true;
                    }
                }
                Err(what) => {
                    mistake = Some(what);
                    if what.is_final() {
                        break;
                    }
                }
            }
        }
        if let Some(what) = mistake {
            self.tell(id, packet::mistake(what));
        }
        if has_changed {
            self.tell(id, out_of_date());
        }
        self.show_counter(id);
    }

    fn take_off_counter(&mut self, id: ConnectionId, items: &[ItemId]) {
        let Some(counter) = self.counter_of(id).filter(|_| !items.is_empty()) else {
            return;
        };
        let back = counter.take_back(items);
        self.hand_back_offers(id, back);
        self.show_counter(id);
    }

    /// Somebody has again what they had put on a counter.
    pub(super) fn hand_back_offers(&mut self, id: ConnectionId, offers: Vec<Offer>) {
        if offers.is_empty() {
            return;
        }
        if let Some(guest) = self.guest_mut(id) {
            for offer in offers {
                guest.furniture.add(offer.item);
            }
            self.tell(id, out_of_date());
        }
    }

    /// Whoever is on a connection stands at no counter any more, and has what was on it.
    pub(super) fn clear_counter(&mut self, id: ConnectionId) -> Option<Counter> {
        let user = self.guest(id)?.account.id;
        let place = self
            .counters
            .iter()
            .position(|counter| counter.user == user)?;
        let mut counter = self.counters.swap_remove(place);
        self.hand_back_offers(id, std::mem::take(&mut counter.offers));
        self.note_ongoing(id, None);
        Some(counter)
    }

    /// Nothing goes into a chest after all, and nothing comes of a deal.
    pub(super) fn close_counter(&mut self, id: ConnectionId, why: Refusal) {
        self.close_counter_for(id, why, false);
    }

    /// The same, and whether triggers do not hear of it.
    pub(super) fn close_counter_for(&mut self, id: ConnectionId, why: Refusal, is_quiet: bool) {
        let Some(counter) = self.clear_counter(id) else {
            return;
        };
        self.tell(id, packet::closed(why));
        let Some((visit, proposal)) = counter.deal() else {
            return;
        };
        self.note_no_deal(counter.room, why, proposal.contract);
        if !is_quiet {
            let outcome = Outcome::Failed(why);
            let who = Some(Who::Visitor(visit));
            self.conclude(counter.room, who, proposal.contract, outcome);
        }
    }

    /// Whoever has taken too long is told so.
    pub(super) fn close_counters(&mut self, now: Moment) {
        let is_late = |counter: &Counter| {
            let lapses_at = counter.lapses_at;
            lapses_at.is_some_and(|lapses_at| lapses_at <= now.instant)
        };
        let late = self.counters.iter().filter(|counter| is_late(counter));
        let late: Vec<ConnectionId> = late
            .filter_map(|counter| self.connections.get(&counter.user).copied())
            .collect();
        for id in late {
            self.close_counter(id, Refusal::TooLate);
        }
        // Nobody is left to be told.
        self.counters.retain(|counter| !is_late(counter));
    }

    /// Somebody means it. What is on the counter goes into the chest, as far as there is room, or changes hands.
    fn fill_chest(&mut self, id: ConnectionId, now: Moment) {
        let may = self
            .guest(id)
            .is_some_and(|guest| may_trade(&guest.account, &self.house));
        let Some(counter) = self.counter_of(id) else {
            return;
        };
        let verdict = if may {
            counter.confirm(now.instant)
        } else {
            Err(Refusal::MayNotTrade)
        };
        if let Err(why) = verdict {
            return self.close_counter(id, why);
        }
        let Aim::Fill(chest, owner) = &counter.aim else {
            return self.settle_deal(id, now);
        };
        // It may have been moved, and be somebody else's by now.
        let owner = chest.stands().map_or(*owner, |spot| spot.owner);
        let into = (Arc::clone(chest), owner);
        let (offers, left) = counter.split(&into.0);
        // Those stay on the counter that go in, for now it is nobody's.
        counter.offers = left;
        let Some(mut counter) = self.leave_counter(id) else {
            return;
        };
        let left = std::mem::take(&mut counter.offers);
        self.hand_back_offers(id, left);

        let is_for_coins = counter.is_for_coins();
        let coins = offers.iter().map(|offer| offer.coins);
        let coins = coins.fold(0, i32::saturating_add);
        let amount = if is_for_coins {
            coins
        } else {
            i32::try_from(offers.len()).unwrap_or(i32::MAX)
        };
        into.0.expect(amount);
        self.settling.push(Settling::of(counter.user));
        let batch = self.next_batch(now);
        let filling = Filling {
            page: page(&into.0),
            user: counter.user,
            items: offers.iter().map(|offer| offer.item.id.get()).collect(),
            coins: if is_for_coins { coins } else { 0 },
            batch,
        };
        self.desk.ask(
            MOVABLES,
            move |store| store.fill_chest(&filling),
            move |filled| {
                Message::Chest(Box::new(News::Filled {
                    counter: Box::new(counter),
                    into,
                    offers,
                    amount,
                    batch,
                    filled,
                }))
            },
        );
    }

    /// Takes away the counter of whoever is on a connection, with what is on it.
    pub(super) fn leave_counter(&mut self, id: ConnectionId) -> Option<Counter> {
        let user = self.guest(id)?.account.id;
        let place = self
            .counters
            .iter()
            .position(|counter| counter.user == user)?;
        self.note_ongoing(id, None);
        Some(self.counters.swap_remove(place))
    }

    /// Something is in a chest, by these numbers, or is with whom it was before.
    fn chest_filled(
        &mut self,
        counter: &Counter,
        (chest, owner): (Arc<Chest>, i32),
        (offers, batch): (Vec<Offer>, i64),
        ids: &[i32],
        now: Moment,
    ) {
        let (gone, back): (Vec<Offer>, Vec<Offer>) = offers
            .into_iter()
            .partition(|offer| ids.contains(&offer.item.id.get()));
        let id = self.connections.get(&counter.user).copied();
        if gone.is_empty() {
            if let Some(id) = id {
                self.hand_back_offers(id, back);
                self.tell(id, packet::closed(Refusal::Full));
            }
            return;
        }
        let mut into = Vec::new();
        let amount = if counter.is_for_coins() {
            let coins = gone.iter().map(|offer| offer.coins);
            let coins = coins.fold(0, i32::saturating_add);
            chest.put_coins(coins);
            coins
        } else {
            let stowed = gone
                .iter()
                .map(|offer| self.catalogue.stow_item(&offer.item, batch));
            into = stowed.collect();
            chest.put(into.iter().cloned());
            i32::try_from(into.len()).unwrap_or(i32::MAX)
        };
        if let Some(id) = id {
            if !counter.is_for_coins() {
                for offer in &gone {
                    self.tell(id, item_removed(offer.item.shown_id()));
                }
            }
            self.tell(id, out_of_date());
        }
        let movement = Movement {
            room: counter.room,
            owner,
            user: counter.user,
            name: counter.name.clone(),
            amount,
            after: chest.amount(),
            chest,
            goods: write_goods(&into),
            part_of: None,
            by: Hand::Theirs,
            moved: Moved {
                out: Vec::new(),
                into,
            },
        };
        self.note_movement(movement, now);
        if let Some(id) = id {
            self.hand_back_offers(id, back);
            self.tell(id, packet::done());
            self.tell(id, chest::settled(Settled::PutIn));
        }
    }

    /// A number for what goes into a chest together, or comes out of several. Whatever does later has a larger one, also
    /// after the hotel was closed.
    pub(super) fn next_batch(&mut self, now: Moment) -> i64 {
        let next = self.last_batch.saturating_add(1);
        self.last_batch = next.max(now.millis.saturating_mul(1_000));
        self.last_batch
    }
}

/// How many coins something is worth to a chest for them.
fn coins_in(item: &Item, money: &crate::purse::MoneyCare) -> i32 {
    let name = &item.definition.name;
    let is_money = name.starts_with("CF_") || name.starts_with("CFC_");
    let worth = is_money.then(|| Worth::of(name, money)).flatten();
    let worth = worth.filter(|worth| worth.currency == Currency::CREDITS);
    worth.map_or(0, |worth| worth.amount)
}
