//! What there is to know of what set a stack off.

use super::setting::HABBICON;
use crate::furniture::wired::contract::Outcome;
use crate::furniture::wired::{Origins, Variable};
use crate::room::wired::event::{Cause, Event};
use crate::room::wired::stack::Scene;

/// What stands for how something was said if nothing was.
const UNSAID: i32 = -1;

/// The habbicon that set a stack off.
const HABBICON_SHOWN: &str = "@event.habbicon";

/// The number of something about what set a stack off.
pub(super) fn fact_of_occasion(name: &str, scene: &Scene) -> Option<i64> {
    let count = |many: usize| i64::try_from(many).unwrap_or(i64::MAX);
    let event = &scene.event;
    let signal = event.signal.as_deref();
    let sent = signal.map(|signal| signal.sent).unwrap_or_default();
    let (furni, people) = scene.selection.counts(event, scene.is_selecting);
    if let Some(name) = name.strip_prefix("@event.variable_update.") {
        return fact_of_change(name, scene);
    }
    if let Some(name) = name.strip_prefix("@event.transaction_") {
        return fact_of_outcome(name, event.outcome?).map(i64::from);
    }
    if name.starts_with("@array.") {
        return event.varied.as_ref()?.table.as_ref()?.fact(name);
    }
    if name == HABBICON_SHOWN {
        return habbicon_shown(event);
    }
    Some(match name {
        "@selector_furni_count" => count(furni),
        "@selector_user_count" => count(people),
        "@signal_furni_count" => count(sent.0),
        "@signal_user_count" => count(sent.1),
        "@antenna_id" => {
            let antenna = event.item.filter(|_| event.cause == Cause::Signalled);
            antenna.map_or(0, |id| id.get().into())
        }
        "@chat_type" => event.speech.map_or(UNSAID, |(voice, _)| voice).into(),
        "@chat_style" => event.speech.map_or(UNSAID, |(_, bubble)| bubble).into(),
        "@event.link.source_room_id" => event
            .arrival
            .as_ref()
            .map_or(0, |arrival| arrival.from)
            .into(),
        _ => return None,
    })
}

/// The habbicon somebody holds up now, if it is that what set the stack off.
fn habbicon_shown(event: &Event) -> Option<i64> {
    let varied = event.varied.as_ref()?;
    let is_habbicon = matches!(&varied.variable, Variable::BuiltIn(name) if name == HABBICON);
    let icon = varied.numbers.1;
    (is_habbicon && icon > 0).then_some(icon.into())
}

/// The number of something about what has come of a deal.
fn fact_of_outcome(name: &str, outcome: Outcome) -> Option<i32> {
    match (name, outcome) {
        ("failed.reason", Outcome::Failed(why)) => Some(why.number()),
        ("complete.multiplier", Outcome::Done(totals)) => Some(totals.times),
        ("complete.deposit.furni_count", Outcome::Done(totals)) => Some(totals.furniture_in),
        ("complete.deposit.coins_count", Outcome::Done(totals)) => Some(totals.coins_in),
        ("complete.withdrawal.furni_count", Outcome::Done(totals)) => Some(totals.furniture_out),
        ("complete.withdrawal.coins_count", Outcome::Done(totals)) => Some(totals.coins_out),
        _ => None,
    }
}

/// The number of something about a variable that has changed.
fn fact_of_change(name: &str, scene: &Scene) -> Option<i64> {
    const CREATED: i64 = 0;
    const CHANGED: i64 = 1;
    const DELETED: i64 = 2;
    let varied = scene.event.varied.as_ref();
    let varied = varied.filter(|varied| varied.table.is_none())?;
    let (old, new) = varied.numbers;
    Some(match name {
        "box_id" => scene.trigger.shown().into(),
        "change_type" if varied.is_new() => CREATED,
        "change_type" if varied.is_lost() => DELETED,
        "change_type" => CHANGED,
        "old_value" => old.into(),
        "new_value" => new.into(),
        "difference" => i64::from(new) - i64::from(old),
        "change_origin" => Origins::named(varied.origin),
        _ => return None,
    })
}
