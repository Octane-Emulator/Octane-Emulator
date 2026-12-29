//! What boxes give people out of chests, and what conditions and extras see in them.

use std::collections::BTreeSet;
use std::sync::Arc;

use super::clock::PULSES;
use super::event::Who;
use super::stack::{Scene, Stack};
use crate::furniture::ItemId;
use crate::furniture::chest::{Chest, Keeps, Refusal, Stowed, refused, shown};
use crate::furniture::wired::contract::Outcome;
use crate::furniture::wired::{
    Earnings, Extra, FurniSource, Held, Holder, Models, Operand, Payment, Payout, Picks, Setup,
    Stocktaking, Stored,
};
use crate::room::chests::{ChestGift, ChestShare, Reason};
use crate::room::ledger::Entry;
use crate::room::rights::Rights;
use crate::room::visitor::Client;
use crate::room::{Room, packet as room_packet};

/// For how many pulses the room is not told again that a box can use none of its chests.
const BETWEEN_WARNINGS: u64 = 20 * PULSES;

/// For how many pulses nobody is told again that a box cannot do some one thing.
const BETWEEN_FAILURES: u64 = 40 * PULSES;

/// The key of what clients say when boxes ask people into a group too often.
pub(super) const TOO_MANY_ASKED: &str = "group_invitation_limit";

/// The number of credits among the currencies.
const CREDITS: i32 = -1;

/// The article that every poster is a copy of.
const POSTER: &str = "poster";

/// Which furniture counts, by what it is a copy of.
#[derive(Debug, Default)]
struct Wanted {
    /// Whatever is a copy of these.
    articles: BTreeSet<i32>,
    /// Of these only the same poster.
    posters: BTreeSet<(i32, String)>,
}

impl Wanted {
    /// Each sort by itself. A poster is no sort of its own where all copies of its article count.
    fn each(&self) -> Vec<Self> {
        let articles = self.articles.iter().map(|&article| Self {
            articles: [article].into(),
            posters: BTreeSet::new(),
        });
        let posters = self.posters.iter();
        let posters = posters.filter(|(article, _)| !self.articles.contains(article));
        let posters = posters.map(|poster| Self {
            articles: BTreeSet::new(),
            posters: [poster.clone()].into(),
        });
        articles.chain(posters).collect()
    }

    fn has(&self, stowed: &Stowed) -> bool {
        self.articles.contains(&stowed.article)
            || (stowed.is_wall
                && self
                    .posters
                    .contains(&(stowed.article, stowed.poster.clone())))
    }
}

fn count<'a>(furniture: impl IntoIterator<Item = &'a Stowed>, wanted: &Wanted) -> i32 {
    let furniture = furniture.into_iter();
    let count = furniture.filter(|stowed| wanted.has(stowed)).count();
    i32::try_from(count).unwrap_or(i32::MAX)
}

impl<C: Client> Room<C> {
    /// The chests among these, each once. Either lot of picks is meant by its own.
    fn chests_among(&self, picks: &Picks, scene: &Scene) -> Vec<Arc<Chest>> {
        let mut chests: Vec<Arc<Chest>> = Vec::new();
        for id in self.others_for(picks, scene) {
            if let Some(chest) = self.chest(id)
                && !chests.contains(chest)
            {
                chests.push(Arc::clone(chest));
            }
        }
        chests
    }

    /// The number a box goes by, which may be that of a variable of what was picked first.
    pub(super) fn number_beside(
        &self,
        by: &Operand,
        first: &[ItemId],
        scene: &Scene,
    ) -> Option<i32> {
        if !by.is_variable {
            return Some(by.number);
        }
        let mut what = by.what.clone();
        if what.furni.source == FurniSource::Picked {
            what.furni.items = first.to_vec();
        }
        self.number_by(&what, scene)
    }

    /// Has the hotel give people something out of chests. They have to belong to whoever the box belongs to.
    pub(super) fn pay_out_of_chests(&mut self, scene: &Scene, id: ItemId, payout: &Payout) {
        let amount = if payout.is_everything {
            i32::MAX
        } else {
            let first = &payout.chests.items;
            match self.number_beside(&payout.amount, first, scene) {
                Some(amount) if amount > 0 => amount,
                // Only what somebody has typed can be nothing on purpose.
                Some(_) if !payout.amount.is_variable => return,
                _ => {
                    let who = (scene.event.who, id);
                    let outcome = Outcome::Failed(Refusal::Misconfigured);
                    return self.note_outcome(scene, who, outcome);
                }
            }
        };
        let owner = |id: ItemId| Some(self.ground.arrangement.floor_item(id)?.item.owner.id);
        let own = owner(id);
        // The second lot is no lot of chests here.
        let mut chests = Vec::new();
        for chest in self.furniture_for(&payout.chests, scene) {
            let is_theirs = owner(chest) == own;
            if let Some(chest) = self.chest(chest).filter(|_| is_theirs)
                && chest.size.keeps == payout.what.keeps()
                && chest.answers_wired()
                && !chest.is_locked()
                && !chests.contains(chest)
            {
                chests.push(Arc::clone(chest));
            }
        }
        if chests.is_empty() {
            self.warn_of_chests(scene);
            let outcome = Outcome::Failed(Refusal::Forbidden);
            return self.note_outcome(scene, (scene.event.who, id), outcome);
        }
        let people = self.people_for(payout.users, scene);
        if payout.is_everything && people.len() > 1 {
            self.refuse_somebody(scene.event.who, Refusal::AllForMany);
            let name = self.about(id).name;
            self.note_no_deal(Refusal::AllForMany, name.trim_start_matches("wf_act_"), id);
            let outcome = Outcome::Failed(Refusal::AllForMany);
            return self.note_outcome(scene, (scene.event.who, id), outcome);
        }
        for who in people {
            let Who::Visitor(visit) = who else {
                continue;
            };
            let Some(visitor) = self.visitor(visit) else {
                continue;
            };
            let (name, pocket) = (visitor.profile.name.clone(), Arc::clone(&visitor.pocket));
            if !pocket.may_trade() {
                self.refuse_somebody(Some(who), Refusal::MayNotTrade);
                continue;
            }
            let Some(coming) = pocket.expect_gift() else {
                continue;
            };
            let parts = self.draw_from(&chests, payout.what, amount, own.unwrap_or_default());
            if parts.is_empty() {
                let outcome = Outcome::Failed(Refusal::FundsGone);
                self.note_outcome(scene, (Some(who), id), outcome);
                continue;
            }
            let coins = parts.iter().map(|part| part.coins);
            let coins = coins.fold(0, i32::saturating_add);
            if coins > 0 {
                pocket.expect_money(CREDITS, coins);
            }
            let much = if payout.is_everything {
                "all".to_owned()
            } else {
                amount.to_string()
            };
            let gift = ChestGift {
                name,
                parts,
                text: payout.text.clone(),
                is_shown: payout.is_shown,
                about: format!("{id}, {much}"),
                why: Reason::Box(id),
                earned_by: match payout.what {
                    Payment::Coins(earnings) => earnings,
                    Payment::Furniture(_) => Earnings::default(),
                },
                times: 1,
                by: Some(who),
                is_quiet: scene.event.is_of_a_deal(),
                owners: Vec::new(),
                coming,
            };
            self.ledger.enter(Entry::ChestGave(visit, Box::new(gift)));
        }
    }

    /// Takes so much out of chests, one after the other.
    fn draw_from(
        &mut self,
        chests: &[Arc<Chest>],
        what: Payment,
        amount: i32,
        owner: i32,
    ) -> Vec<ChestShare> {
        let mut left = amount;
        let mut parts = Vec::new();
        for chest in chests {
            let (coins, furniture) = match what {
                Payment::Coins(_) => (chest.take_coins(left), Vec::new()),
                Payment::Furniture(turn) => {
                    let most = usize::try_from(left).unwrap_or(usize::MAX);
                    (0, chest.draw(turn, self.chance.lot(), most))
                }
            };
            let much = i32::try_from(furniture.len()).unwrap_or(i32::MAX);
            let much = coins.max(much);
            if much > 0 {
                left = left.saturating_sub(much);
                parts.push(ChestShare {
                    chest: Arc::clone(chest),
                    owner,
                    coins,
                    furniture,
                    left: chest.amount(),
                });
            }
        }
        parts
    }

    pub(super) fn refuse_somebody(&self, who: Option<Who>, why: Refusal) {
        if let Some(Who::Visitor(visit)) = who {
            self.tell_one(visit, refused(why));
        }
    }

    /// A box can use none of its chests. Whoever has set it off is told, and everybody once in a while.
    fn warn_of_chests(&mut self, scene: &Scene) {
        self.refuse_somebody(scene.event.who, Refusal::Forbidden);
        let now = self.wired.clock.now();
        let is_due = |at: u64| now.saturating_sub(at) >= BETWEEN_WARNINGS;
        if self.wired.warned_at.is_none_or(is_due) {
            self.wired.warned_at = Some(now);
            self.tell(room_packet::wired_fails("transaction_failure"));
        }
    }

    /// A box cannot do what it is to. Whoever has rights here is told why, each thing only once in a while.
    pub(super) fn fail(&mut self, key: &'static str) {
        if !self.is_failure_told(key) {
            return;
        }
        let Some(packet) = self.sound(room_packet::wired_fails(key)) else {
            return;
        };
        for visitor in self.visitors.iter().filter(|v| v.rights > Rights::None) {
            visitor.client.send(&packet);
        }
    }

    /// Boxes ask people into a group more often than the hotel lets a room do. Whoever has the room is told, once in a while.
    pub(super) fn warn_of_invitations(&mut self) {
        let owner = self.settings.owner.id;
        if self.is_failure_told(TOO_MANY_ASKED)
            && let Some(visitor) = self.visitors.iter().find(|v| v.profile.id == owner)
        {
            self.tell_one(visitor.visit, room_packet::wired_overdoes(TOO_MANY_ASKED));
        }
    }

    /// Whether it is time to tell of something again that boxes cannot do. The monitor counts it if so.
    fn is_failure_told(&mut self, key: &'static str) -> bool {
        let now = self.wired.clock.now();
        let last = self.wired.failed_at.get(key);
        if last.is_some_and(|&at| now.saturating_sub(at) < BETWEEN_FAILURES) {
            return false;
        }
        self.wired.failed_at.insert(key, now);
        let time = self.wired.time();
        self.wired.monitor.count_failure(key, time);
        true
    }

    /// The furniture that stands for whatever is like it.
    fn wanted(&self, sorts: &Picks, tells_posters_apart: bool, scene: &Scene) -> Wanted {
        let mut wanted = Wanted::default();
        for id in self.others_for(sorts, scene) {
            let arrangement = &self.ground.arrangement;
            let poster = arrangement.wall_item(id).filter(|_| tells_posters_apart);
            let poster = poster.filter(|item| item.item.definition.name == POSTER);
            if let Some(poster) = poster {
                let key = (poster.item.definition.id, poster.item.state.clone());
                wanted.posters.insert(key);
            } else if let Some(item) = arrangement.item(id) {
                wanted.articles.insert(item.definition.id);
            }
        }
        wanted
    }

    /// Whether there is so much in each of some chests, or of each sort in all of them together, or in any and of any. If it
    /// is about everything in them and there are none, it is so.
    pub(super) fn is_stored(&self, stored: &Stored, scene: &Scene) -> bool {
        let chests = self.chests_among(&stored.chests, scene);
        let (amounts, first): (Vec<i32>, _) = if let Some(Models { picks, article }) = &stored.sorts
        {
            let mut wanted = self.wanted(picks, true, scene);
            if *article > 0 {
                wanted.articles.insert(*article);
            }
            let usable = chests.iter().filter(|chest| chest.answers_wired());
            let inside: Vec<_> = usable.map(|chest| chest.inside()).collect();
            let much = |sort: &Wanted| {
                let amounts = inside.iter().map(|inside| count(&inside.furniture, sort));
                amounts.fold(0, i32::saturating_add)
            };
            let amounts: Vec<i32> = wanted.each().iter().map(much).collect();
            // Of no sort there is nothing.
            let amounts = if amounts.is_empty() { vec![0] } else { amounts };
            (amounts, &picks.items)
        } else {
            if chests.is_empty() {
                return true;
            }
            // To wired there is nothing in one that does not answer it.
            let much = |chest: &Arc<Chest>| {
                if chest.answers_wired() {
                    chest.amount()
                } else {
                    0
                }
            };
            (chests.iter().map(much).collect(), &stored.chests.items)
        };
        // What the second condition has for its second lot are its chests.
        let mut by = stored.amount.clone();
        if stored.sorts.is_some() {
            by.what.furni.items.clone_from(&stored.chests.items);
        }
        let other = self.number_beside(&by, first, scene);
        other.is_some_and(|other| {
            let is_so = |much: i32| stored.order.holds(much.into(), other.into());
            stored.quantifier.holds(amounts, is_so)
        })
    }

    /// Has the extras of a stack count what is in chests.
    pub(super) fn take_stock(&mut self, stack: &Stack, scene: &Scene) {
        for (_, setup) in &stack.extras {
            if let Setup::Extra(Extra::Stocktaking(stocktaking)) = &**setup {
                self.count_stock(stocktaking, scene);
            }
        }
    }

    fn count_stock(&mut self, stocktaking: &Stocktaking, scene: &Scene) {
        let Some(variable) = stocktaking.variable else {
            return;
        };
        let maker = self.wired.maker(variable, Holder::Context);
        let Some(has_value) = maker
            .filter(|maker| maker.table.is_none())
            .map(|maker| maker.has_value)
        else {
            return;
        };
        let wanted = self.wanted(&stocktaking.sorts, false, scene);
        let mut amount = 0_i32;
        for chest in self.chests_among(&stocktaking.chests, scene) {
            let inside = chest.inside();
            if inside.care.answers_wired && chest.size.keeps == Keeps::Furniture {
                let much = if stocktaking.is_shown_only {
                    let shown = shown(&inside.furniture, inside.care.preview, chest.seeds);
                    count(shown, &wanted)
                } else {
                    count(&inside.furniture, &wanted)
                };
                amount = amount.saturating_add(much);
            }
        }
        let now = self.wired.seconds();
        let held = Held {
            number: has_value.then_some(amount),
            since: now,
            changed: now,
        };
        self.wired.scopes.give(scene.scope, variable, held, true);
    }
}
