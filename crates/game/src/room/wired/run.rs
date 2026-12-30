//! Stacks going off, and calling one another.

use std::sync::Arc;

use super::event::Event;
use super::meter::CALL;
use super::monitor::About;
use super::selection::Selection;
use super::stack::{self, Laid, Scene, Stack};
use super::variables::folds::Fold;
use super::wording::Caught;
use super::{Job, Late, Rests, order};
use crate::furniture::wired::{Check, Deed, FurniSource, Picks, Trigger, UserSource};
use crate::furniture::{ItemId, Nature};
use crate::room::Room;
use crate::room::visitor::Client;

/// How many stacks may call one another in a row.
const DEEPEST: u32 = 10;

/// What the creator tools call it that a stack has been called.
pub(super) const CALLED: &str = "CUSTOM";

/// How many squares one effect calls the stacks of, and how many stacks.
const CALLED_AT_ONCE: usize = 20;

/// How many pulses an effect rests after it has had other stacks go off.
const REST_AFTER_CALL: u64 = 5;

/// How many it rests after it has had furniture take a step.
const REST_AFTER_STEP: u64 = 10;

impl<C: Client> Room<C> {
    /// Has the stack of a trigger go off that has got what it waits for, or that another has called. `caught` is
    /// what has been caught of the line that did it.
    pub(super) fn go_off(&mut self, mut scene: Scene, caught: &Caught) {
        if self.wired.chain.is_at_an_end() {
            return;
        }
        let arrangement = &self.ground.arrangement;
        let setup = self.wired.setup(scene.trigger).map(Arc::clone);
        let (Some(setup), Some(lies)) = (setup, arrangement.floor_item(scene.trigger)) else {
            return;
        };
        let Some(trigger) = stack::trigger(&setup) else {
            return;
        };
        let needs_somebody = !scene.is_called && trigger.needs_somebody();
        if needs_somebody && !self.is_somebody_there(&scene.event) {
            return;
        }
        let stack = Stack::at(lies.position, arrangement, &self.wired);
        if !stack.acts() && !trigger.acts_alone(&scene) {
            return;
        }
        scene.scope = Some(self.wired.scopes.open(scene.scope));
        self.keep_caught(&scene, caught);
        if !scene.is_called {
            self.flash(scene.trigger);
        }
        let since = self.wired.stopwatch();
        let work = stack.work(self.wired.nesting);
        if !self.may_run(&stack) || !self.has_time_for((&scene, &stack), work, false) {
            return;
        }
        self.wired.begin_looking();
        let has_run = self.run_stack(&mut scene, &stack, trigger, work);
        let unmet = self.wired.end_looking();
        if has_run {
            self.note_run((&scene, &stack), since, &unmet);
        }
    }

    /// Has a stack look for what it is about, and do what it does if its conditions are met. Says whether it has gone off.
    fn run_stack(
        &mut self,
        scene: &mut Scene,
        stack: &Stack,
        trigger: &Trigger,
        work: u32,
    ) -> bool {
        let tap = trigger.tap(scene);
        let acts_alone = trigger.acts_alone(scene);
        let looked = stack.acts().then(|| self.select(stack, scene));
        if looked.as_ref().is_some_and(|looked| !looked.suffices) {
            return false;
        }

        let scene = &*scene;
        self.take_stock(stack, scene);
        self.mark_rows(stack, scene);
        let met = self.weigh(stack, scene);
        let is_met = stack.is_met(&met) != scene.is_negated;
        let effects = stack.effects_if(is_met);
        if effects.is_empty() && !(is_met && acts_alone) {
            return false;
        }
        let found = &scene.selection;
        let work = work.saturating_add(found.work(&scene.event));
        if let Err(end) = self.wired.chain.admit(found.size(&scene.event)) {
            self.note_end(scene, end);
            return false;
        }
        if !self.has_time_for((scene, stack), work, true) {
            return false;
        }
        // What is called because something is not so spends nothing.
        if is_met && !scene.is_negated {
            self.let_by(&met, scene);
        }
        self.wired.line.is_hushed |= !scene.is_called && trigger.hides_line();
        if is_met {
            self.settle_tap(tap, &scene.event);
        }
        self.light_up(scene, stack, looked.map(|looked| looked.selectors));
        let is_at_once = !stack.is_in_order();
        self.wired.news.begin(is_at_once);
        if is_at_once {
            self.wired.folds.push(Fold::default());
        }
        self.begin_strides();
        self.set_going(scene, stack, effects);
        self.end_strides();
        self.wired.news.end();
        if is_at_once {
            self.close_fold();
        }
        true
    }

    /// Whether the stack of a trigger would go off for a line if its conditions were looked at now. Its selectors
    /// look for that, and have not rested yet when it does.
    pub(super) fn would_go_off(&mut self, mut scene: Scene, caught: &Caught) -> bool {
        let arrangement = &self.ground.arrangement;
        let Some(lies) = arrangement.floor_item(scene.trigger) else {
            return false;
        };
        let stack = Stack::at(lies.position, arrangement, &self.wired);
        scene.scope = Some(self.wired.scopes.open(scene.scope));
        self.keep_caught(&scene, caught);
        if stack.acts() && !self.select(&stack, &mut scene).suffices {
            return false;
        }
        self.take_stock(&stack, &scene);
        self.mark_rows(&stack, &scene);
        let met = self.weigh(&stack, &scene);
        stack.is_met(&met) && self.may_run(&stack)
    }

    /// The effects that go off at once have. What they want done with numbers is done now.
    fn close_fold(&mut self) {
        if let Some(fold) = self.wired.folds.pop() {
            self.unfold(fold);
        }
    }

    /// Has the extras of a stack light up that goes off, and the selectors that have looked for it, unless
    /// another stack has called it.
    fn light_up(&mut self, scene: &Scene, stack: &Stack, selectors: Option<Vec<ItemId>>) {
        let now = self.wired.clock.now();
        if let Some((limit, _)) = stack.limit()
            && let Some(memory) = self.wired.memory(limit)
        {
            memory.run(now);
        }
        for (extra, _) in &stack.extras {
            self.flash(*extra);
        }
        if !scene.is_called {
            for selector in selectors.into_iter().flatten() {
                self.flash_selector(selector);
            }
        }
    }

    /// Whether a stack has not gone off as often as it may already.
    fn may_run(&mut self, stack: &Stack) -> bool {
        let now = self.wired.clock.now();
        let Some((limit, (times, window))) = stack.limit() else {
            return true;
        };
        self.wired
            .memory(limit)
            .is_none_or(|memory| memory.may_run(now, times, window))
    }

    /// Which conditions of a stack are met. Each that is lights up.
    fn weigh(&mut self, stack: &Stack, scene: &Scene) -> Vec<ItemId> {
        let mut met = Vec::new();
        for (id, setup) in &stack.conditions {
            let is_met = match stack::condition(setup) {
                Some(condition) if condition.check == Check::MovesFit => {
                    self.is_all_movable(stack, scene)
                }
                Some(condition) => self.is_met(*id, condition, scene),
                None => false,
            };
            if is_met {
                self.flash(*id);
                met.push(*id);
            }
        }
        met
    }

    /// Whether whoever did it is in the room.
    pub(super) fn is_somebody_there(&self, event: &Event) -> bool {
        event.who.is_some_and(|who| self.unit_of(who).is_some())
    }

    /// Has effects go off: all of them, or as many as the extras leave, those that wait later.
    ///
    /// In a stack that goes off as it lies, all those that wait equally long go off together, and with the
    /// first of them. In any other only those do that come right after one another.
    fn set_going(&mut self, scene: &Scene, stack: &Stack, effects: Vec<Laid>) {
        let mut effects = self.leave(stack, effects);
        let is_somebody_there = self.is_somebody_there(&scene.event);
        effects.retain(|&(id, _)| is_somebody_there || !self.needs_somebody(id));

        let delay_of = |(_, setup): &Laid| {
            let effect = stack::effect(setup);
            effect.map_or(0, |effect| effect.delay.pulses())
        };
        if stack.is_in_order() {
            let delays: Vec<u64> = effects.iter().map(delay_of).collect();
            effects.sort_by_cached_key(|laid| {
                let delay = delay_of(laid);
                delays.iter().position(|&other| other == delay)
            });
        }
        for together in effects.chunk_by(|one, other| delay_of(one) == delay_of(other)) {
            let delay = together.first().map_or(0, delay_of);
            if delay == 0 {
                for (id, _) in together {
                    self.act(scene, *id, true);
                }
                continue;
            }
            let ids: Vec<ItemId> = together.iter().map(|&(id, _)| id).collect();
            for &id in &ids {
                self.flash(id);
            }
            let due = self.wired.clock.after(delay);
            let late = Late {
                looks_again: scene.selection.is_open(),
                scene: scene.put_off(),
                luggage: self.wired.scopes.pack(scene.scope),
                folds: !stack.is_in_order() && ids.len() > 1,
                is_alone: !stack.is_in_order() && ids.len() == 1,
                effects: ids,
                needs: stack.essentials(),
            };
            let number = together.first().and_then(|(_, setup)| stack::effect(setup));
            let number = number.map_or(0, |effect| effect.delay.number());
            if self.may_wait(&late, number) {
                self.wired.plan(due, Job::Act(Box::new(late)));
            }
        }
    }

    /// The effects the extras of a stack leave, in the order they go off in.
    fn leave(&mut self, stack: &Stack, mut effects: Vec<Laid>) -> Vec<Laid> {
        if stack.is_in_order() {
            return effects;
        }
        let ids: Vec<ItemId> = effects.iter().map(|&(id, _)| id).collect();
        let chosen = if let Some((extra, (pick, skip))) = stack.draw() {
            let Some(placed) = self.wired.boxes.get_mut(&extra) else {
                return effects;
            };
            let (pick, skip) = (usize::from(pick), usize::from(skip));
            placed.memory.choose(&ids, pick, skip, &mut self.chance)
        } else if let Some(extra) = stack.turns() {
            let memory = self.wired.memory(extra);
            let next = memory.and_then(|memory| memory.next_unseen(&ids));
            next.into_iter().collect()
        } else {
            order::arrange(&mut effects, &mut self.chance);
            return effects;
        };
        chosen
            .into_iter()
            .filter_map(|id| effects.iter().find(|(effect, _)| *effect == id).cloned())
            .collect()
    }

    /// Has effects go off that have waited for it. They have lit up already.
    ///
    /// Clients are told of what they do before anything is done with numbers.
    pub(super) fn act_late(&mut self, late: Late) {
        let mut scene = late.scene;
        scene.scope = Some(self.wired.scopes.unpack(None, late.luggage));
        // Whoever throws something then turns to it again.
        scene.firing = self.wired.next_firing();
        if late.looks_again
            && let Some(lies) = self.ground.arrangement.floor_item(scene.trigger)
        {
            let stack = Stack::at(lies.position, &self.ground.arrangement, &self.wired);
            self.look_otherwise(&stack, &mut scene);
        }
        let scene = &scene;
        let is_somebody_there = self.is_somebody_there(&scene.event);
        if late.is_alone {
            self.wired.news.is_told_at_once(true);
        } else {
            self.wired.news.open();
        }
        self.wired.news.begin(false);
        if late.folds {
            self.wired.folds.push(Fold::default());
        }
        let are_together = late.effects.len() > 1;
        if are_together {
            self.begin_strides();
        }
        for id in late.effects {
            if is_somebody_there || !self.needs_somebody(id) {
                self.act(scene, id, false);
            }
        }
        if are_together {
            self.end_strides();
        }
        self.wired.news.end();
        if late.is_alone {
            self.wired.news.is_told_at_once(false);
        } else {
            self.publish();
        }
        if late.folds {
            self.close_fold();
        }
    }

    /// Has an effect go off, unless it has just done so and is of those that rest.
    fn act(&mut self, scene: &Scene, id: ItemId, lights_up: bool) {
        let errand = self.errand();
        let now = self.wired.clock.now();
        let rests_for_each = self.settings.wired.rests == Rests::ForEach;
        let who = scene.event.who.filter(|_| rests_for_each);
        let whose = who.filter(|_| self.needs_somebody(id));
        let Some(placed) = self.wired.boxes.get_mut(&id) else {
            return;
        };
        let setup = Arc::clone(&placed.setup);
        let Some(effect) = stack::effect(&setup) else {
            return;
        };
        let rest = match &effect.deed {
            Deed::Call { .. } | Deed::Signal { .. } => REST_AFTER_CALL,
            deed if deed.rests() => REST_AFTER_STEP,
            _ => 0,
        };
        // Whoever gives prizes never rests: when three win, each of the three has something coming.
        let never_rests = matches!(effect.deed, Deed::Raffle(_));
        let memory = &mut placed.memory;
        if !never_rests
            && !memory.may_act(errand, now, rest)
            && !whose.is_some_and(|who| memory.may_act_for(who, errand, now, rest))
        {
            return;
        }
        if let Some(who) = who.filter(|_| rest > 0) {
            memory.act_for(who, now);
        }
        let other = self.wired.acting.replace(id);
        let is_done = self.carry_out(scene, id, &effect.deed);
        self.wired.acting = other;
        if lights_up && is_done {
            self.flash(id);
        }
    }

    /// Has the stacks go off that lie where some furniture is, but for the one that calls them.
    pub(super) fn call(&mut self, scene: &Scene, caller: ItemId, picks: &Picks, is_negated: bool) {
        if scene.depth >= DEEPEST {
            self.note_depth(scene.depth + 1, DEEPEST, CALLED);
            return;
        }
        let arrangement = &self.ground.arrangement;
        let place = |id: ItemId| arrangement.floor_item(id).map(|item| item.position);
        let own = place(caller);
        let mut squares = Vec::new();
        for square in self
            .furniture_for(picks, scene)
            .into_iter()
            .filter_map(place)
        {
            if Some(square) != own && !squares.contains(&square) {
                squares.push(square);
            }
        }
        let is_trigger = |id: &ItemId| {
            let setup = self.wired.setup(*id);
            setup.is_some_and(|setup| stack::trigger(setup).is_some())
        };
        let triggers: Vec<ItemId> = squares
            .into_iter()
            .take(CALLED_AT_ONCE)
            .flat_map(|square| arrangement.at(square))
            .filter(|item| matches!(item.item.definition.kind.nature, Nature::Wired(Some(_))))
            .map(|item| item.item.id)
            .filter(is_trigger)
            .take(CALLED_AT_ONCE)
            .collect();

        let found = &scene.selection;
        let furni = found
            .furni_now()
            .sought()
            .map_or(FurniSource::Trigger, |_| FurniSource::Selector);
        let people = found
            .people_now()
            .sought()
            .map_or(UserSource::Trigger, |_| UserSource::Selector);
        let furni = if furni == FurniSource::Trigger && scene.event.item.is_none() {
            Vec::new()
        } else {
            self.furniture_at(furni, [].into_iter(), scene)
        };
        let selection = Selection::passed_on(furni, self.people_at(people, scene));
        let glossary = self.glossary(scene);
        for trigger in triggers {
            if !self.admits_call()
                || !self.admits_work(CALL, "stack call", About::named("call_stacks"))
            {
                return;
            }
            let event = Event {
                glossary: Arc::clone(&glossary),
                ..Event::new(scene.event.cause, scene.event.who).by_wired()
            };
            let firing = self.wired.next_firing();
            let theirs = Scene {
                is_called: true,
                is_negated,
                depth: scene.depth + 1,
                selection: selection.clone(),
                scope: scene.scope,
                ..Scene::new(trigger, event, firing)
            };
            self.go_off(theirs, &Caught::default());
        }
    }
}
