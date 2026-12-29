//! How the settings of a chest are written down.

use std::collections::VecDeque;

use polaris_game::furniture::chest::{
    Access, Alert, Alerts, Care, Entry, Inside, Lid, Lock, Preview, Size, Watch,
};
use serde::{Deserialize, Serialize};

/// What stands for keeping nothing.
const NOTHING: i32 = -1;

/// What there is room for in a chest nobody has said it of.
const USUAL_ROOM: i32 = 5_000;

/// The text of them.
#[derive(Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a switch of its own in the emulator's text"
)]
struct Text {
    name: Option<String>,
    description: Option<String>,
    access_open: bool,
    access_donate: bool,
    capacity_max: i32,
    appearance_state: i32,
    notify_full: bool,
    notify_donation: bool,
    notify_withdraw: bool,
    notify_empty: bool,
    notify_wired: bool,
    notify_mode: i32,
    locked: bool,
    auto_lock: bool,
    wired_enabled: bool,
    preview_mode: i32,
    preview_amount: i32,
    capacity: i32,
    log: Vec<Option<Line>>,
    next_furni_inventory_id: i32,
}

/// Something that was put in or taken out.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Line {
    #[serde(rename = "type")]
    kind: Option<String>,
    timestamp: i64,
    user_name: Option<String>,
    withdrawn: i32,
    deposited: i32,
}

impl Default for Text {
    fn default() -> Self {
        Self {
            name: None,
            description: None,
            access_open: true,
            access_donate: false,
            capacity_max: USUAL_ROOM,
            appearance_state: 0,
            notify_full: false,
            notify_donation: false,
            notify_withdraw: false,
            notify_empty: false,
            notify_wired: false,
            notify_mode: 0,
            locked: false,
            auto_lock: false,
            wired_enabled: false,
            preview_mode: 0,
            preview_amount: 1,
            capacity: 0,
            log: Vec::new(),
            next_furni_inventory_id: 1,
        }
    }
}

/// How a chest is set that this is written down of, and what became of it of late. One that cannot be read is as if nobody
/// had set it.
#[must_use]
pub fn read(text: &str) -> (Care, VecDeque<Entry>) {
    let text: Text = serde_json::from_str(text).unwrap_or_default();
    let most = if text.capacity_max > 0 {
        text.capacity_max
    } else {
        USUAL_ROOM
    };
    let keeps_at_most = match text.capacity {
        NOTHING => Some(0),
        capacity if capacity > 0 && capacity < most => Some(capacity),
        _ => None,
    };
    let care = Care {
        name: text.name.unwrap_or_default(),
        description: text.description.unwrap_or_default(),
        access: Access {
            everybody_looks: text.access_open,
            everybody_gives: text.access_donate,
        },
        lid: Lid::of(text.appearance_state).unwrap_or_default(),
        alerts: Alerts::new(
            [
                text.notify_full,
                text.notify_donation,
                text.notify_withdraw,
                text.notify_empty,
                text.notify_wired,
            ],
            Watch::of(text.notify_mode),
        ),
        lock: Lock {
            is_locked: text.locked,
            locks_itself: text.auto_lock,
        },
        answers_wired: text.wired_enabled,
        preview: Preview::of(text.preview_mode, text.preview_amount),
        keeps_at_most,
    };
    let lines = text.log.into_iter().flatten().map(|line| Entry {
        at: line.timestamp,
        name: line.user_name.unwrap_or_default(),
        amount: line.deposited.saturating_sub(line.withdrawn),
    });
    (care, lines.collect())
}

/// How that is written down of a chest of this size.
#[must_use]
pub fn write(size: Size, inside: &Inside) -> String {
    let care = &inside.care;
    let room = size.room(inside.level);
    let told = |alert| care.alerts.has(alert);
    let text = Text {
        name: Some(care.name.clone()),
        description: Some(care.description.clone()),
        access_open: care.access.everybody_looks,
        access_donate: care.access.everybody_gives,
        capacity_max: room,
        appearance_state: care.lid.number(),
        notify_full: told(Alert::Full),
        notify_donation: told(Alert::Given),
        notify_withdraw: told(Alert::Taken),
        notify_empty: told(Alert::Empty),
        notify_wired: told(Alert::ByWired),
        notify_mode: care.alerts.when.number(),
        locked: care.lock.is_locked,
        auto_lock: care.lock.locks_itself,
        wired_enabled: care.answers_wired,
        preview_mode: care.preview.which.number(),
        preview_amount: care.preview.count.into(),
        capacity: match care.keeps_at_most {
            Some(0) => NOTHING,
            Some(most) => most.min(room),
            None => room,
        },
        log: inside.history.iter().map(line).map(Some).collect(),
        next_furni_inventory_id: 1,
    };
    serde_json::to_string(&text).unwrap_or_else(|_| "{}".to_owned())
}

fn line(entry: &Entry) -> Line {
    let is_out = entry.amount < 0;
    Line {
        kind: Some(if is_out { "withdraw" } else { "deposit" }.to_owned()),
        timestamp: entry.at,
        user_name: Some(entry.name.clone()),
        withdrawn: entry.amount.min(0).saturating_neg(),
        deposited: entry.amount.max(0),
    }
}

#[cfg(test)]
mod tests {
    use polaris_game::furniture::chest::{
        Alert, Alerts, Entry, Inside, Keeps, Lid, Preview, Size, Watch,
    };

    use super::{read, write};

    const SIZE: Size = Size {
        keeps: Keeps::Coins,
        is_starter: false,
    };

    #[test]
    fn a_chest_is_set_as_it_was() {
        let mut inside = Inside {
            level: 2,
            ..Inside::default()
        };
        let care = &mut inside.care;
        care.name = "l'oro <3".to_owned();
        care.access.everybody_gives = true;
        care.lid = Lid::ByWired;
        care.alerts = Alerts::new([true, false, true, false, true], Watch::Never);
        care.lock.locks_itself = true;
        care.answers_wired = true;
        care.preview = Preview::of(4, 3);
        care.keeps_at_most = Some(700);
        for amount in [5, -3] {
            inside.history.push_front(Entry {
                at: 1_800_000_000_123,
                name: "Zoë".to_owned(),
                amount,
            });
        }
        let (care, history) = read(&write(SIZE, &inside));
        assert_eq!((care, history), (inside.care, inside.history));
    }

    #[test]
    fn what_is_left_out_is_as_usual() {
        let (care, history) = read(r#"{"name":null,"locked":true,"previewMode":99,"log":[null]}"#);
        assert!(care.access.everybody_looks && !care.access.everybody_gives);
        assert!(care.lock.is_locked && !care.answers_wired);
        assert!(!care.alerts.has(Alert::Full));
        assert_eq!((care.keeps_at_most, history.len()), (None, 0));
        assert_eq!(care.preview.which.number(), 7);
        assert_eq!(read("{broken").0, read("").0);
    }

    #[test]
    fn as_much_as_there_was_room_for_is_as_much_as_there_is() {
        for (capacity, most) in [
            (-1, Some(0)),
            (0, None),
            (5_000, None),
            (9_000, None),
            (40, Some(40)),
        ] {
            let text = format!(r#"{{"capacityMax":5000,"capacity":{capacity}}}"#);
            assert_eq!(read(&text).0.keeps_at_most, most, "{capacity}");
        }
    }
}
