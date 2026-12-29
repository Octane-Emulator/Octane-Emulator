//! Chests that stand in the room.
//!
//! The room knows who may do what with a chest, who is looking into it, and whether anything about it is to be seen by
//! others. Whatever goes in or comes out is for the hotel to see to, as it is somebody's before or afterwards: the room
//! [hands on](ChestCall) what people want, and hears of it once something has [moved](Moved).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::Room;
use super::ledger::Entry;
use super::pocket::Coming;
use super::rights::Rights;
use super::visitor::{Client, VisitId};
use super::wired::{Sway, Who, WiredPass};
use crate::furniture::ItemId;
use crate::furniture::chest::{
    self, Alerts, Chest, Keeps, Lid, Lock, Plan, Refusal, Sort, Spot, Stowed, Term, appearance,
};
use crate::furniture::wired::Earnings;
use crate::furniture::wired::contract::Proposal;

/// What somebody is told who may not look into a chest.
const SHUT: &str = "wiredfurni.error.can_not_open_chest";

/// What comes of wanting to make something larger that is no chest, not theirs, or as large as it gets.
const NO_CHEST: i32 = 4;
const NOT_THEIRS: i32 = 7;
const STARTER: i32 = 10;

/// Something about the chests of a room.
#[derive(Debug, Clone, PartialEq)]
pub enum ChestCommand {
    /// Somebody wants something with a chest.
    Wish(VisitId, ItemId, ChestWish),
    /// Somebody locks chests of theirs, or everybody's if this is so.
    LockAll(VisitId, bool),
    /// Somebody opens the locks of their chests. If this is so, only whoever has the room can.
    UnlockAll(VisitId, bool),
    /// Somebody wants to read what has become of chests. The room answers with [`Entry::ChestsAsked`].
    Ask(VisitId, ChestQuestion),
    /// Something has gone in or come out.
    Moved(ItemId, Moved),
    /// Everybody is to see a chest as it is now.
    Show(ItemId),
}

/// What somebody wants with a chest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChestWish {
    /// To look into it.
    Look,
    /// To look into it no longer.
    Leave,
    /// To put something in.
    Fill,
    /// To take something out.
    Take(Wanted),
    /// To have it set like this. If there is anything wrong with what it is to be called, this is the name of the text that
    /// says so.
    Arrange(Box<Plan>, Option<&'static str>),
    /// To be told of this.
    Alert(Alerts),
    /// To have it locked, or not, and to have it keep so much.
    Lock(Lock, i32),
    /// To have it made larger, so many times.
    Enlarge(i32),
    /// To read what was put in and taken out of late.
    Read,
}

/// What somebody wants out of a chest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wanted {
    /// So many coins.
    Coins(i32),
    /// So many pieces of furniture with this picture.
    Furniture {
        /// Whether they hang on walls.
        is_wall: bool,
        /// The number of the picture.
        sprite: i32,
        /// Which poster, if it is one.
        poster: String,
        /// How many.
        count: i32,
    },
    /// Everything.
    Everything,
}

/// What somebody wants with a chest that the hotel has to see to.
#[derive(Debug, Clone, PartialEq)]
pub struct ChestCall {
    /// The chest.
    pub chest: Arc<Chest>,
    /// Whose it is.
    pub owner: i32,
    /// What they want.
    pub deed: ChestDeed,
    /// Whether they may, as far as the room can say.
    pub is_allowed: bool,
}

/// What it is that they want.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChestDeed {
    /// To put something in.
    Fill,
    /// To take something out.
    Take(Wanted),
    /// To have it made larger, so many times.
    Enlarge(i32),
}

/// What wired gives somebody out of chests. It is not in there any more, and goes back if they do not get it.
#[derive(Debug, Clone, PartialEq)]
pub struct ChestGift {
    /// What whoever gets it is called.
    pub name: String,
    /// What, and out of which chest.
    pub parts: Vec<ChestShare>,
    /// What they are told with it.
    pub text: String,
    /// Whether their client shows it at once.
    pub is_shown: bool,
    /// What gives it, and how much of it, for whoever reads what was done.
    pub about: String,
    /// Why they get it.
    pub why: Reason,
    /// What the coins among it are earned by.
    pub earned_by: Earnings,
    /// How many times they get what they would get once.
    pub times: i32,
    /// Whom triggers hear of it about, if anybody.
    pub by: Option<Who>,
    /// Whether triggers do not hear of it. If a contract says so, that is only so if nothing comes of it.
    pub is_quiet: bool,
    /// The owners of all chests it could have come out of, if a contract says so.
    pub owners: Vec<i32>,
    /// It is on its way until this is gone.
    pub coming: Coming,
}

/// Somebody is to deal by a contract.
#[derive(Debug, Clone, PartialEq)]
pub struct Invitation {
    /// By what.
    pub proposal: Proposal,
    /// Who has set it off, if anybody. Triggers hear of it about them if it does not come to dealing.
    pub by: Option<Who>,
    /// Whether they do not hear of it then.
    pub is_quiet: bool,
    /// The effect that has them deal.
    pub dealer: ItemId,
}

/// Why wired gives somebody something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// An effect does so by itself.
    Box(ItemId),
    /// A contract says so, and asks for nothing. The second is the effect that goes by it.
    Contract(ItemId, ItemId),
}

impl Reason {
    /// The effect or the contract.
    #[must_use]
    pub const fn item(self) -> ItemId {
        match self {
            Self::Box(id) | Self::Contract(id, _) => id,
        }
    }
}

/// How much of what is to come out of chests.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Due {
    coins: i32,
    furniture: Vec<(Sort, i32)>,
}

/// How many pieces that somebody would get are shown at most.
const MOST_SHOWN: usize = 1_000;

/// What of it has not been found yet.
struct Missing {
    coins: i32,
    furniture: Vec<(Sort, i32)>,
}

impl Missing {
    /// The place of what a piece would do for, among what is missing. If it is a poster, that one comes before any poster.
    fn place(&self, stowed: &Stowed) -> Option<usize> {
        let would_do =
            |&(_, (sort, amount)): &(usize, &(Sort, i32))| *amount > 0 && stowed.is_of(sort);
        let places = || self.furniture.iter().enumerate().filter(would_do);
        let named = places().find(|(_, (sort, _))| !sort.poster.is_empty());
        named.or_else(|| places().next()).map(|(place, _)| place)
    }

    /// Finds a piece, and says for what it would do.
    fn find(&mut self, stowed: &Stowed) -> Option<usize> {
        let place = self.place(stowed)?;
        let (_, amount) = self.furniture.get_mut(place)?;
        *amount = amount.saturating_sub(1);
        Some(place)
    }

    fn is_all_there(&self) -> bool {
        self.coins <= 0 && self.is_furniture_there()
    }

    fn is_furniture_there(&self) -> bool {
        self.furniture.iter().all(|(_, amount)| *amount <= 0)
    }
}

impl Due {
    /// All of this together.
    #[must_use]
    pub fn of(terms: &[Term]) -> Self {
        let mut due = Self::default();
        for term in terms {
            match term {
                Term::Coins(amount) => due.coins = due.coins.saturating_add(*amount),
                Term::Furniture(sort, amount) => {
                    let mut known = due.furniture.iter_mut();
                    match known.find(|(known, _)| known == sort) {
                        Some((_, known)) => *known = known.saturating_add(*amount),
                        None => due.furniture.push((sort.clone(), *amount)),
                    }
                }
            }
        }
        due
    }

    /// All of it.
    #[must_use]
    pub fn terms(&self) -> Vec<Term> {
        let coins = (self.coins > 0).then_some(Term::Coins(self.coins));
        let furniture = self.furniture.iter();
        let furniture = furniture.map(|(sort, amount)| Term::Furniture(sort.clone(), *amount));
        coins.into_iter().chain(furniture).collect()
    }

    /// Whether there is nothing to come out.
    #[must_use]
    pub fn is_nothing(&self) -> bool {
        self.missing().is_all_there()
    }

    /// How many coins.
    #[must_use]
    pub const fn coins(&self) -> i32 {
        self.coins
    }

    fn missing(&self) -> Missing {
        Missing {
            coins: self.coins,
            furniture: self.furniture.clone(),
        }
    }

    /// Whether all of it is in some chests. By the time it is to come out it may not be any more.
    #[must_use]
    pub fn is_in<'a>(&self, chests: impl IntoIterator<Item = &'a Arc<Chest>>) -> bool {
        let mut missing = self.missing();
        for chest in chests {
            let inside = chest.inside();
            match chest.size.keeps {
                Keeps::Coins => missing.coins = missing.coins.saturating_sub(inside.coins),
                Keeps::Furniture => {
                    for stowed in &inside.furniture {
                        if missing.is_furniture_there() {
                            break;
                        }
                        missing.find(stowed);
                    }
                }
            }
        }
        missing.is_all_there()
    }

    /// The furniture that would come out of chests, in the order in which it is said what does, and only the first of it if there
    /// is very much.
    #[must_use]
    pub fn preview<'a>(&self, chests: impl IntoIterator<Item = &'a Arc<Chest>>) -> Vec<Stowed> {
        let mut missing = self.missing();
        let mut shown = Vec::new();
        for chest in chests {
            for stowed in &chest.inside().furniture {
                if missing.is_furniture_there() || shown.len() >= MOST_SHOWN {
                    break;
                }
                if let Some(place) = missing.find(stowed) {
                    shown.push((place, stowed.clone()));
                }
            }
        }
        shown.sort_by_key(|(place, _)| *place);
        shown.into_iter().map(|(_, stowed)| stowed).collect()
    }

    /// Takes all of it out of chests, one after the other, beginning with what has been in each for longest. These are whose each
    /// is. `None` if there is not enough, and then all of it stays in there.
    #[must_use]
    pub fn take_from(&self, chests: &[(Arc<Chest>, i32)]) -> Option<Vec<ChestShare>> {
        // Others would find the chests empty while it is taken out in vain.
        if !self.is_in(chests.iter().map(|(chest, _)| chest)) {
            return None;
        }
        let mut missing = self.missing();
        let mut shares = Vec::new();
        for (chest, owner) in chests {
            let (coins, furniture) = match chest.size.keeps {
                Keeps::Coins => (chest.take_coins(missing.coins), Vec::new()),
                Keeps::Furniture if missing.is_furniture_there() => continue,
                Keeps::Furniture => {
                    let is_wanted = |stowed: &Stowed| missing.find(stowed).is_some();
                    (0, chest.take(usize::MAX, is_wanted))
                }
            };
            missing.coins = missing.coins.saturating_sub(coins);
            if coins > 0 || !furniture.is_empty() {
                shares.push(ChestShare {
                    chest: Arc::clone(chest),
                    owner: *owner,
                    coins,
                    furniture,
                    left: chest.amount(),
                });
            }
        }
        if missing.is_all_there() {
            return Some(shares);
        }
        // Somebody has been faster.
        for share in shares {
            share.put_back();
        }
        None
    }
}

impl ChestShare {
    /// Puts it into the chest again.
    pub fn put_back(&self) {
        self.chest.put_coins(self.coins);
        self.chest.put(self.furniture.iter().cloned());
    }
}

/// What comes out of one chest.
#[derive(Debug, Clone, PartialEq)]
pub struct ChestShare {
    /// The chest.
    pub chest: Arc<Chest>,
    /// Whose it is.
    pub owner: i32,
    /// The coins.
    pub coins: i32,
    /// The furniture.
    pub furniture: Vec<Stowed>,
    /// How much was left in it.
    pub left: i32,
}

/// What somebody wants to know of what has become of chests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChestQuestion {
    /// A page of all there was in the room.
    Page {
        /// How many things there are on it.
        size: i32,
        /// Which page.
        number: i32,
        /// What it is about: 1 for coins, 2 for furniture, and anything else for both.
        about: i32,
        /// The chest it is about, or zero for all of them.
        chest: ItemId,
    },
    /// Everything about one thing.
    Details(i32),
}

/// What somebody may know of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChestInsight {
    /// Whether they may know everything.
    pub is_whole: bool,
    /// The chests in the room that are theirs.
    pub theirs: Vec<ItemId>,
}

/// What has gone into a chest, or come out of it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Moved {
    /// The furniture that came out, by the numbers it had in there.
    pub out: Vec<i32>,
    /// The furniture that went in.
    pub into: Vec<Stowed>,
}

/// Who looks into which chests, and what everybody has seen of them last.
#[derive(Debug, Default)]
pub(super) struct Chests {
    lookers: BTreeMap<ItemId, BTreeSet<VisitId>>,
    seen: BTreeMap<ItemId, String>,
}

/// How somebody stands to a chest.
#[derive(Debug, Clone, Copy)]
struct Standing {
    /// Whether it is theirs.
    is_theirs: bool,
    /// What they may do with the boxes in the room.
    wired: WiredPass,
    /// Whether they own the room.
    is_host: bool,
}

impl Standing {
    fn may_set(self) -> bool {
        self.wired.may_set != Sway::Nothing
    }

    /// Whether they may do something with it that the lock keeps others from.
    fn may_handle(self, chest: &Chest) -> bool {
        self.is_theirs || (self.may_set() && !chest.is_locked())
    }

    fn may_look(self, chest: &Chest) -> bool {
        let everybody = chest.inside().care.access.everybody_looks;
        everybody || self.is_theirs || self.wired.may_look
    }

    fn may_fill(self, chest: &Chest) -> bool {
        let everybody = chest.inside().care.access.everybody_gives;
        everybody || self.may_handle(chest)
    }

    fn may_take(self, chest: &Chest) -> bool {
        let is_for_others = chest.answers_wired() || !chest.is_for_its_owner;
        self.is_theirs || (self.may_handle(chest) && is_for_others)
    }
}

impl<C: Client> Room<C> {
    /// Sees to something about chests.
    pub(super) fn see_to_chests(&mut self, command: ChestCommand) {
        match command {
            ChestCommand::Wish(visit, id, wish) => self.wish_for_chest(visit, id, wish),
            ChestCommand::LockAll(visit, of_everybody) => self.lock_chests(visit, of_everybody),
            ChestCommand::UnlockAll(visit, of_everybody) => self.unlock_chests(visit, of_everybody),
            ChestCommand::Ask(visit, question) => self.ask_of_chests(visit, question),
            ChestCommand::Moved(id, moved) => self.chest_moved(id, &moved),
            ChestCommand::Show(id) => self.show_chest(id),
        }
    }

    pub(super) fn chest(&self, id: ItemId) -> Option<&Arc<Chest>> {
        self.ground.arrangement.floor_item(id)?.item.chest.as_ref()
    }

    /// The chests in the room, and whose they are.
    fn chests_here(&self) -> impl Iterator<Item = (&Arc<Chest>, i32)> {
        let floor = self.ground.arrangement.floor_items();
        floor.filter_map(|floor| Some((floor.item.chest.as_ref()?, floor.item.owner.id)))
    }

    fn standing_to(&self, visit: VisitId, owner: i32) -> Option<Standing> {
        let visitor = self.visitor(visit)?;
        Some(Standing {
            is_theirs: visitor.profile.id == owner,
            wired: visitor.wired,
            is_host: visitor.rights == Rights::Owner,
        })
    }

    /// Somebody clicks a chest.
    pub(super) fn touch_chest(&self, visit: VisitId, id: ItemId) {
        let Some((chest, owner)) = self.chests_here().find(|(chest, _)| chest.id == id) else {
            return;
        };
        let standing = self.standing_to(visit, owner);
        self.tell_one(
            visit,
            if standing.is_some_and(|standing| standing.may_look(chest)) {
                chest::opened(id)
            } else {
                chest::objection(SHUT)
            },
        );
    }

    fn wish_for_chest(&mut self, visit: VisitId, id: ItemId, wish: ChestWish) {
        let found = self.chests_here().find(|(chest, _)| chest.id == id);
        let found = found.map(|(chest, owner)| (Arc::clone(chest), owner));
        let Some((chest, owner)) = found else {
            return match wish {
                ChestWish::Fill | ChestWish::Take(_) => {
                    self.tell_one(visit, chest::refused(Refusal::NoChest));
                }
                ChestWish::Enlarge(_) => self.tell_one(visit, chest::upgraded(id, NO_CHEST)),
                _ => {}
            };
        };
        let Some(standing) = self.standing_to(visit, owner) else {
            return;
        };
        let call = |deed, is_allowed| {
            let call = ChestCall {
                chest: Arc::clone(&chest),
                owner,
                deed,
                is_allowed,
            };
            self.ledger.enter(Entry::Chest(visit, Box::new(call)));
        };
        match wish {
            ChestWish::Look => self.look_into(visit, &chest, standing),
            ChestWish::Leave => self.look_away(visit, id),
            ChestWish::Fill => call(ChestDeed::Fill, standing.may_fill(&chest)),
            ChestWish::Take(what) => call(ChestDeed::Take(what), standing.may_take(&chest)),
            ChestWish::Enlarge(_) if !standing.is_theirs => {
                self.tell_one(visit, chest::upgraded(id, NOT_THEIRS));
            }
            ChestWish::Enlarge(_) if chest.size.is_starter => {
                self.tell_one(visit, chest::upgraded(id, STARTER));
            }
            ChestWish::Enlarge(levels) => call(ChestDeed::Enlarge(levels), true),
            ChestWish::Read if standing.is_theirs || standing.wired.may_look => {
                self.tell_one(visit, chest::history(&chest));
            }
            ChestWish::Arrange(plan, fault) if standing.is_theirs => {
                self.arrange_chest(visit, &chest, *plan, fault);
            }
            ChestWish::Alert(alerts) if standing.is_theirs => {
                chest.inside_mut().care.alerts = alerts;
                self.chest_set(&chest);
                self.tell_one(visit, chest::arranged(id, true));
            }
            ChestWish::Lock(lock, keeps) => self.lock_chest(&chest, standing, lock, keeps),
            ChestWish::Read | ChestWish::Arrange(..) | ChestWish::Alert(_) => {}
        }
    }

    fn look_into(&mut self, visit: VisitId, chest: &Chest, standing: Standing) {
        if !standing.may_look(chest) {
            return self.tell_one(visit, chest::objection(SHUT));
        }
        self.chests
            .lookers
            .entry(chest.id)
            .or_default()
            .insert(visit);
        chest.inside_mut().is_looked_into = true;
        self.show_if_changed(chest.id);
        if let Some(packets) = self.sound(chest::contents(chest)) {
            for packet in packets {
                self.tell_one(visit, Ok(packet));
            }
        }
    }

    /// Somebody does not look into a chest any longer.
    fn look_away(&mut self, visit: VisitId, id: ItemId) {
        let Some(lookers) = self.chests.lookers.get_mut(&id) else {
            return;
        };
        lookers.remove(&visit);
        if lookers.is_empty() {
            self.chests.lookers.remove(&id);
            if let Some(chest) = self.chest(id) {
                chest.inside_mut().is_looked_into = false;
            }
            self.show_if_changed(id);
        }
    }

    fn arrange_chest(
        &mut self,
        visit: VisitId,
        chest: &Arc<Chest>,
        plan: Plan,
        fault: Option<&'static str>,
    ) {
        let answers_wired = chest.answers_wired();
        let is_wrong = (answers_wired && !plan.answers_wired)
            || (!answers_wired && plan.answers_wired && chest.size.is_starter);
        let Some(lid) = Lid::of(plan.lid).filter(|_| !is_wrong) else {
            return;
        };
        if let Some(fault) = fault {
            return self.tell_one(visit, chest::objection(fault));
        }
        {
            let care = &mut chest.inside_mut().care;
            (care.name, care.description) = (plan.name, plan.description);
            (care.access, care.lid) = (plan.access, lid);
            if chest.size.keeps == Keeps::Furniture {
                care.preview = plan.preview;
            }
            // It is locked first of all once wired may do something with it.
            care.lock.is_locked |= plan.answers_wired && !answers_wired;
            care.answers_wired = plan.answers_wired;
        }
        self.chest_set(chest);
        self.tell_one(visit, chest::arranged(chest.id, false));
    }

    fn lock_chest(&mut self, chest: &Arc<Chest>, standing: Standing, lock: Lock, keeps: i32) {
        if standing.is_theirs {
            let room = chest.room();
            if !(0..=room).contains(&keeps) {
                return;
            }
            let care = &mut chest.inside_mut().care;
            care.lock = lock;
            care.keeps_at_most = (keeps < room).then_some(keeps);
        } else {
            let may = standing.is_host || (chest.answers_wired() && standing.may_set());
            if !may || !lock.is_locked || !chest.lock() {
                return;
            }
        }
        self.chest_set(chest);
    }

    fn lock_chests(&mut self, visit: VisitId, of_everybody: bool) {
        let all: Vec<(Arc<Chest>, i32)> = self
            .chests_here()
            .map(|(chest, owner)| (Arc::clone(chest), owner))
            .collect();
        for (chest, owner) in all {
            let may = self.standing_to(visit, owner).is_some_and(|standing| {
                if of_everybody {
                    standing.is_host
                } else {
                    standing.may_set() && standing.is_theirs
                }
            });
            if may && chest.lock() {
                self.chest_set(&chest);
            }
        }
    }

    fn unlock_chests(&mut self, visit: VisitId, of_everybody: bool) {
        let theirs: Vec<Arc<Chest>> = self
            .chests_here()
            .filter(|&(_, owner)| {
                self.standing_to(visit, owner).is_some_and(|standing| {
                    let may = if of_everybody {
                        standing.is_host
                    } else {
                        standing.may_set()
                    };
                    may && standing.is_theirs
                })
            })
            .map(|(chest, _)| Arc::clone(chest))
            .collect();
        for chest in theirs {
            let was_locked = std::mem::replace(&mut chest.inside_mut().care.lock.is_locked, false);
            if was_locked {
                self.chest_set(&chest);
            }
        }
    }

    fn ask_of_chests(&self, visit: VisitId, question: ChestQuestion) {
        let Some(visitor) = self.visitor(visit) else {
            return;
        };
        let theirs = self
            .chests_here()
            .filter(|&(_, owner)| owner == visitor.profile.id)
            .map(|(chest, _)| chest.id);
        let insight = ChestInsight {
            is_whole: visitor.wired.may_look,
            theirs: theirs.collect(),
        };
        self.ledger
            .enter(Entry::ChestsAsked(visit, question, insight));
    }

    /// A chest is set in another way: that is written down, and everybody sees it.
    pub(super) fn chest_set(&mut self, chest: &Arc<Chest>) {
        self.ledger.enter(Entry::ChestSet(Arc::clone(chest)));
        self.show_chest(chest.id);
    }

    fn chest_moved(&mut self, id: ItemId, moved: &Moved) {
        let Some(chest) = self.chest(id).map(Arc::clone) else {
            return;
        };
        if let Some(lookers) = self.chests.lookers.get(&id) {
            let packet = match chest.size.keeps {
                Keeps::Coins => chest::coins(&chest, true),
                Keeps::Furniture => chest::moved(id, &moved.out, &moved.into),
            };
            if let Some(packet) = self.sound(packet) {
                for &looker in lookers {
                    self.tell_one(looker, Ok(packet.clone()));
                }
            }
        }
        self.show_if_changed(id);
    }

    /// Shows everybody a chest, if there is anything new to be seen.
    fn show_if_changed(&mut self, id: ItemId) {
        let Some(now) = self.chest_seen(id) else {
            return;
        };
        if self.chests.seen.get(&id) != Some(&now) {
            self.show_chest(id);
        }
    }

    fn show_chest(&mut self, id: ItemId) {
        if self.chest(id).is_some() {
            self.chest_shown(id);
            self.show_anew(id);
        }
    }

    /// Everybody sees a chest as it is now, or is about to.
    pub(super) fn chest_shown(&mut self, id: ItemId) {
        if let Some(now) = self.chest_seen(id) {
            self.chests.seen.insert(id, now);
        }
    }

    fn chest_seen(&self, id: ItemId) -> Option<String> {
        let item = &self.ground.arrangement.floor_item(id)?.item;
        Some(appearance(item.chest.as_ref()?, &item.state))
    }

    /// A chest has been put down. One that wired may do something with is locked wherever it is new.
    pub(super) fn chest_put_down(&mut self, id: ItemId) {
        let Some(chest) = self.find_chest(id) else {
            return;
        };
        if chest.answers_wired() && chest.lock() {
            self.ledger.enter(Entry::ChestSet(chest));
        }
        self.chest_shown(id);
    }

    /// The room is open, with whatever chests there are in it.
    pub(super) fn find_chests(&mut self) {
        let all: Vec<ItemId> = self.chests_here().map(|(chest, _)| chest.id).collect();
        for id in all {
            self.find_chest(id);
            self.chest_shown(id);
        }
    }

    /// Has a chest know that it stands here.
    fn find_chest(&self, id: ItemId) -> Option<Arc<Chest>> {
        let item = &self.ground.arrangement.floor_item(id)?.item;
        let chest = item.chest.as_ref()?;
        chest.inside_mut().stands = Some(Spot {
            room: self.id.get(),
            owner: item.owner.id,
            name: Arc::clone(&item.owner.name),
        });
        Some(Arc::clone(chest))
    }

    /// A chest is not in the room any more.
    pub(super) fn chest_taken(&mut self, chest: &Chest) {
        self.chests.lookers.remove(&chest.id);
        self.chests.seen.remove(&chest.id);
        let mut inside = chest.inside_mut();
        (inside.is_looked_into, inside.stands) = (false, None);
    }

    /// Somebody leaves the room. They look into nothing any more, and some of their chests lock.
    pub(super) fn leave_chests(&mut self, visit: VisitId, user: i32) {
        let looked_into: Vec<ItemId> = self.chests.lookers.keys().copied().collect();
        for id in looked_into {
            self.look_away(visit, id);
        }
        let to_lock: Vec<Arc<Chest>> = self
            .chests_here()
            .filter(|(chest, owner)| *owner == user && chest.inside().care.lock.locks_itself)
            .map(|(chest, _)| Arc::clone(chest))
            .collect();
        for chest in to_lock {
            if chest.lock() {
                self.chest_set(&chest);
            }
        }
    }
}
