//! Stacks going off, and calling one another.

use std::sync::Arc;

use super::event::Event;
use super::meter::CALL;
use super::selection::Selection;
use super::stack::{self, Laid, Scene, Stack};
use super::{Job, Late};
use crate::furniture::wired::{Deed, FurniSource, Picks, UserSource};
use crate::furniture::{ItemId, Nature};
use crate::room::Room;
use crate::room::visitor::Client;

/// How many stacks may call one another in a row.
const DEEPEST: u32 = 10;

/// How many squares one effect calls the stacks of, and how many stacks.
const CALLED_AT_ONCE: usize = 20;

/// How many pulses an effect rests after it has had other stacks go off.
const REST_AFTER_CALL: u64 = 5;

/// How many it rests after it has had furniture take a step.
const REST_AFTER_STEP: u64 = 10;

impl<C: Client> Room<C> {
    /// Has the stack of a trigger go off that has got what it waits for, or that another has called. Says
    /// whether it did.
    pub(super) fn go_off(&mut self, mut scene: Scene) -> bool {
        if self.wired.chain.is_at_an_end() {
            return false;
        }
        let arrangement = &self.ground.arrangement;
        let setup = self.wired.setup(scene.trigger).map(Arc::clone);
        let (Some(setup), Some(lies)) = (setup, arrangement.floor_item(scene.trigger)) else {
            return false;
        };
        let Some(trigger) = stack::trigger(&setup) else {
            return false;
        };
        let needs_somebody = !scene.is_called && trigger.needs_somebody();
        if needs_somebody && !self.is_somebody_there(&scene.event) {
            return false;
        }
        let stack = Stack::at(lies.position, arrangement, &self.wired);
        if !stack.acts() && !trigger.hides_line() {
            return false;
        }
        if !scene.is_called {
            self.flash(scene.trigger);
        }
        let work = stack.work(scene.depth);
        if !self.may_run(&stack) || !self.wired.meter.has_time_for(work) {
            return false;
        }
        let looked = stack.acts().then(|| self.select(&stack, &mut scene));
        if looked.as_ref().is_some_and(|looked| !looked.suffices) {
            return false;
        }

        let is_met = self.weigh(&stack, &scene) != scene.is_negated;
        let effects = stack.effects_if(is_met);
        if effects.is_empty() && !(is_met && trigger.hides_line()) {
            return false;
        }
        let found = &scene.selection;
        let work = work.saturating_add(found.work(&scene.event));
        if !self.wired.chain.admits(found.size(&scene.event)) || !self.wired.meter.admits_work(work)
        {
            return false;
        }
        self.light_up(&scene, &stack, looked.map(|looked| looked.selectors));
        self.wired.news.begin(!stack.is_in_order());
        self.set_going(&scene, &stack, effects);
        self.wired.news.end();
        true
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

    /// Whether the conditions of a stack are met. Each that is lights up.
    fn weigh(&mut self, stack: &Stack, scene: &Scene) -> bool {
        let mut met = Vec::new();
        for (id, setup) in &stack.conditions {
            if stack::condition(setup).is_some_and(|condition| self.is_met(condition, scene)) {
                self.flash(*id);
                met.push(*id);
            }
        }
        stack.is_met(&met)
    }

    /// Whether whoever did it is in the room.
    fn is_somebody_there(&self, event: &Event) -> bool {
        event.who.is_some_and(|who| self.unit_of(who).is_some())
    }

    /// Has effects go off: all of them, or as many as the extras leave, those that wait later.
    fn set_going(&mut self, scene: &Scene, stack: &Stack, effects: Vec<Laid>) {
        let mut effects = self.leave(stack, effects);
        let is_somebody_there = self.is_somebody_there(&scene.event);
        effects.retain(|(_, setup)| {
            let effect = stack::effect(setup);
            effect.is_some_and(|effect| is_somebody_there || !effect.deed.needs_somebody())
        });

        let delay_of = |(_, setup): &Laid| {
            let effect = stack::effect(setup);
            effect.map_or(0, |effect| effect.delay.pulses())
        };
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
                scene: scene.clone(),
                effects: ids,
                needs: stack.essentials(),
            };
            self.wired.plan(due, Job::Act(Box::new(late)));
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
            messages_last(&mut effects);
            return effects;
        };
        chosen
            .into_iter()
            .filter_map(|id| effects.iter().find(|(effect, _)| *effect == id).cloned())
            .collect()
    }

    /// Has effects go off that have waited for it. They have lit up already.
    pub(super) fn act_late(&mut self, scene: &Scene, effects: &[ItemId]) {
        let is_somebody_there = self.is_somebody_there(&scene.event);
        self.wired.news.begin(false);
        for &id in effects {
            let needs_somebody = self
                .wired
                .setup(id)
                .and_then(|setup| stack::effect(setup))
                .is_some_and(|effect| effect.deed.needs_somebody());
            if is_somebody_there || !needs_somebody {
                self.act(scene, id, false);
            }
        }
        self.wired.news.end();
    }

    /// Has an effect go off, unless it has just done so.
    fn act(&mut self, scene: &Scene, id: ItemId, lights_up: bool) {
        let Some(placed) = self.wired.boxes.get_mut(&id) else {
            return;
        };
        let setup = Arc::clone(&placed.setup);
        let Some(effect) = stack::effect(&setup) else {
            return;
        };
        let rest = match &effect.deed {
            Deed::Call { .. } | Deed::Signal { .. } => REST_AFTER_CALL,
            deed if deed.is_step() => REST_AFTER_STEP,
            _ => 0,
        };
        if !placed.memory.may_act(&self.wired.clock, rest) {
            return;
        }
        self.carry_out(scene, id, &effect.deed);
        if lights_up {
            self.flash(id);
        }
    }

    /// Has the stacks go off that lie where some furniture is, but for the one that calls them.
    pub(super) fn call(&mut self, scene: &Scene, caller: ItemId, picks: &Picks, is_negated: bool) {
        if scene.depth >= DEEPEST {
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
            .furni
            .sought()
            .map_or(FurniSource::Trigger, |_| FurniSource::Selector);
        let people = found
            .people
            .sought()
            .map_or(UserSource::Trigger, |_| UserSource::Selector);
        let furni = if furni == FurniSource::Trigger && scene.event.item.is_none() {
            Vec::new()
        } else {
            self.furniture_from(furni, [].into_iter(), scene)
        };
        let selection = Selection::passed_on(furni, self.people_for(people, scene));
        for trigger in triggers {
            if !self.wired.meter.admits_call() || !self.wired.meter.admits_work(CALL) {
                return;
            }
            let event = Event::new(scene.event.cause, scene.event.who).by_wired();
            let firing = self.wired.next_firing();
            self.go_off(Scene {
                is_called: true,
                is_negated,
                depth: scene.depth + 1,
                selection: selection.clone(),
                ..Scene::new(trigger, event, firing)
            });
        }
    }
}

/// Puts messages after what is toggled at the same time, so that they say what has come of it.
fn messages_last(effects: &mut Vec<Laid>) {
    let does = |laid: &Laid, what: fn(&Deed) -> bool| {
        stack::effect(&laid.1).is_some_and(|effect| what(&effect.deed))
    };
    let delay = |laid: &Laid| stack::effect(&laid.1).map(|effect| effect.delay);
    let is_toggled_with = |message: &Laid, other: &Laid| {
        does(other, |deed| matches!(deed, Deed::Toggle { .. })) && delay(other) == delay(message)
    };
    let mut slots = Vec::with_capacity(effects.len());
    for (index, laid) in effects.iter().enumerate() {
        let is_message = does(laid, |deed| matches!(deed, Deed::Say { .. }));
        let last = effects
            .iter()
            .rposition(|other| is_toggled_with(laid, other));
        let last = last.filter(|&last| is_message && last > index);
        slots.push(((last.unwrap_or(index), last.is_some()), laid.clone()));
    }
    slots.sort_by_key(|&(slot, _)| slot);
    *effects = slots.into_iter().map(|(_, laid)| laid).collect();
}
