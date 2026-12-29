//! The order the effects of a stack go off in, where it is not the one they lie in.
//!
//! Some make sense only once others have been: a message says what has come of a number, so it waits for the
//! effect that changes it, however low it lies. Only effects that wait for the same time are put in another
//! order, and none at all in a stack that is to go off as it lies.

use super::stack::{self, Laid};
use crate::furniture::wired::{Approach, ClockShift, Deed, Delay, Directive, Play, ShotKind};
use crate::room::chance::Chance;

/// Effects that go off after others.
struct Rule {
    waits: fn(&Deed) -> bool,
    waits_for: fn(&Deed) -> bool,
}

/// What goes off after what. What one of these puts in order another may put out of it, so they are gone
/// through until all of them hold.
const RULES: [Rule; 8] = [
    Rule {
        waits: |deed| matches!(deed, Deed::Restore(_)),
        waits_for: |deed| matches!(deed, Deed::Toggle { .. } | Deed::Shift { .. }),
    },
    Rule {
        waits: |deed| matches!(deed, Deed::Say { .. }) || is_alert(deed),
        waits_for: |deed| writes(deed) || matches!(deed, Deed::Take(_) | Deed::Toggle { .. }),
    },
    Rule {
        waits: |deed| {
            matches!(
                deed,
                Deed::Play(Play::Reward { .. } | Play::RewardTeam { .. })
            )
        },
        waits_for: |deed| matches!(deed, Deed::Play(Play::OrderClock { .. })),
    },
    Rule {
        waits: |deed| shifts(deed) == Some(ClockShift::To),
        waits_for: |deed| matches!(shifts(deed), Some(ClockShift::More | ClockShift::Less)),
    },
    Rule {
        waits: |deed| shifts(deed) == Some(ClockShift::Less),
        waits_for: |deed| shifts(deed) == Some(ClockShift::More),
    },
    Rule {
        waits: |deed| matches!(deed, Deed::Take(_)),
        waits_for: |deed| matches!(deed, Deed::Give { .. }),
    },
    Rule {
        waits: writes,
        waits_for: |deed| moves(deed) || matches!(deed, Deed::PutOn { .. } | Deed::Bring { .. }),
    },
    Rule {
        waits: |deed| matches!(deed, Deed::PutOn { .. }),
        waits_for: moves,
    },
];

fn is_alert(deed: &Deed) -> bool {
    matches!(deed, Deed::Direct(directive) if matches!(**directive, Directive::Alert(_)))
}

const fn shifts(deed: &Deed) -> Option<ClockShift> {
    match deed {
        Deed::Play(Play::ShiftClock { shift, .. }) => Some(*shift),
        _ => None,
    }
}

/// The place of an effect among those that are about the view of people. They go off after all others: first it is taken hold
/// of, for the others need that, and whoever is shown around walks once everything is where it is to be.
fn place(deed: &Deed) -> Option<u8> {
    match deed {
        Deed::Film(film) => Some(match film.shot.kind() {
            ShotKind::Take => 0,
            ShotKind::Shake => 1,
            ShotKind::Move | ShotKind::Follow => 2,
            ShotKind::Zoom => 3,
            ShotKind::Tint => 4,
            ShotKind::GiveBack => 5,
            ShotKind::Darken => 6,
            ShotKind::Speak => 7,
            ShotKind::Silence => 8,
        }),
        Deed::Approach(approach) if matches!(**approach, Approach::People { .. }) => Some(9),
        _ => None,
    }
}

/// Puts those about the view of people behind all others. Of two that go to the same place, chance says which has the last
/// word.
fn put_shots_last(together: &mut Vec<Laid>, chance: &mut Chance) {
    let place_of = |(_, setup): &Laid| stack::effect(setup).and_then(|effect| place(&effect.deed));
    let laid = std::mem::take(together).into_iter();
    let (mut shots, others): (Vec<Laid>, Vec<Laid>) =
        laid.partition(|laid| place_of(laid).is_some());
    chance.shuffle(&mut shots);
    shots.sort_by_key(place_of);
    together.extend(others.into_iter().chain(shots));
}

const fn writes(deed: &Deed) -> bool {
    matches!(deed, Deed::Give { .. } | Deed::Change { .. })
}

const fn moves(deed: &Deed) -> bool {
    matches!(deed, Deed::Toggle { .. } | Deed::Move { .. })
}

/// Puts effects in the order they go off in.
pub(super) fn arrange(effects: &mut [Laid], chance: &mut Chance) {
    let mut delays: Vec<Delay> = Vec::new();
    for delay in effects.iter().filter_map(delay_of) {
        if !delays.contains(&delay) {
            delays.push(delay);
        }
    }
    for delay in delays {
        let is_due = |laid: &Laid| delay_of(laid) == Some(delay);
        let mut together: Vec<Laid> = effects
            .iter()
            .filter(|laid| is_due(laid))
            .cloned()
            .collect();
        settle(&mut together);
        put_shots_last(&mut together, chance);
        let places = effects.iter_mut().filter(|laid| is_due(laid));
        for (place, laid) in places.zip(together) {
            *place = laid;
        }
    }
}

fn delay_of((_, setup): &Laid) -> Option<Delay> {
    stack::effect(setup).map(|effect| effect.delay)
}

/// Puts effects in order that go off at the same time.
fn settle(together: &mut Vec<Laid>) {
    for _ in 0..together.len() {
        let mut has_moved = false;
        for rule in &RULES {
            has_moved |= rule.apply(together);
        }
        if !has_moved {
            return;
        }
    }
}

impl Rule {
    /// Has the effects that lie before one they wait for come right after the last of those, and says whether
    /// there were any.
    fn apply(&self, together: &mut Vec<Laid>) -> bool {
        let is = |laid: &Laid, what: fn(&Deed) -> bool| {
            stack::effect(&laid.1).is_some_and(|effect| what(&effect.deed))
        };
        let last = together.iter().rposition(|laid| is(laid, self.waits_for));
        let Some(last) = last else {
            return false;
        };
        let after = together.split_off(last + 1);
        let (late, before): (Vec<Laid>, Vec<Laid>) = std::mem::take(together)
            .into_iter()
            .partition(|laid| is(laid, self.waits));
        let has_moved = !late.is_empty();
        together.extend(before.into_iter().chain(late).chain(after));
        has_moved
    }
}
