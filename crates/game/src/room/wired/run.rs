//! Stacks going off, and calling one another.

use std::sync::Arc;

use super::Job;
use super::event::{Event, Who};
use super::meter::CALL;
use super::stack::{self, Laid, Scene, Stack};
use crate::furniture::wired::{Deed, FurniSource, Picks, Trigger, UserSource};
use crate::furniture::{ItemId, Nature};
use crate::room::Room;
use crate::room::visitor::Client;

/// How many stacks may call one another in a row.
const DEEPEST: u32 = 10;

/// How many squares one effect calls the stacks of, and how many stacks.
const CALLED_AT_ONCE: usize = 20;

/// How many pulses an effect rests after it has called stacks.
const REST_AFTER_CALL: u64 = 5;

/// How many it rests after it has had furniture take a step.
const REST_AFTER_STEP: u64 = 10;

impl<C: Client> Room<C> {
    /// Has the stack of a trigger go off that has got what it waits for, or that another has called. Says
    /// whether it did.
    pub(super) fn go_off(&mut self, scene: &Scene) -> bool {
        if !self.wired.chain.admits() {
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
        let by_time = matches!(trigger, Trigger::Every(..) | Trigger::At(..));
        if !scene.is_called && !by_time && !self.is_somebody_there(&scene.event) {
            return false;
        }
        let stack = Stack::at(lies.position, arrangement, &self.wired);
        if stack.effects.is_empty() && !trigger.hides_line() {
            return false;
        }
        if !scene.is_called {
            self.flash(scene.trigger);
        }
        if !self.may_run(&stack) {
            return false;
        }

        let is_met = self.weigh(&stack, scene) != scene.is_negated;
        let effects = stack.effects_if(is_met);
        if effects.is_empty() && !(is_met && trigger.hides_line()) {
            return false;
        }
        if !self.wired.meter.admits_work(stack.work(scene.depth)) {
            return false;
        }
        let now = self.wired.clock.now();
        if let Some((limit, _)) = stack.limit()
            && let Some(memory) = self.wired.memory(limit)
        {
            memory.run(now);
        }
        for (extra, _) in &stack.extras {
            self.flash(*extra);
        }
        self.wired.news.begin(!stack.is_in_order());
        self.set_going(scene, &stack, effects);
        self.wired.news.end();
        true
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
            self.wired.plan(due, Job::Act(Box::new(scene.clone()), ids));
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
            Deed::Call { .. } => REST_AFTER_CALL,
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

        for trigger in triggers {
            if !self.wired.meter.admits_call() || !self.wired.meter.admits_work(CALL) {
                return;
            }
            let event = Event::new(scene.event.cause, scene.event.who).by_wired();
            let firing = self.wired.next_firing();
            self.go_off(&Scene {
                trigger,
                event,
                is_called: true,
                is_negated,
                depth: scene.depth + 1,
                firing,
            });
        }
    }

    /// The furniture a box is about, as far as it is in the room.
    pub(super) fn furniture_for(&self, picks: &Picks, scene: &Scene) -> Vec<ItemId> {
        self.furniture_from(picks.source, picks.items.iter().copied(), scene)
    }

    /// The furniture from some source, these being the pieces that were picked.
    pub(super) fn furniture_from(
        &self,
        source: FurniSource,
        picked: impl Iterator<Item = ItemId>,
        scene: &Scene,
    ) -> Vec<ItemId> {
        let is_here = |id: &ItemId| self.ground.arrangement.item(*id).is_some();
        match source {
            FurniSource::Trigger | FurniSource::SecondPicks => {
                let source = scene.event.item.unwrap_or(scene.trigger);
                Some(source).into_iter().filter(is_here).collect()
            }
            FurniSource::Picked => picked.filter(is_here).collect(),
            FurniSource::Selector | FurniSource::Signal => Vec::new(),
        }
    }

    /// The people a box is about, as far as they are in the room.
    pub(super) fn people_for(&self, users: UserSource, scene: &Scene) -> Vec<Who> {
        let who = scene.event.who;
        who.into_iter()
            .filter(|_| users == UserSource::Trigger)
            .filter(|&who| self.unit_of(who).is_some())
            .collect()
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
