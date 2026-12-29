//! What a label is written down as.

use polaris_game::furniture::wired::{BoxKind, Extra, ExtraKind, Label, Setup};
use serde::{Deserialize, Serialize};

use super::Source;

/// The text of one. Where it does not say who reads it, everybody does.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LabelText {
    text: Option<String>,
    color: i32,
    visibility: i32,
    always_open: bool,
}

/// Whether what a box is written down as has fields that go by other names in the text of others.
pub(super) const fn has_own_text(kind: BoxKind) -> bool {
    matches!(kind, BoxKind::Extra(ExtraKind::Label))
}

impl Source<'_> {
    pub(super) fn label(&self) -> Label {
        let Some(text) = self.sound_fields::<LabelText>() else {
            return Label::default();
        };
        let label = Label {
            text: Label::typed(&text.text.unwrap_or_default()),
            ..Label::default()
        };
        label.set(text.color, text.visibility, text.always_open)
    }
}

/// The text of one, or nothing if it is another box.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    let Setup::Extra(Extra::Label(label)) = setup else {
        return None;
    };
    Some(serde_json::to_string(&LabelText {
        text: Some(label.text.clone()),
        color: label.colour,
        visibility: label.readers(),
        always_open: label.stays_open,
    }))
}
