//! People dealing by contracts.
//!
//! The room says who is to deal, by which contract and with which chests. The hotel has them do so, for what people give is in
//! no room, and says what has [come of it](Room::conclude). Whoever gets something for nothing gets it at once.

use std::sync::Arc;

use super::event::{Cause, Event, Who};
use super::stack::{self, Scene, Stack};
use crate::furniture::chest::{Chest, Refusal};
use crate::furniture::wired::contract::{
    Bargain, Clause, Contract, ContractKind, Dealing, Draft, Element, Good, Layout, Outcome,
    Proposal, Rescission, Times, Totals, Withdrawal, contents, drafted, edit,
};
use crate::furniture::wired::{Deed, Earnings, Extra, FurniSource, Operand, Setup};
use crate::furniture::{ItemId, Mount};
use crate::room::Room;
use crate::room::chests::{ChestGift, Due, Invitation, Reason};
use crate::room::ledger::Entry;
use crate::room::visitor::{Client, VisitId};
use crate::room::wired::Sway;

/// The article that every poster is a copy of.
const POSTER: &str = "poster";

/// What the creator tools call it that people deal.
const DEALING: &str = "init_transaction";

/// The number of credits among the currencies.
const CREDITS: i32 = -1;

/// A number that may go by a variable of furniture, where what is picked second is this.
fn second_among(by: &Operand, second: &[ItemId]) -> Operand {
    let mut by = by.clone();
    by.what.furni.items = second.to_vec();
    by
}

/// What people are to deal by, once it is known.
struct Terms<'a> {
    /// The contract.
    id: ItemId,
    contract: &'a Contract,
    /// The chests, the one with the lowest number first, and whose each is.
    chests: Vec<(Arc<Chest>, i32)>,
    times: Times,
    seconds: Option<u32>,
}

impl<C: Client> Room<C> {
    fn contract(&self, id: ItemId) -> Option<&Contract> {
        match &**self.wired.setup(id)? {
            Setup::Extra(Extra::Contract(contract)) => Some(contract),
            _ => None,
        }
    }

    /// Triggers hear that something has come of a deal, or nothing. An effect does not have them hear of it in a stack that has
    /// gone off because of a deal itself, or there would be no end to it.
    pub(super) fn note_outcome(
        &mut self,
        scene: &Scene,
        (who, item): (Option<Who>, ItemId),
        outcome: Outcome,
    ) {
        if !scene.event.is_of_a_deal() {
            self.hear_of_deal(who, item, outcome);
        }
    }

    fn hear_of_deal(&mut self, who: Option<Who>, item: ItemId, outcome: Outcome) {
        let cause = match outcome {
            Outcome::Done(_) => Cause::Dealt,
            Outcome::Failed(_) => Cause::Undealt,
        };
        let is_here = self.ground.arrangement.item(item).is_some();
        let event = Event {
            item: is_here.then_some(item),
            outcome: Some(outcome),
            ..Event::new(cause, who)
        };
        self.happen(event.by_wired());
    }

    /// The hotel says what has come of a deal.
    pub(in crate::room) fn conclude(&mut self, who: Option<Who>, item: ItemId, outcome: Outcome) {
        let who = who.filter(|&who| self.unit_of(who).is_some());
        if let Outcome::Failed(why) = outcome
            && self.contract(item).is_some()
        {
            self.note_no_deal(why, DEALING, item);
        }
        self.hear_of_deal(who, item, outcome);
    }

    /// Has people deal by a contract.
    pub(super) fn deal(&mut self, scene: &Scene, id: ItemId, dealing: &Dealing) {
        self.begin_deals(scene, id, dealing);
        // If something was to be in place of what somebody was dealing by, it would have come by now.
        if let Some(Who::Visitor(visit)) = scene.event.who {
            self.ledger.enter(Entry::Proposed(visit, None));
        }
    }

    fn begin_deals(&mut self, scene: &Scene, id: ItemId, dealing: &Dealing) {
        // Either may be picked for the other.
        let mut picked = self.others_for(&dealing.chests, scene);
        picked.extend(self.others_for(&dealing.contracts, scene));
        let mut contracts = Vec::new();
        for &one in &picked {
            if self.contract(one).is_some() && !contracts.contains(&one) {
                contracts.push(one);
            }
        }
        let mut traders = Vec::new();
        for who in self.people_for(dealing.users, scene) {
            if let Who::Visitor(visit) = who
                && !traders.contains(&visit)
            {
                traders.push(visit);
            }
        }
        let who = scene.event.who;
        let fail = |room: &mut Self, item, why| {
            room.note_no_deal(why, DEALING, id);
            room.hear_of_deal(who, item, Outcome::Failed(why));
        };
        let &[contract_id] = contracts.as_slice() else {
            for &visit in &traders {
                self.refuse_somebody(Some(Who::Visitor(visit)), Refusal::NotOneContract);
            }
            return fail(self, id, Refusal::NotOneContract);
        };
        if traders.is_empty() {
            return fail(self, contract_id, Refusal::Misconfigured);
        }
        let Some(contract) = self.contract(contract_id).cloned() else {
            return;
        };
        picked.extend(&contract.chests);
        let terms = Terms {
            id: contract_id,
            contract: &contract,
            chests: self.chests_to_deal_with(id, &picked),
            times: self.times_of(dealing, scene),
            seconds: dealing
                .is_timed
                .then(|| u32::try_from(dealing.seconds).unwrap_or_default()),
        };
        for visit in traders {
            if let Err(why) = self.begin_deal(scene, visit, &terms) {
                fail(self, contract_id, why);
            }
        }
    }

    /// The chests among these that something can go into or come out of, for a box that is somebody's.
    fn chests_to_deal_with(&self, dealer: ItemId, picked: &[ItemId]) -> Vec<(Arc<Chest>, i32)> {
        let owner = |id: ItemId| Some(self.ground.arrangement.floor_item(id)?.item.owner.id);
        let own_only = self.settings.wired.own_chests_only;
        let own = owner(dealer);
        let mut picked = picked.to_vec();
        picked.sort_unstable();
        picked.dedup();
        let chests = picked.into_iter().filter_map(|id| {
            let chest = self.chest(id)?;
            let is_usable = chest.answers_wired() && !chest.is_locked();
            let is_whose = !own_only || owner(id) == own;
            (is_usable && is_whose).then(|| (Arc::clone(chest), owner(id).unwrap_or_default()))
        });
        chests.collect()
    }

    fn times_of(&self, dealing: &Dealing, scene: &Scene) -> Times {
        let by = second_among(&dealing.times, &dealing.contracts.items);
        let number = self.number_beside(&by, &dealing.chests.items, scene);
        Times::new(dealing.repeats, number.unwrap_or(1))
    }

    /// Has somebody deal, or says why they cannot.
    fn begin_deal(
        &mut self,
        scene: &Scene,
        visit: VisitId,
        terms: &Terms<'_>,
    ) -> Result<(), Refusal> {
        let trader = Some(Who::Visitor(visit));
        let may_trade = self
            .visitor(visit)
            .map(|visitor| visitor.pocket.may_trade());
        if may_trade != Some(true) {
            self.refuse_somebody(trader, Refusal::MayNotTrade);
            return Err(Refusal::MayNotTrade);
        }
        let contract = terms.contract;
        let is_donation = contract.takes_anything();
        let bargain = if is_donation {
            None
        } else {
            // Only triggers hear of this, for whoever set it off can do nothing about it.
            Some(
                self.bargain(contract, scene)
                    .ok_or(Refusal::Misconfigured)?,
            )
        };
        let asked = bargain.as_ref().filter(|bargain| bargain.is_free());
        if terms.chests.is_empty() {
            self.refuse_somebody(trader, Refusal::Forbidden);
            return Err(Refusal::Forbidden);
        }
        if let Some(bargain) = asked {
            let given = self.reward(scene, visit, terms, bargain);
            if let Err(why) = given {
                self.refuse_somebody(trader, why);
            }
            return given;
        }
        let proposal = Proposal {
            contract: terms.id,
            chests: terms
                .chests
                .iter()
                .map(|(chest, _)| Arc::clone(chest))
                .collect(),
            bargain,
            times: if is_donation {
                Times::default()
            } else {
                terms.times
            },
            text: match contract.kind {
                ContractKind::Payment => contract.request.clone(),
                ContractKind::Reward => contract.praise.clone(),
                ContractKind::Trade | ContractKind::Bespoke => String::new(),
            },
            layout: match contract.kind {
                ContractKind::Payment => contract.layout,
                _ => Layout::Generic,
            },
            seconds: terms.seconds,
        };
        let invitation = Invitation {
            proposal,
            by: scene.event.who,
            is_quiet: scene.event.is_of_a_deal(),
        };
        let entry = Entry::Proposed(visit, Some(Box::new(invitation)));
        self.ledger.enter(entry);
        Ok(())
    }

    /// Gives somebody what a contract gives for nothing: all of it, or nothing if there is not enough in the chests.
    fn reward(
        &mut self,
        scene: &Scene,
        visit: VisitId,
        terms: &Terms<'_>,
        bargain: &Bargain,
    ) -> Result<(), Refusal> {
        let times = terms.times.for_nothing();
        let wanted = Due::of(&bargain.times(times).returns);
        if wanted.is_nothing() {
            // The hotel has nothing to do with it, or a stack that waits for this and does it again would never end.
            let outcome = Outcome::Done(Totals::new(times, (0, 0), &[]));
            self.hear_of_deal(scene.event.who, terms.id, outcome);
            return Ok(());
        }
        let coming = self
            .visitor(visit)
            .and_then(|visitor| visitor.pocket.expect_gift());
        let Some(coming) = coming else {
            return Ok(());
        };
        let parts = wanted.take_from(&terms.chests).ok_or(Refusal::FundsGone)?;
        let is_reward = terms.contract.kind == ContractKind::Reward;
        let name = self.visitor(visit).map(|visitor| {
            visitor.pocket.expect_money(CREDITS, wanted.coins());
            visitor.profile.name.clone()
        });
        let gift = ChestGift {
            name: name.unwrap_or_default(),
            parts,
            text: if is_reward {
                terms.contract.praise.clone()
            } else {
                String::new()
            },
            is_shown: is_reward && terms.contract.is_shown,
            about: format!("{}, x{times}", terms.id),
            why: Reason::Contract(terms.id),
            earned_by: if is_reward {
                terms.contract.earnings
            } else {
                Earnings::default()
            },
            times,
            by: scene.event.who,
            is_quiet: scene.event.is_of_a_deal(),
            owners: terms.chests.iter().map(|(_, owner)| *owner).collect(),
            coming,
        };
        self.ledger.enter(Entry::ChestGave(visit, Box::new(gift)));
        Ok(())
    }

    /// What a contract comes to right now. One that goes by something that is not there comes to nothing.
    fn bargain(&self, contract: &Contract, scene: &Scene) -> Option<Bargain> {
        let wares = &self.settings.wired.wares;
        let Some(sides) = &contract.bespoke else {
            return Some(Bargain::of(&contract.prices, &contract.returns, wares));
        };
        let [price, reward] = &**sides;
        let picks = (&*price.models.items, &*reward.models.items);
        let price = self.side(price, picks, scene)?;
        let reward = self.side(reward, picks, scene)?;
        Some(Bargain::of(&[price], &reward, wares))
    }

    /// One side of a bespoke contract. There is nothing on one that is off, and `None` is something that cannot be made out.
    fn side(
        &self,
        side: &Element,
        (first, second): (&[ItemId], &[ItemId]),
        scene: &Scene,
    ) -> Option<Vec<Clause>> {
        if !side.is_on {
            return Some(Vec::new());
        }
        let by = second_among(&side.amount, second);
        let amount = self.number_beside(&by, first, scene)?;
        let amount = Element::number(Some(amount).filter(|amount| *amount >= 1)?);
        let what = if side.is_furniture {
            let models = self.others_for(&side.models, scene);
            let items = models
                .iter()
                .filter_map(|&id| self.ground.arrangement.item(id));
            let model = items.into_iter().next()?;
            let is_wall = model.definition.mount == Mount::Wall;
            let is_poster = is_wall && model.definition.name == POSTER;
            Good::Furniture {
                is_wall,
                article: model.definition.id,
                poster: if is_poster {
                    model.state.clone()
                } else {
                    String::new()
                },
            }
        } else {
            Good::Money(CREDITS)
        };
        Some(vec![Clause { what, amount }])
    }

    /// Has whoever set an effect off stop dealing.
    pub(super) fn rescind(&mut self, scene: &Scene, id: ItemId, rescission: &Rescission) {
        // It would have itself go off again and again.
        let is_quiet = scene.event.is_of_a_deal();
        let otherwise = (rescission.is_old && !is_quiet).then_some(id);
        let Some(Who::Visitor(visit)) = scene.event.who else {
            if let Some(id) = otherwise {
                let outcome = Outcome::Failed(Refusal::CalledOff);
                self.hear_of_deal(scene.event.who, id, outcome);
            }
            return;
        };
        let contracts = (!rescission.is_any).then(|| {
            let picked = self.furniture_for(&rescission.contracts, scene);
            let contracts = picked.into_iter().filter(|&id| self.contract(id).is_some());
            contracts.collect()
        });
        let withdrawal = Withdrawal {
            contracts,
            is_replaced: self.is_before_a_deal(id),
            otherwise,
            is_quiet,
        };
        self.ledger.enter(Entry::Withdrawn(visit, withdrawal));
    }

    /// Whether an effect that has people deal comes after another in a stack, and goes off at the same time.
    fn is_before_a_deal(&self, id: ItemId) -> bool {
        let Some(lies) = self.ground.arrangement.floor_item(id) else {
            return false;
        };
        let stack = Stack::at(lies.position, &self.ground.arrangement, &self.wired);
        let effects = stack
            .effects
            .iter()
            .filter_map(|(id, setup)| Some((*id, stack::effect(setup)?)));
        let mut after = effects.skip_while(|(other, _)| *other != id);
        let own = after.next().map(|(_, effect)| effect.delay);
        after.any(|(_, effect)| Some(effect.delay) == own && matches!(effect.deed, Deed::Deal(_)))
    }

    /// Has a client open its own window for a contract, if that can show it. Says whether it does.
    pub(super) fn touch_contract(&mut self, visit: VisitId, id: ItemId) -> bool {
        let pass = self.visitor(visit).map(|visitor| visitor.wired);
        if pass.is_some_and(|pass| pass.may_set != Sway::Nothing) {
            self.move_chests_on(id);
        }
        let is_shown = pass.is_some_and(|pass| pass.may_look)
            && self.contract(id).is_some_and(|contract| {
                let wares = &self.settings.wired.wares;
                contract.chests.is_empty() && Draft::of(id, contract, wares).is_some()
            });
        if is_shown {
            self.tell_one(visit, edit(id));
        }
        is_shown
    }

    /// In older rooms chests were picked for contracts. They belong to the effects that have people deal by them, and are moved
    /// there before somebody changes a contract that would fit in the client's window without them.
    fn move_chests_on(&mut self, id: ItemId) {
        let Some(contract) = self.contract(id).filter(|c| !c.chests.is_empty()) else {
            return;
        };
        let fits = match contract.kind {
            ContractKind::Bespoke => {
                contract.bespoke.is_none() && contract.plain_elements().is_some()
            }
            _ => Draft::of(id, contract, &self.settings.wired.wares).is_some(),
        };
        if !fits {
            return;
        }
        let mut contract = contract.clone();
        let chests = std::mem::take(&mut contract.chests);
        let is_picked = |source| matches!(source, FurniSource::Picked | FurniSource::SecondPicks);
        let most = self.settings.wired.limits.picks;
        let mut changed = Vec::new();
        for (&dealer, placed) in &self.wired.boxes {
            let Setup::Effect(effect) = &*placed.setup else {
                continue;
            };
            let Deed::Deal(dealing) = &effect.deed else {
                continue;
            };
            // Nobody can say by which contracts this one has people deal.
            if !is_picked(dealing.contracts.source) {
                return;
            }
            let mut picks = dealing.picks();
            if !picks.any(|picks| picks.items.contains(&id)) {
                continue;
            }
            let mut dealing = dealing.clone();
            for &chest in &chests {
                if !dealing.chests.items.contains(&chest) {
                    dealing.chests.items.push(chest);
                }
            }
            if !is_picked(dealing.chests.source) || dealing.chests.items.len() > most {
                return;
            }
            let mut effect = effect.clone();
            effect.deed = Deed::Deal(dealing);
            changed.push((dealer, Setup::Effect(effect)));
        }
        if changed.is_empty() {
            return;
        }
        changed.push((id, Setup::Extra(Extra::Contract(Box::new(contract)))));
        for (id, setup) in changed {
            self.wired.install(id, setup.clone(), false);
            self.ledger.enter(Entry::Wired(id, Box::new(setup)));
        }
    }

    /// A client's window asks what is in a contract.
    pub(in crate::room) fn show_contract(&self, visit: VisitId, id: ItemId) {
        if !self.visitor(visit).is_some_and(|v| v.wired.may_look) {
            return;
        }
        let wares = &self.settings.wired.wares;
        let contract = self.contract(id);
        let draft = contract.and_then(|contract| Draft::of(id, contract, wares));
        if let Some(draft) = draft {
            self.tell_one(visit, contents(&draft));
        }
    }

    /// Somebody changes a contract in that window.
    pub(in crate::room) fn set_contract(&mut self, visit: VisitId, draft: &Draft) {
        let may_set = |pass: super::WiredPass| pass.may_set != Sway::Nothing;
        if !self.visitor(visit).is_some_and(|v| may_set(v.wired)) {
            return;
        }
        let id = self.ground.arrangement.known(ItemId::new(draft.id));
        let contract = self.contract(id);
        let Some(contract) = contract.filter(|c| c.kind != ContractKind::Bespoke) else {
            return;
        };
        let settled = draft.settle(contract, &self.settings.wired.wares);
        let is_done = settled.is_some();
        if let Some(contract) = settled {
            let setup = Setup::Extra(Extra::Contract(Box::new(contract)));
            self.wired.install(id, setup.clone(), false);
            self.ledger.enter(Entry::Wired(id, Box::new(setup)));
        }
        self.tell_one(visit, drafted(id, is_done));
    }
}
