//! What boxes are written down as that are about the windows of a room.

use polaris_game::furniture::window::is_input;
use polaris_game::furniture::wired::{
    Answers, BoxKind, Check, CheckKind, Condition, Deed, EffectKind, Happening, Picks, Setup,
    Trigger, UserSource, WindowCheck, WindowDeed, windows_of,
};
use serde::{Deserialize, Serialize};

use super::variable::number_of;
use super::{Source, numbers, quantifier};

/// The text of such a box.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct WindowText {
    item_ids: Option<Vec<Option<i32>>>,
    user_source: Option<i32>,
    option: Option<i32>,
    quantifier: Option<i32>,
    delay: Option<i32>,
    inputs: Option<Vec<Option<String>>>,
}

impl WindowText {
    fn about(picks: &Picks) -> Self {
        Self {
            item_ids: Some(numbers(&picks.items).into_iter().map(Some).collect()),
            user_source: Some(0),
            option: Some(0),
            quantifier: Some(0),
            delay: Some(0),
            inputs: Some(Vec::new()),
        }
    }

    fn users(&self) -> UserSource {
        let source = self.user_source.and_then(UserSource::of);
        source.unwrap_or_default()
    }

    fn is_opted(&self) -> bool {
        self.option.is_some_and(|option| option != 0)
    }
}

/// Whether what a box is written down as has fields that go by other names in the text of others.
pub(super) const fn has_own_text(kind: BoxKind) -> bool {
    matches!(
        kind,
        BoxKind::Effect(EffectKind::Window { .. })
            | BoxKind::Condition {
                what: CheckKind::Windows,
                ..
            }
    )
}

impl Source<'_> {
    fn window_text(&self) -> WindowText {
        self.own_fields().unwrap_or_default()
    }

    fn windows(&self, text: &WindowText) -> Picks {
        let ids = text.item_ids.iter().flatten().flatten().copied();
        windows_of(self.present(ids))
    }

    pub(super) fn window_deed(&self, opens: bool) -> WindowDeed {
        let text = self.window_text();
        WindowDeed {
            opens,
            picks: self.windows(&text),
            users: text.users(),
            reaches_group: text.is_opted(),
        }
    }

    pub(super) fn window_check(&self) -> WindowCheck {
        let text = self.window_text();
        WindowCheck {
            picks: self.windows(&text),
            users: text.users(),
            by_group: text.is_opted(),
            quantifier: quantifier(text.quantifier == Some(1)),
        }
    }

    pub(super) fn ended_windows(&self) -> Picks {
        self.windows(&self.window_text())
    }

    /// What is no name of anything that can be done in a window is left out.
    pub(super) fn answers(&self) -> Answers {
        let text = self.window_text();
        let picks = self.windows(&text);
        let mut inputs: Vec<String> = Vec::new();
        for input in text.inputs.into_iter().flatten().flatten() {
            if is_input(&input) && inputs.len() < Answers::MOST && !inputs.contains(&input) {
                inputs.push(input);
            }
        }
        Answers { picks, inputs }
    }
}

/// The text of a trigger that waits for something in a window, or nothing if it is another.
pub(super) fn write_happening(happening: &Happening) -> Option<serde_json::Result<String>> {
    let text = match happening {
        Happening::EndsWindow(picks) => WindowText::about(picks),
        Happening::AnswersWindow(answers) => WindowText {
            inputs: Some(answers.inputs.iter().cloned().map(Some).collect()),
            ..WindowText::about(&answers.picks)
        },
        _ => return None,
    };
    Some(serde_json::to_string(&text))
}

/// The text of such a box, or nothing if it is another.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    let text = match setup {
        Setup::Trigger(Trigger::Happens(happening)) => return write_happening(happening),
        Setup::Effect(effect) => match &effect.deed {
            Deed::Window(deed) => WindowText {
                user_source: Some(deed.users.number()),
                option: Some(deed.reaches_group.into()),
                delay: Some(effect.delay.number()),
                ..WindowText::about(&deed.picks)
            },
            _ => return None,
        },
        Setup::Condition(Condition {
            check: Check::Windows(check),
            ..
        }) => WindowText {
            user_source: Some(check.users.number()),
            option: Some(check.by_group.into()),
            quantifier: Some(number_of(check.quantifier)),
            ..WindowText::about(&check.picks)
        },
        _ => return None,
    };
    Some(serde_json::to_string(&text))
}
