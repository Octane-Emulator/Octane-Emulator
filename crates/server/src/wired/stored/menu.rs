//! What boxes are written down as that are buttons in menus.

use polaris_game::furniture::wired::{
    BoxKind, Button, Extra, ExtraKind, Setup, UserSource, Variable,
};
use serde::{Deserialize, Serialize};

use super::Source;
use super::link::those_there;

/// The text of a button.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ButtonText {
    #[serde(deserialize_with = "those_there")]
    int_params: Vec<i32>,
    text: String,
    /// The variables its clauses are about. There is a place for each, be there one or not.
    variables: Vec<Option<String>>,
    #[serde(deserialize_with = "those_there")]
    user_sources: Vec<i32>,
}

/// Whether what a box is written down as has fields of its own.
pub(super) const fn has_own_text(kind: BoxKind) -> bool {
    matches!(kind, BoxKind::Extra(ExtraKind::Button))
}

impl Source<'_> {
    /// A button, which is as nobody has set it if it is none there can be.
    pub(super) fn button(&self) -> Button {
        let text: ButtonText = self.own_fields().unwrap_or_default();
        let mut button = Button::on_form(&text.text, &text.int_params);
        for (variable, token) in button.variables.iter_mut().zip(text.variables) {
            *variable = token.and_then(|token| Variable::stored(&token));
        }
        for (users, source) in button.users.iter_mut().zip(text.user_sources) {
            *users = UserSource::of(source).unwrap_or_default();
        }
        if button.check().is_ok() {
            button.settled()
        } else {
            Button::default()
        }
    }
}

/// The text of such a box, or nothing if it is another.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    let Setup::Extra(Extra::Button(button)) = setup else {
        return None;
    };
    let variables = button.variables.iter();
    let tokens = variables.map(|variable| {
        let token = variable.as_ref().map(ToString::to_string);
        Some(token.unwrap_or_default())
    });
    Some(serde_json::to_string(&ButtonText {
        int_params: button.numbers.to_vec(),
        text: button.text(),
        variables: tokens.collect(),
        user_sources: button.users.iter().map(|users| users.number()).collect(),
    }))
}
