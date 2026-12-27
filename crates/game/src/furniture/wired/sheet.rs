//! What somebody is shown of a box, and told when they have set it.
//!
//! The layouts are the reference implementation's, checked byte for byte against what it sends.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::form::Fault;
use super::kind::{BoxKind, EffectKind, Family};
use super::setup::{
    Aspects, Beat, Check, Deed, Extra, Flock, Matching, Physics, Quantifier, Setup, Snapshot,
    Trigger,
};
use super::source::{Picks, UserSource};
use super::variable::Variable;
use crate::furniture::{Arrangement, FloorItem, ItemId};

const REFUSED: Header = Header::new(156);
const TRIGGER: Header = Header::new(383);
const CONDITION: Header = Header::new(1108);
const SAVED: Header = Header::new(1155);
const EFFECT: Header = Header::new(1434);
const OPEN: Header = Header::new(1830);
const EXTRA: Header = Header::new(2168);

/// The number of the part of a form that lists what can be written in a message for something else
/// to be put in its place.
const PLACEHOLDERS: i32 = 7;

/// What stands in a message for what somebody has said.
const SAID: &str = "trigger_text";

/// The width of a speech bubble that is for the client to say.
const ANY_WIDTH: i32 = -1;

/// What a form has on it when it is opened.
#[derive(Debug, Default)]
struct Sheet {
    picks: Vec<ItemId>,
    second_picks: Vec<ItemId>,
    text: String,
    numbers: Vec<i32>,
    furni_sources: Vec<i32>,
    user_sources: Vec<i32>,
    variables: Vec<String>,
    delay: i32,
    quantifier: Quantifier,
}

/// The form of a box, filled in with what it is set to.
///
/// One that nobody has set yet starts with what is usual on such a form, which is not always what the
/// box does until somebody has. `hears` is whether a trigger that hears what people say lies with it.
///
/// # Errors
///
/// [`WriteError`] when a text on it is too long to send.
pub fn sheet(
    shown: &FloorItem,
    setup: &Setup,
    is_fresh: bool,
    hears: bool,
    arrangement: &Arrangement,
) -> Result<Packet, WriteError> {
    let kind = setup.kind();
    let traits = kind.traits();
    let mut sheet = Sheet::of(setup);
    if is_fresh {
        if !traits.numbers.is_empty() {
            sheet.numbers = traits.numbers.to_vec();
        }
        if !traits.furni.is_empty() {
            sheet.furni_sources = traits.furni.iter().map(|lot| lot.usual).collect();
        }
    }

    let header = match kind.family() {
        Family::Trigger => TRIGGER,
        Family::Effect => EFFECT,
        Family::Condition => CONDITION,
        Family::Extra => EXTRA,
    };
    let mut packet = PacketWriter::with_capacity(header, 160 + sheet.text.len());
    let on_the_wire = |id: &ItemId| {
        if traits.takes_walls() && arrangement.wall_item(*id).is_some() {
            id.get().wrapping_neg()
        } else {
            id.get()
        }
    };
    packet.write_i32(traits.picks);
    for picks in [&sheet.picks, &sheet.second_picks] {
        let ids: Vec<i32> = picks.iter().map(on_the_wire).collect();
        numbers(&mut packet, &ids);
    }
    packet.write_i32(shown.item.definition.sprite);
    packet.write_i32(shown.item.id.get());
    packet.write_string(&sheet.text)?;
    numbers(&mut packet, &sheet.numbers);
    packet.write_i32(length(sheet.variables.len()));
    for variable in &sheet.variables {
        packet.write_string(variable)?;
    }
    numbers(&mut packet, &sheet.furni_sources);
    numbers(&mut packet, &sheet.user_sources);
    packet.write_i32(traits.code);
    match kind.family() {
        Family::Effect => packet.write_i32(sheet.delay),
        Family::Condition => packet.write_i32(quantifier(sheet.quantifier)),
        Family::Trigger | Family::Extra => {}
    }
    // Whether the form shows everything there is from the start.
    packet.write_bool(false);
    choices(&mut packet, kind);
    if let BoxKind::Condition { is_negated, .. } = kind {
        packet.write_u8(traits.quantifier);
        packet.write_bool(is_negated && traits.quantifier != 0);
    }
    placeholders(&mut packet, kind, hears)?;
    numbers(&mut packet, traits.numbers);
    Packet::seal(packet)
}

/// A box has been set as somebody asked.
///
/// # Errors
///
/// None that can happen: the packet has no body.
pub fn saved() -> Result<Packet, WriteError> {
    Packet::seal(PacketWriter::with_capacity(SAVED, 0))
}

/// Whoever has put a box down is to ask what it is set to: they are about to set it.
///
/// # Errors
///
/// Never, in practice: it is one number.
pub fn open(id: ItemId) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(OPEN, 4);
    packet.write_i32(id.get());
    Packet::seal(packet)
}

/// A box has not been set, and why, or nothing if that is not told.
#[must_use]
pub fn refused(why: Fault) -> Option<Result<Packet, WriteError>> {
    let text = why.text()?;
    let mut packet = PacketWriter::with_capacity(REFUSED, text.len() + 6);
    Some(packet.write_string(&text).and_then(|()| {
        // What is to be put in its place in the text: nothing here has any.
        packet.write_i32(0);
        Packet::seal(packet)
    }))
}

/// The sources a box has its furniture from, by the client's numbers.
pub(super) fn furni_sources(setup: &Setup) -> Vec<i32> {
    Sheet::of(setup).furni_sources
}

/// The sources somebody can choose from on the form.
fn choices(packet: &mut PacketWriter, kind: BoxKind) {
    let traits = kind.traits();
    packet.write_i32(length(traits.furni.len()));
    for lot in traits.furni {
        numbers(packet, lot.allowed);
    }
    let people: Vec<_> = traits.people.into_iter().collect();
    packet.write_i32(length(people.len()));
    for lot in &people {
        numbers(packet, lot.allowed);
    }
    for lots in [traits.furni, &people] {
        let usual: Vec<i32> = lots.iter().map(|lot| lot.usual).collect();
        numbers(packet, &usual);
    }
    packet.write_bool(traits.offers_walls);
}

/// What can be written in a message for something else to be put in its place.
fn placeholders(packet: &mut PacketWriter, kind: BoxKind, hears: bool) -> Result<(), WriteError> {
    let is_message = matches!(
        kind,
        BoxKind::Effect(EffectKind::Say | EffectKind::SayOtherwise)
    );
    if !is_message {
        packet.write_i32(0);
        return Ok(());
    }
    packet.write_i32(1);
    packet.write_i32(PLACEHOLDERS);
    packet.write_i32(i32::from(hears));
    if hears {
        packet.write_string(SAID)?;
    }
    // Parts of what was said, which nothing here takes apart yet.
    packet.write_i32(0);
    Ok(())
}

impl Sheet {
    fn of(setup: &Setup) -> Self {
        match setup {
            Setup::Trigger(trigger) => Self::of_trigger(trigger),
            Setup::Effect(effect) => Self {
                delay: effect.delay.number(),
                ..Self::of_deed(&effect.deed)
            },
            Setup::Condition(condition) => Self::of_check(&condition.check, condition.is_negated),
            Setup::Extra(extra) => Self::of_extra(extra),
        }
    }

    fn with(picks: &Picks) -> Self {
        Self {
            picks: picks.items.clone(),
            furni_sources: vec![picks.source.number()],
            ..Self::default()
        }
    }

    fn and(self, numbers: &[i32]) -> Self {
        Self {
            numbers: numbers.to_vec(),
            ..self
        }
    }

    fn for_all(self, quantifier: Quantifier) -> Self {
        Self { quantifier, ..self }
    }

    fn about(self, users: UserSource) -> Self {
        Self {
            user_sources: vec![users.number()],
            ..self
        }
    }

    fn written(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            ..Self::default()
        }
    }

    fn of_trigger(trigger: &Trigger) -> Self {
        match trigger {
            Trigger::Says(keyword) => {
                let matching = match keyword.matching {
                    Matching::Contains => 0,
                    Matching::Whole => 1,
                    Matching::Anything => 2,
                };
                let ticks = [keyword.by_owner.into(), matching, keyword.is_hidden.into()];
                Self::written(&keyword.key).and(&ticks)
            }
            Trigger::WalksOn(picks) | Trigger::WalksOff(picks) | Trigger::Clicks(picks) => {
                Self::with(picks)
            }
            Trigger::Toggled(watch) | Trigger::Changed(watch) => Self {
                picks: watch.states.iter().map(|&(id, _)| id).collect(),
                furni_sources: vec![watch.source.number()],
                ..Self::default()
            }
            .and(&[watch.only_saved.into()]),
            Trigger::Every(beat, time) | Trigger::At(beat, time) => {
                Self::default().and(&[steps(*beat, *time)])
            }
            Trigger::Enters(name) | Trigger::Leaves(name) => Self::written(name),
            Trigger::Collides => Self::default(),
        }
    }

    fn of_deed(deed: &Deed) -> Self {
        match deed {
            Deed::Toggle { picks, backwards } => Self::with(picks).and(&[(*backwards).into()]),
            Deed::Shuffle(picks)
            | Deed::Call { picks, .. }
            | Deed::Chase(picks)
            | Deed::Flee(picks) => Self::with(picks),
            Deed::ResetTimers => Self::default(),
            Deed::Say { message, .. } => Self::written(&message.text).about(message.users).and(&[
                message.to_everybody.into(),
                message.bubble,
                message.width.map_or(ANY_WIDTH, i32::from),
            ]),
            Deed::Teleport {
                picks,
                users,
                is_fast,
            } => Self::with(picks).about(*users).and(&[(*is_fast).into()]),
            Deed::Kick { users, message } => Self::written(message).about(*users),
            Deed::Restore(snapshot) => Self::of_snapshot(snapshot),
            Deed::Move {
                picks,
                heading,
                turn,
            } => Self::with(picks).and(&[heading.0, turn.0]),
            Deed::Patrol(patrol) => Self {
                picks: patrol.courses.iter().map(|course| course.id).collect(),
                furni_sources: vec![patrol.source.number()],
                ..Self::default()
            }
            .and(&[
                patrol.start.rotation().into(),
                patrol.detour.number(),
                patrol.hits_people.into(),
            ]),
            Deed::Join { picks, side, gap } => Self::with(picks).and(&[*side, (*gap).into()]),
            Deed::Shift {
                picks,
                columns,
                rows,
            } => Self::with(picks).and(&[(*columns).into(), (*rows).into()]),
            Deed::Raise { picks, lift } => {
                Self::with(picks).and(&[lift.hundredths.into(), lift.way.number()])
            }
            Deed::MoveTogether(flock) => {
                let Flock {
                    picks,
                    to_people,
                    users,
                    beside,
                    columns,
                    rows,
                } = flock;
                Self {
                    furni_sources: vec![picks.source.number(), beside.number()],
                    ..Self::with(picks)
                }
                .about(*users)
                .and(&[(*to_people).into(), (*columns).into(), (*rows).into()])
            }
            Deed::StepTogether { picks, way } => Self::with(picks).and(&[way.rotation().into()]),
        }
    }

    fn of_snapshot(snapshot: &Snapshot) -> Self {
        let Aspects {
            state,
            rotation,
            position,
            altitude,
        } = snapshot.aspects;
        Self {
            picks: snapshot.looks.iter().map(|looks| looks.id).collect(),
            furni_sources: vec![snapshot.source.number()],
            ..Self::default()
        }
        .and(&[state, rotation, position, altitude].map(i32::from))
    }

    fn of_check(check: &Check, is_negated: bool) -> Self {
        match check {
            Check::Matches(snapshot) => Self::of_snapshot(snapshot).for_all(snapshot.quantifier),
            Check::Stands {
                picks,
                users,
                quantifier,
            } => Self::with(picks).about(*users).for_all(*quantifier),
            Check::Occupied { picks, quantifier } => {
                let is_ticked = (*quantifier == Quantifier::All) != is_negated;
                Self::with(picks).and(&[is_ticked.into()])
            }
            Check::Covered { picks, quantifier } => {
                Self::with(picks).and(&[(*quantifier == Quantifier::All).into()])
            }
            Check::Before(time) | Check::After(time) => {
                let time = i32::try_from(*time).unwrap_or(i32::MAX);
                Self::default().and(&[time.saturating_add(1)])
            }
            Check::Crowd { least, most, users } => Self::default()
                .about(*users)
                .and(&[(*least).into(), (*most).into()]),
            Check::Alike {
                picks,
                others,
                quantifier,
            } => Self {
                second_picks: others.items.clone(),
                furni_sources: vec![picks.source.number(), others.source.number()],
                ..Self::with(picks)
            }
            .for_all(*quantifier),
        }
    }

    fn of_extra(extra: &Extra) -> Self {
        match extra {
            Extra::Random { pick, skip } => {
                Self::default().and(&[i32::from(*skip), i32::from(*pick)])
            }
            Extra::Unseen | Extra::InOrder | Extra::Still => Self::default(),
            Extra::Pace(time) => Self::default().and(&[i32::from(*time)]),
            Extra::Carry { by_square, users } => {
                let users = users.number();
                Self {
                    user_sources: vec![users],
                    ..Self::default()
                }
                .and(&[(*by_square).into(), users])
            }
            Extra::Physics(physics) => {
                let Physics {
                    keeps_height,
                    through_furni,
                    through_people,
                    stopped_by,
                } = physics;
                Self {
                    furni_sources: vec![through_furni.reach.number(), stopped_by.reach.number()],
                    user_sources: vec![through_people.reach.number()],
                    ..Self::default()
                }
                .and(&[
                    (*keeps_height).into(),
                    through_furni.is_ticked.into(),
                    through_people.is_ticked.into(),
                    stopped_by.is_ticked.into(),
                ])
            }
            Extra::Curve(curve) => {
                let variable = curve.variable.as_ref().filter(|_| curve.is_variable);
                Self {
                    variables: Variable::list(&[variable.map(|named| (curve.holder, named))]),
                    ..Self::with(&curve.furni)
                }
                .about(curve.users)
                .and(&[
                    curve.is_variable.into(),
                    curve.strength.into(),
                    curve.holder.on_the_wire(),
                    curve.shape.number(),
                    curve.intensity.into(),
                ])
            }
            Extra::Throw(throw) => Self {
                picks: throw.items.clone(),
                variables: Variable::list(&throw.variables()),
                ..Self::default()
            }
            .and(throw.numbers()),
            Extra::OrEval {
                tally,
                value,
                picks,
            } => {
                // The client has one choice for the three that go with a number.
                let (choice, of_three) = match tally.number() {
                    number @ 0..4 => (number, 0),
                    number => (-1, number - 4),
                };
                Self::with(picks).and(&[choice, of_three, i32::from(*value)])
            }
            Extra::Limit { times, window } => {
                let steps = i32::try_from(window.div_euclid(500)).unwrap_or(i32::MAX);
                Self::default().and(&[i32::from(*times), steps])
            }
        }
    }
}

/// A time in the steps it is set in.
fn steps(beat: Beat, time: u32) -> i32 {
    i32::try_from(time.div_euclid(beat.step())).unwrap_or(i32::MAX)
}

const fn quantifier(quantifier: Quantifier) -> i32 {
    match quantifier {
        Quantifier::All => 0,
        Quantifier::Any => 1,
    }
}

fn numbers(packet: &mut PacketWriter, numbers: &[i32]) {
    packet.write_i32(length(numbers.len()));
    for &number in numbers {
        packet.write_i32(number);
    }
}

fn length(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}
