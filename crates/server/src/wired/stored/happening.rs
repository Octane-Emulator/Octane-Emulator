//! What triggers are written down as that wait for what people do, or what is done with them.

use polaris_game::furniture::wired::{
    BoxKind, ButtonChoice, GroupChange, Happening, HappeningKind, Setup, Tap, Trigger, TriggerKind,
};
use serde::{Deserialize, Serialize};

use super::film::FilmText;
use super::official::OfficialText;
use super::{Source, Text, window};

/// The text of one that waits for something in somebody's hand.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ItemText {
    hand_item_id: i32,
}

/// The text of one that waits for a dice.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct DiceText {
    required_value: i32,
}

/// The text of one that waits for a key.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct KeyText {
    key_code: i32,
}

/// The text of one that waits for a click on somebody.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct TapText {
    block_menu_open: bool,
    do_not_rotate: bool,
}

/// Whether what a box is written down as has fields of its own.
pub(super) const fn has_own_text(kind: BoxKind) -> bool {
    matches!(
        kind,
        BoxKind::Trigger(TriggerKind::Happens(kind))
            if !matches!(kind, HappeningKind::SaysOwnName | HappeningKind::ClicksTile)
    )
}

impl Source<'_> {
    pub(super) fn happening(&self, kind: HappeningKind) -> Happening {
        match kind {
            HappeningKind::DozesOff => Happening::DozesOff,
            HappeningKind::WakesUp => Happening::WakesUp,
            HappeningKind::BeginsDancing => Happening::BeginsDancing,
            HappeningKind::StopsDancing => Happening::StopsDancing,
            HappeningKind::RoomOpens => Happening::RoomOpens,
            HappeningKind::SkipsScene => Happening::SkipsScene,
            HappeningKind::EndsWindow => Happening::EndsWindow(self.ended_windows()),
            HappeningKind::AnswersWindow => Happening::AnswersWindow(self.answers()),
            HappeningKind::TakesItem => {
                let text: ItemText = self.own_fields().unwrap_or_default();
                Happening::TakesItem(text.hand_item_id.max(0))
            }
            HappeningKind::DiceRests => {
                let text: DiceText = self.own_fields().unwrap_or_default();
                Happening::DiceRests(text.required_value.max(0))
            }
            HappeningKind::PressesKey => {
                let text: KeyText = self.own_fields().unwrap_or_default();
                Happening::PressesKey(text.key_code.max(0))
            }
            HappeningKind::SaysOwnName => Happening::SaysOwnName(self.keyword()),
            HappeningKind::ClicksTile => Happening::ClicksTile(self.trigger_picks()),
            HappeningKind::ClicksSomebody => {
                let text: TapText = self.own_fields().unwrap_or_default();
                Happening::ClicksSomebody(Tap {
                    blocks_menu: text.block_menu_open,
                    keeps_still: text.do_not_rotate,
                })
            }
            HappeningKind::ChangesGroup => {
                let text: OfficialText = self.own_fields().unwrap_or_default();
                // What is no number of a group is that of none, and not that of the room.
                let typed = Some(&text.text).filter(|text| !text.trim().is_empty());
                Happening::ChangesGroup(GroupChange {
                    has_left: text.number(0, 0) == 1,
                    group: typed.map(|typed| GroupChange::typed(typed).unwrap_or_default()),
                })
            }
            HappeningKind::ChoosesButton => {
                let text: OfficialText = self.own_fields().unwrap_or_default();
                Happening::ChoosesButton(ButtonChoice {
                    is_for_people: text.number(0, 1) != 0,
                    button: text.text,
                })
            }
        }
    }
}

/// The text of such a trigger, or nothing if it is another.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    let Setup::Trigger(Trigger::Happens(happening)) = setup else {
        return None;
    };
    Some(match happening {
        // There is nothing to say of these.
        Happening::DozesOff
        | Happening::WakesUp
        | Happening::BeginsDancing
        | Happening::StopsDancing
        | Happening::RoomOpens => Ok(String::new()),
        Happening::SkipsScene => serde_json::to_string(&FilmText::plain()),
        Happening::EndsWindow(_) | Happening::AnswersWindow(_) => {
            return window::write_happening(happening);
        }
        Happening::TakesItem(item) => serde_json::to_string(&ItemText {
            hand_item_id: *item,
        }),
        Happening::DiceRests(number) => serde_json::to_string(&DiceText {
            required_value: *number,
        }),
        Happening::PressesKey(key) => serde_json::to_string(&KeyText { key_code: *key }),
        Happening::SaysOwnName(keyword) => serde_json::to_string(&Text::of_keyword(keyword)),
        Happening::ClicksTile(picks) => serde_json::to_string(&Text::with(picks)),
        Happening::ClicksSomebody(tap) => serde_json::to_string(&TapText {
            block_menu_open: tap.blocks_menu,
            do_not_rotate: tap.keeps_still,
        }),
        Happening::ChangesGroup(change) => serde_json::to_string(&OfficialText {
            int_params: vec![change.number()],
            text: change
                .group
                .map(|group| group.to_string())
                .unwrap_or_default(),
            ..OfficialText::default()
        }),
        Happening::ChoosesButton(choice) => serde_json::to_string(&OfficialText {
            int_params: vec![choice.is_for_people.into()],
            text: choice.button.clone(),
            ..OfficialText::default()
        }),
    })
}

#[cfg(test)]
mod tests {
    use polaris_game::Arrangement;
    use polaris_game::furniture::wired::{
        BoxKind, GroupChange, Happening, HappeningKind, Setup, Trigger, TriggerKind,
    };

    use super::super::{read, write};

    /// The group a box waits for that has this in the place of its number, and what is there once it is written down again.
    fn group(typed: &str) -> Option<(Option<i32>, bool)> {
        let kind = BoxKind::Trigger(TriggerKind::Happens(HappeningKind::ChangesGroup));
        let text = format!(r#"{{"intParams":[0],"text":"{typed}"}}"#);
        let setup = read(kind, &text, &Arrangement::default())?;
        let kept = write(&setup).contains(&format!(r#""text":"{typed}""#));
        let Setup::Trigger(Trigger::Happens(Happening::ChangesGroup(change))) = setup else {
            return None;
        };
        let GroupChange { group, .. } = change;
        Some((group, kept))
    }

    #[test]
    fn what_is_no_number_of_a_group_is_that_of_none() {
        assert_eq!(group(""), Some((None, true)), "that of the room");
        assert_eq!(group("12"), Some((Some(12), true)));
        // There is no group of the number zero.
        for typed in ["abc", "-3", "12a"] {
            assert_eq!(group(typed), Some((Some(0), false)), "{typed}");
        }
    }
}
