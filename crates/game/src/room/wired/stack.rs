//! The boxes that lie on one square and work together.

use std::sync::Arc;

use super::Wired;
use super::event::Event;
use super::selection::Selection;
use super::variables::scopes::ScopeId;
use crate::floor::Position;
use crate::furniture::wired::{
    Condition, Curve, Effect, Extra, Family, Physics, Reach, Setup, Shape, Tally, Throw, Trigger,
    UserSource,
};
use crate::furniture::{Arrangement, ItemId};

/// A box in a stack, and what it is set to.
pub(super) type Laid = (ItemId, Arc<Setup>);

/// What goes on when a trigger has gone off.
#[derive(Debug, Clone)]
pub(super) struct Scene {
    /// The trigger.
    pub(super) trigger: ItemId,
    /// What set it off.
    pub(super) event: Event,
    /// Whether another stack has called this one, and nothing set the trigger off.
    pub(super) is_called: bool,
    /// Whether the caller wants it to do what it does when its conditions are not met, if they are.
    pub(super) is_negated: bool,
    /// How many stacks have called one another before it.
    pub(super) depth: u32,
    /// Which time it is that a stack goes off. No other has the same number.
    pub(super) firing: u64,
    /// What the selectors beside it have found.
    pub(super) selection: Selection,
    /// Whether they are still looking.
    pub(super) is_selecting: bool,
    /// The variables it has with it. Those of what had it go off, until it does.
    pub(super) scope: Option<ScopeId>,
}

impl Scene {
    /// A trigger that something has set off by itself.
    pub(super) fn new(trigger: ItemId, event: Event, firing: u64) -> Self {
        let depth = event.signal.as_ref().map_or(0, |signal| signal.depth);
        Self {
            trigger,
            scope: event.scope,
            event,
            is_called: false,
            is_negated: false,
            depth,
            firing,
            selection: Selection::default(),
            is_selecting: false,
        }
    }

    /// The same for effects that wait. By the time they go off it is forgotten what a signal had with it, and
    /// only whoever it was about is left, and which Link something came out of, but for a message and variables.
    /// What selectors have found is not.
    pub(super) fn put_off(&self) -> Self {
        let mut scene = self.clone();
        scene.event.arrival = None;
        if let Some(carried) = &mut scene.event.signal {
            Arc::make_mut(carried).lose_all();
        }
        scene
    }
}

/// The selectors, the conditions, the effects and the extras on one square, from the floor up. What makes a
/// variable goes for an extra that says nothing.
#[derive(Debug, Default)]
pub(super) struct Stack {
    pub(super) selectors: Vec<Laid>,
    pub(super) conditions: Vec<Laid>,
    pub(super) effects: Vec<Laid>,
    pub(super) extras: Vec<Laid>,
}

impl Stack {
    /// What lies on a square.
    pub(super) fn at(position: Position, arrangement: &Arrangement, wired: &Wired) -> Self {
        let mut laid: Vec<_> = arrangement
            .at(position)
            .filter_map(|item| Some((item, wired.setup(item.item.id)?)))
            .collect();
        // Two at the same height stay in the order of their numbers.
        laid.sort_by(|(one, _), (other, _)| one.z.total_cmp(&other.z));

        let mut stack = Self::default();
        for (item, setup) in laid {
            let boxes = match setup.kind().family() {
                Family::Trigger => continue,
                Family::Selector => &mut stack.selectors,
                Family::Condition => &mut stack.conditions,
                Family::Effect => &mut stack.effects,
                Family::Extra | Family::Maker => &mut stack.extras,
            };
            boxes.push((item.item.id, Arc::clone(setup)));
        }
        stack
    }

    /// Whether it does anything, if only to find something.
    pub(super) fn acts(&self) -> bool {
        !(self.effects.is_empty() && self.selectors.is_empty())
    }

    /// The boxes an effect needs that waits: if one of them is gone by then it does nothing.
    pub(super) fn essentials(&self) -> Vec<ItemId> {
        let boxes = self.conditions.iter().chain(&self.effects);
        boxes.chain(&self.selectors).map(|&(id, _)| id).collect()
    }

    /// How much work it is, but for what the selectors find, if it goes off this deep in the middle of other things.
    pub(super) fn work(&self, depth: u32) -> u32 {
        let effects = self.effects.iter().filter_map(|(_, setup)| effect(setup));
        let effects: u32 = effects
            .map(|effect| if effect.delay.is_some() { 7 } else { 3 })
            .sum();
        let many = |boxes: &[Laid]| u32::try_from(boxes.len()).unwrap_or(u32::MAX);
        effects
            .saturating_add(many(&self.conditions))
            .saturating_add(many(&self.selectors).saturating_mul(2))
            .saturating_add(1 + depth * 2)
    }

    /// How many conditions it has, how many effects, how many selectors, and how many of its effects wait.
    pub(super) fn sizes(&self) -> [usize; 4] {
        let effects = self.effects.iter().filter_map(|(_, setup)| effect(setup));
        let waiting = effects.filter(|effect| effect.delay.is_some()).count();
        let (effects, selectors) = (self.effects.len(), self.selectors.len());
        [self.conditions.len(), effects, selectors, waiting]
    }

    /// The first extra that `what` finds something in, and that.
    fn extra<T>(&self, what: impl Fn(&Extra) -> Option<T>) -> Option<(ItemId, T)> {
        self.extras.iter().find_map(|(id, setup)| match &**setup {
            Setup::Extra(extra) => Some((*id, what(extra)?)),
            _ => None,
        })
    }

    /// How often it may go off, if there is an end to it, and the extra that says so.
    pub(super) fn limit(&self) -> Option<(ItemId, (u8, u32))> {
        self.extra(|extra| match *extra {
            Extra::Limit { times, window } => Some((times, window)),
            _ => None,
        })
    }

    /// Whether the effects go off one after the other as they lie.
    pub(super) fn is_in_order(&self) -> bool {
        self.extra(|extra| matches!(extra, Extra::InOrder).then_some(()))
            .is_some()
    }

    /// How many of the effects chance is to pick, how long each is passed over then, and the extra that
    /// says so.
    pub(super) fn draw(&self) -> Option<(ItemId, (u8, u8))> {
        self.extra(|extra| match *extra {
            Extra::Random { pick, skip } => Some((pick, skip)),
            _ => None,
        })
    }

    /// Whether furniture that is moved is put down where it goes.
    pub(super) fn is_still(&self) -> bool {
        self.extra(|extra| matches!(extra, Extra::Still).then_some(()))
            .is_some()
    }

    /// How many thousandths of a second it takes furniture to slide somewhere, if an extra says so.
    pub(super) fn pace(&self) -> Option<u16> {
        let pace = self.extra(|extra| match *extra {
            Extra::Pace(pace) => Some(pace),
            _ => None,
        });
        pace.map(|(_, pace)| pace)
    }

    /// Who goes along with furniture that is moved, if an extra says so, and whether that is anybody on its
    /// squares.
    pub(super) fn carries(&self) -> Option<(bool, Reach<UserSource>)> {
        let carries = self.extra(|extra| match *extra {
            Extra::Carry { by_square, users } => Some((by_square, users)),
            _ => None,
        });
        carries.map(|(_, carries)| carries)
    }

    /// What furniture that is moved goes through, and what stops it, if an extra says so.
    pub(super) fn physics(&self) -> Option<Physics> {
        let physics = self.extra(|extra| match *extra {
            Extra::Physics(physics) => Some(physics),
            _ => None,
        });
        physics.map(|(_, physics)| physics)
    }

    /// Whether an extra says along which curve furniture moves, be it the usual one.
    pub(super) fn is_curved(&self) -> bool {
        self.extra(|extra| matches!(extra, Extra::Curve(_)).then_some(()))
            .is_some()
    }

    /// Whether the first extra that says so has things go along another curve than the usual one.
    pub(super) fn begins_curved(&self) -> bool {
        let first = self.extra(|extra| match extra {
            Extra::Curve(curve) => Some(curve.shape),
            _ => None,
        });
        first.is_some_and(|(_, shape)| shape != Shape::Straight)
    }

    /// The curve furniture moves along, if it does not go as usual, and the extra that says so.
    pub(super) fn curve(&self) -> Option<(ItemId, Curve)> {
        self.extra(|extra| match extra {
            Extra::Curve(curve) if curve.shape != Shape::Straight => Some(curve.clone()),
            _ => None,
        })
    }

    /// How furniture is thrown, by each extra that says so.
    pub(super) fn throws(&self) -> impl Iterator<Item = (ItemId, &Throw)> {
        self.extras.iter().filter_map(|(id, setup)| match &**setup {
            Setup::Extra(Extra::Throw(throw)) => Some((*id, throw)),
            _ => None,
        })
    }

    /// The extra that has the effects go off one at a time, if there is one.
    pub(super) fn turns(&self) -> Option<ItemId> {
        self.extra(|extra| matches!(extra, Extra::Unseen).then_some(()))
            .map(|(id, ())| id)
    }

    /// Whether the conditions are met, those with these numbers being.
    ///
    /// All have to be, unless an extra says otherwise. It may do so of some, and then all of the others
    /// still have to be.
    pub(super) fn is_met(&self, met: &[ItemId]) -> bool {
        let rule = self.extra(|extra| match extra {
            Extra::OrEval {
                tally,
                value,
                picks,
            } => Some((*tally, *value, picks.items.clone())),
            _ => None,
        });
        let (tally, value, picks) = rule.map_or((Tally::All, 1, Vec::new()), |(_, rule)| rule);
        let (counted, others): (Vec<ItemId>, Vec<ItemId>) = self
            .conditions
            .iter()
            .map(|&(id, _)| id)
            .partition(|id| picks.is_empty() || picks.contains(id));
        let how_many = |of: &[ItemId]| of.iter().filter(|id| met.contains(id)).count();
        others.iter().all(|id| met.contains(id))
            && tally.is_met(how_many(&counted), counted.len(), value)
    }

    /// The effects that go off when the conditions are met, or those that do when they are not. Without
    /// any conditions there is nothing not to be met.
    pub(super) fn effects_if(&self, is_met: bool) -> Vec<Laid> {
        let goes_off =
            |setup: &Setup| effect(setup).is_some_and(|effect| effect.deed.is_negative() != is_met);
        if !is_met && self.conditions.is_empty() {
            return Vec::new();
        }
        let effects = self.effects.iter().filter(|(_, setup)| goes_off(setup));
        effects.cloned().collect()
    }
}

/// What a trigger waits for.
pub(super) fn trigger(setup: &Setup) -> Option<&Trigger> {
    match setup {
        Setup::Trigger(trigger) => Some(trigger),
        _ => None,
    }
}

/// What a condition looks at.
pub(super) fn condition(setup: &Setup) -> Option<&Condition> {
    match setup {
        Setup::Condition(condition) => Some(condition),
        _ => None,
    }
}

/// What an effect does.
pub(super) fn effect(setup: &Setup) -> Option<&Effect> {
    match setup {
        Setup::Effect(effect) => Some(effect),
        _ => None,
    }
}
