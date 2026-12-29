//! What a chest looks like, and what clients are told of it wherever it is.

use std::fmt::Write;

use polaris_protocol::{PacketWriter, WriteError};

use super::care::{Alert, Lid};
use super::preview::shown;
use super::{Chest, Inside, Keeps};

/// What says that a state is made up of names and what each stands for.
const NAMED: i32 = 1;

/// How many names there are.
const NAMES: i32 = 22;

/// How open a chest is of coins that has any in it: from this up to two more.
const HARDLY_ANY: i64 = 2;
const HEAPED: i64 = 4;

/// Whether wired has opened a chest that is in this state.
pub(crate) fn is_opened(state: &str) -> bool {
    !matches!(state.trim(), "" | "0")
}

/// The number of the picture of a chest: whether it is open, and if it has coins in it, how full it is.
fn picture(chest: &Chest, inside: &Inside, state: &str) -> i64 {
    let is_open = match inside.care.lid {
        Lid::WhileLookedInto => inside.is_looked_into,
        Lid::Open => true,
        Lid::Shut => false,
        Lid::ByWired => is_opened(state),
    };
    match chest.size.keeps {
        _ if !is_open => 0,
        Keeps::Furniture => 1,
        Keeps::Coins if inside.coins <= 0 => 1,
        Keeps::Coins => {
            let coins = i64::from(inside.coins).saturating_sub(1);
            let capacity = i64::from(capacity(chest, inside).max(1));
            let thirds = coins.saturating_mul(3).div_euclid(capacity);
            thirds.saturating_add(HARDLY_ANY).min(HEAPED)
        }
    }
}

fn capacity(chest: &Chest, inside: &Inside) -> i32 {
    let room = chest.size.room(inside.level);
    inside
        .care
        .keeps_at_most
        .map_or(room, |most| most.min(room))
}

fn amount(chest: &Chest, inside: &Inside) -> i32 {
    match chest.size.keeps {
        Keeps::Coins => inside.coins,
        Keeps::Furniture => i32::try_from(inside.furniture.len()).unwrap_or(i32::MAX),
    }
}

/// What is seen in it from outside.
fn showcase(chest: &Chest, inside: &Inside) -> String {
    let mut all = String::new();
    for stowed in shown(&inside.furniture, inside.care.preview, chest.seeds) {
        if !all.is_empty() {
            all.push(';');
        }
        // Nothing can go wrong while something is written into a text.
        let _ = write!(all, "{},{}", stowed.is_wall, stowed.sprite);
        if stowed.is_wall && !stowed.poster.is_empty() && !stowed.poster.contains([',', ';']) {
            all.push(',');
            all.push_str(&stowed.poster);
        }
    }
    all
}

/// Everything about a chest in this state that everybody sees without looking into it. As long as it is the same nobody has
/// to be told.
pub(crate) fn appearance(chest: &Chest, state: &str) -> String {
    let inside = chest.inside();
    let picture = picture(chest, &inside, state);
    let (amount, showcase) = (amount(chest, &inside), showcase(chest, &inside));
    format!("{picture}|{amount}|{showcase}")
}

/// What clients are told of a chest in this state, before its number in a limited edition. This is the flag for one of
/// those, or nothing.
///
/// # Errors
///
/// [`WriteError`] when that is too long to send.
pub(crate) fn write_look(
    packet: &mut PacketWriter,
    chest: &Chest,
    state: &str,
    limited: i32,
) -> Result<(), WriteError> {
    let inside = chest.inside();
    let care = &inside.care;
    let flag = |is_so: bool| i32::from(is_so).to_string();
    let told = |alert| flag(care.alerts.has(alert));
    packet.write_i32(NAMED | limited);
    packet.write_i32(NAMES);
    for (name, value) in [
        ("state", picture(chest, &inside, state).to_string()),
        ("chest_name", care.name.clone()),
        ("chest_desc", care.description.clone()),
        ("locked", flag(care.lock.is_locked)),
        (
            "withdraw_owner_only",
            flag(!care.answers_wired && chest.is_for_its_owner),
        ),
        ("auto_lock", flag(care.lock.locks_itself)),
        ("capacity", capacity(chest, &inside).to_string()),
        ("contents_count", amount(chest, &inside).to_string()),
        ("capacity_level", inside.level.to_string()),
        ("everyone_can_open", flag(care.access.everybody_looks)),
        ("everyone_can_donate", flag(care.access.everybody_gives)),
        ("state_control_mode", care.lid.number().to_string()),
        ("notify_mode", care.alerts.when.number().to_string()),
        ("notification_chest_full", told(Alert::Full)),
        ("notification_donation", told(Alert::Given)),
        ("notification_someone_withdraws", told(Alert::Taken)),
        ("notification_chest_empty", told(Alert::Empty)),
        ("notification_wired_transaction", told(Alert::ByWired)),
        ("is_wired_enabled", flag(care.answers_wired)),
        ("preview_mode", care.preview.which.number().to_string()),
        ("preview_amount", care.preview.count.to_string()),
        ("visuals", showcase(chest, &inside)),
    ] {
        packet.write_string(name)?;
        packet.write_string(&value)?;
    }
    Ok(())
}
