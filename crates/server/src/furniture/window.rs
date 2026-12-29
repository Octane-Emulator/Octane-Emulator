//! What the windows of furniture are written down as.
//!
//! It is where wired boxes have what they are set to, but goes along with the furniture wherever it is taken. The text does
//! not say what sort of window it is, for the furniture does.

use polaris_game::furniture::window::{
    Body, Choice, Dialog, Keyboard, MOST_READ, Question, Window, WindowKind,
};
use serde::{Deserialize, Serialize};

/// The text of one. It has a place for whatever any sort can have in it, and what one has not is as in a new window.
#[derive(Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Text {
    window_group: Option<String>,
    title: Option<String>,
    body: Option<String>,
    primary_label: Option<String>,
    secondary_label: Option<String>,
    has_secondary: bool,
    keys: Option<Vec<i32>>,
    bind_wasd: bool,
    repeat_trigger: bool,
    identifier: Option<String>,
    options: Option<Vec<Option<Vec<Option<String>>>>>,
}

impl Default for Text {
    fn default() -> Self {
        Self {
            window_group: None,
            title: None,
            body: None,
            primary_label: None,
            secondary_label: None,
            has_secondary: false,
            keys: None,
            bind_wasd: true,
            repeat_trigger: true,
            identifier: None,
            options: None,
        }
    }
}

/// The window that a piece with one of some sort has by this text. Without any, or if nobody can read it, it is a new one.
#[must_use]
pub fn read(kind: WindowKind, text: &str) -> Window {
    if !text.trim_start().starts_with('{') {
        return Window::new(kind);
    }
    let Ok(text) = serde_json::from_str::<Text>(text) else {
        return Window::new(kind);
    };
    let body = match kind {
        WindowKind::Keyboard => {
            let new = Keyboard::default();
            let mut keys = text.keys.unwrap_or(new.keys);
            keys.truncate(MOST_READ);
            Body::Keyboard(Keyboard {
                keys,
                steers: text.bind_wasd,
                repeats: text.repeat_trigger,
            })
        }
        WindowKind::Question => {
            let options = text.options.into_iter().flatten().flatten();
            let options = options.take(MOST_READ).map(|option| {
                let mut parts = option.into_iter().map(Option::unwrap_or_default);
                Choice {
                    id: parts.next().unwrap_or_default(),
                    text: parts.next().unwrap_or_default(),
                }
            });
            let mut options: Vec<Choice> = options.collect();
            if options.is_empty() {
                options = Question::default().options;
            }
            Body::Question(Question {
                name: text.identifier.unwrap_or_default(),
                options,
            })
        }
        kind => {
            let has_second = match kind {
                WindowKind::Warning => text.has_secondary,
                kind => kind == WindowKind::Confirmation,
            };
            Body::Dialog(Dialog {
                kind,
                text: text.body.unwrap_or_default(),
                first: text.primary_label.unwrap_or_default(),
                second: has_second.then(|| text.secondary_label.unwrap_or_default()),
            })
        }
    };
    Window {
        group: text.window_group.unwrap_or_default(),
        title: text.title.unwrap_or_default(),
        body,
    }
}

/// The text of a window.
#[must_use]
pub fn write(window: &Window) -> String {
    let (new_keyboard, new_question) = (Keyboard::default(), Question::default());
    let (mut dialog, mut keyboard, mut question) = (None, &new_keyboard, &new_question);
    match &window.body {
        Body::Dialog(own) => dialog = Some(own),
        Body::Keyboard(own) => keyboard = own,
        Body::Question(own) => question = own,
    }
    let second = dialog.and_then(|dialog| dialog.second.as_ref());
    let options = question.options.iter();
    let options = options.map(|option| {
        let both = [&option.id, &option.text];
        Some(both.map(|part| Some(part.clone())).to_vec())
    });
    let text = Text {
        window_group: Some(window.group.clone()),
        title: Some(window.title.clone()),
        body: Some(dialog.map_or_else(String::new, |dialog| dialog.text.clone())),
        primary_label: Some(dialog.map_or_else(String::new, |dialog| dialog.first.clone())),
        secondary_label: Some(second.cloned().unwrap_or_default()),
        has_secondary: second.is_some(),
        keys: Some(keyboard.keys.clone()),
        bind_wasd: keyboard.steers,
        repeat_trigger: keyboard.repeats,
        identifier: Some(question.name.clone()),
        options: Some(options.collect()),
    };
    serde_json::to_string(&text).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use polaris_game::furniture::window::{Body, Window, WindowKind};

    use super::{read, write};

    #[test]
    fn a_window_that_nobody_can_read_is_a_new_one() {
        for text in ["", "[]", "{", r#"{"title":["a"]}"#] {
            let kind = WindowKind::Keyboard;
            assert_eq!(read(kind, text), Window::new(kind), "{text}");
        }
    }

    #[test]
    fn what_is_missing_is_as_in_a_new_one() {
        let window = read(WindowKind::Confirmation, r#"{"title":"Sure?"}"#);
        assert_eq!(window.title, "Sure?");
        assert!(matches!(window.body, Body::Dialog(dialog) if dialog.second.is_some()));
        let question = read(WindowKind::Question, r#"{"options":[null]}"#);
        assert_eq!(question, Window::new(WindowKind::Question));
    }

    #[test]
    fn a_new_window_is_written_in_full() {
        assert_eq!(
            write(&Window::new(WindowKind::Notification)),
            r#"{"windowGroup":"","title":"","body":"","primaryLabel":"","secondaryLabel":"","hasSecondary":false,"keys":[37,38,39,40,32],"bindWasd":true,"repeatTrigger":true,"identifier":"","options":[["",""]]}"#
        );
    }
}
