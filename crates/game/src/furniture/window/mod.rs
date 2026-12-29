//! Windows that furniture has, for wired to open them in the clients of people.
//!
//! A piece has one [`Window`]: a [dialog](Dialog) with a button or two, a [keyboard](Keyboard) that lets people know which
//! keys do something, or a [question](Question) in the middle of a scene. Whoever may set boxes says what is in it, with a
//! [form](Order) that is [checked](Order::flaw) first. The window belongs to the piece and goes wherever that goes.
//!
//! What can be done in a window has a name each, which is what a trigger waits for.

mod form;
mod packet;

pub use form::{Flaw, Order};
pub(crate) use packet::{answered, closed, kept, open_form, shown};

use std::collections::BTreeSet;

/// How many keys or answers a window can have in the database, or on a form. What comes after them is not looked at.
pub const MOST_READ: usize = 64;

/// The first and the last thing somebody can do with a dialog, and that in between.
const FIRST: &str = "primary";
const SECOND: &str = "secondary";
/// Somebody shuts a dialog without choosing anything.
pub(crate) const SHUT: &str = "close";

/// The keys of a new keyboard: the arrows, and the space bar.
const NEW_KEYS: [i32; 5] = [37, 38, 39, 40, 32];

/// The sorts of windows there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowKind {
    /// It lets somebody know something.
    Notification,
    /// It warns them, and may have a second button.
    Warning,
    /// It asks them to agree or not.
    Confirmation,
    /// It has keys to press.
    Keyboard,
    /// It asks something in the middle of a scene.
    Question,
}

/// What is in a window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    /// The group it is in, or nothing. Only one window of a group is open at a time.
    pub group: String,
    /// What is written at its top.
    pub title: String,
    /// The rest of it.
    pub body: Body,
}

/// What a window of some sort has in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    /// Something to read, with buttons.
    Dialog(Dialog),
    /// Keys to press.
    Keyboard(Keyboard),
    /// Something to answer.
    Question(Question),
}

/// Something to read, with a button or two.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dialog {
    /// Which of the three sorts it is.
    pub kind: WindowKind,
    /// What there is to read.
    pub text: String,
    /// What is on its first button.
    pub first: String,
    /// What is on its second, if it has one.
    pub second: Option<String>,
}

/// Keys to press.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keyboard {
    /// The keys, by the client's numbers.
    pub keys: Vec<i32>,
    /// Whether W, A, S and D are as good as the arrows, and nothing by themselves.
    pub steers: bool,
    /// Whether a key that is held down counts again and again.
    pub repeats: bool,
}

/// Something to answer in the middle of a scene.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// What the question is called. No other in a room is called the same.
    pub name: String,
    /// The answers there are to choose from.
    pub options: Vec<Choice>,
}

/// One of the answers to a question.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Choice {
    /// What it is called, or nothing if it goes by its place among the others.
    pub id: String,
    /// What it says.
    pub text: String,
}

impl WindowKind {
    /// What the furniture of some behaviour has, if it has a window.
    #[must_use]
    pub fn named(behaviour: &str) -> Option<Self> {
        Some(match behaviour.strip_prefix("wf_ui_")? {
            "notification" => Self::Notification,
            "warning" => Self::Warning,
            "confirmation" => Self::Confirmation,
            "keyboard" => Self::Keyboard,
            "cutscene_options" => Self::Question,
            _ => return None,
        })
    }

    /// The one the client knows by a number.
    #[must_use]
    pub const fn of(number: i16) -> Option<Self> {
        Some(match number {
            0 => Self::Notification,
            1 => Self::Warning,
            2 => Self::Confirmation,
            3 => Self::Keyboard,
            5 => Self::Question,
            _ => return None,
        })
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i16 {
        match self {
            Self::Notification => 0,
            Self::Warning => 1,
            Self::Confirmation => 2,
            Self::Keyboard => 3,
            Self::Question => 5,
        }
    }
}

impl Window {
    /// The window of a piece that nobody has set.
    #[must_use]
    pub fn new(kind: WindowKind) -> Self {
        let body = match kind {
            WindowKind::Keyboard => Body::Keyboard(Keyboard::default()),
            WindowKind::Question => Body::Question(Question::default()),
            kind => Body::Dialog(Dialog {
                kind,
                text: String::new(),
                first: String::new(),
                second: (kind == WindowKind::Confirmation).then(String::new),
            }),
        };
        Self {
            group: String::new(),
            title: String::new(),
            body,
        }
    }

    /// Which sort it is.
    #[must_use]
    pub const fn kind(&self) -> WindowKind {
        match &self.body {
            Body::Dialog(dialog) => dialog.kind,
            Body::Keyboard(_) => WindowKind::Keyboard,
            Body::Question(_) => WindowKind::Question,
        }
    }

    /// Whether it has something to read and buttons.
    #[must_use]
    pub const fn is_dialog(&self) -> bool {
        matches!(self.body, Body::Dialog(_))
    }

    /// Whether it is a keyboard, which stays open whatever is pressed on it.
    #[must_use]
    pub const fn is_keyboard(&self) -> bool {
        matches!(self.body, Body::Keyboard(_))
    }

    /// Whether two are in the same group. Those that are in none are not.
    #[must_use]
    pub fn is_grouped_with(&self, other: &Self) -> bool {
        !self.group.is_empty() && self.group == other.group
    }

    /// Whether anything can be done in it. A question without a name cannot be answered.
    #[must_use]
    pub const fn can_be_shown(&self) -> bool {
        match &self.body {
            Body::Question(question) => !question.name.is_empty() && !question.options.is_empty(),
            _ => true,
        }
    }

    /// The names of what somebody can do in it, as their client says it. Each is there once.
    fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = match &self.body {
            Body::Dialog(dialog) => {
                let second = dialog.second.as_ref().map(|_| SECOND);
                let buttons = [Some(FIRST), second, Some(SHUT)].into_iter();
                buttons.flatten().map(ToOwned::to_owned).collect()
            }
            Body::Keyboard(keyboard) => keyboard.names(),
            Body::Question(question) => question.names(),
        };
        let mut seen = BTreeSet::new();
        names.retain(|name| seen.insert(name.clone()));
        names
    }

    /// Whether somebody can do what their client calls this.
    #[must_use]
    pub fn takes(&self, name: &str) -> bool {
        self.names().iter().any(|known| known == name)
    }

    /// What triggers know something by that is done in it.
    #[must_use]
    pub fn input(&self, name: &str) -> String {
        match &self.body {
            Body::Dialog(dialog) => {
                let kind = match dialog.kind {
                    WindowKind::Warning => "warning",
                    WindowKind::Confirmation => "confirmation",
                    _ => "notification",
                };
                format!("{kind}.{name}")
            }
            Body::Keyboard(_) => format!("keyboard.{name}"),
            Body::Question(question) => format!("cutscene.{}.{name}", question.name),
        }
    }

    /// What triggers know everything by that can be done in it. There is nothing of that in a question without a name.
    #[must_use]
    pub fn inputs(&self) -> Vec<String> {
        if matches!(&self.body, Body::Question(question) if question.name.is_empty()) {
            return Vec::new();
        }
        let names = self.names().into_iter();
        names.map(|name| self.input(&name)).collect()
    }

    /// The same as it is kept. A question is in no group.
    #[must_use]
    pub fn settled(mut self) -> Self {
        if matches!(self.body, Body::Question(_)) {
            self.group.clear();
        }
        self
    }

    /// The same with `clean` done to every line that people read. What things are called in it stays as it is.
    #[must_use]
    pub fn worded(mut self, clean: impl Fn(&str) -> String) -> Self {
        let tidy = |text: &mut String| {
            let lines = text.split('\n').map(|line| {
                if line.is_empty() {
                    String::new()
                } else {
                    clean(line)
                }
            });
            *text = lines.collect::<Vec<String>>().join("\n");
        };
        tidy(&mut self.title);
        match &mut self.body {
            Body::Dialog(dialog) => {
                tidy(&mut dialog.text);
                tidy(&mut dialog.first);
                dialog.second.iter_mut().for_each(tidy);
            }
            Body::Keyboard(_) => {}
            Body::Question(question) => {
                let options = question.options.iter_mut();
                options.for_each(|option| tidy(&mut option.text));
            }
        }
        self
    }
}

impl Default for Keyboard {
    fn default() -> Self {
        Self {
            keys: NEW_KEYS.to_vec(),
            steers: true,
            repeats: true,
        }
    }
}

impl Default for Question {
    fn default() -> Self {
        Self {
            name: String::new(),
            options: vec![Choice::default()],
        }
    }
}

impl Question {
    fn names(&self) -> Vec<String> {
        let named = self.options.iter().zip(1..);
        let named = named.map(|(option, place): (_, u32)| {
            if option.id.is_empty() {
                place.to_string()
            } else {
                option.id.clone()
            }
        });
        named.collect()
    }
}

impl Keyboard {
    /// The arrow a letter is as good as, if it is one of those that steer.
    const fn arrow(key: i32) -> Option<i32> {
        const W: i32 = 87;
        const A: i32 = 65;
        const S: i32 = 83;
        const D: i32 = 68;
        Some(match key {
            W => 38,
            A => 37,
            S => 40,
            D => 39,
            _ => return None,
        })
    }

    fn names(&self) -> Vec<String> {
        let keys = self.keys.iter().copied();
        let keys = keys.filter(|&key| !self.steers || Self::arrow(key).is_none());
        keys.filter_map(name_of_key).collect()
    }
}

/// What a key is called that can be on a keyboard, by the client's number. The one that begins to talk cannot.
fn name_of_key(key: i32) -> Option<String> {
    const TALK: u8 = b'T';
    let named = |name: &str| Some(format!("key_{name}"));
    match key {
        13 => return named("enter"),
        32 => return named("space"),
        37 => return named("left"),
        38 => return named("up"),
        39 => return named("right"),
        40 => return named("down"),
        _ => {}
    }
    let letter = u8::try_from(key).ok()?;
    let is_key = letter.is_ascii_uppercase() || letter.is_ascii_digit();
    if !is_key || letter == TALK {
        return None;
    }
    named(&char::from(letter.to_ascii_lowercase()).to_string())
}

/// Whether something is written as the names are of what can be done in windows.
#[must_use]
pub fn is_input(name: &str) -> bool {
    let is_word = |word: &str| (1..=40).contains(&word.len()) && form::is_plain(word);
    let Some((kind, rest)) = name.split_once('.') else {
        return false;
    };
    match kind {
        "notification" | "warning" | "confirmation" => matches!(rest, FIRST | SECOND | SHUT),
        "keyboard" => {
            let key = rest.strip_prefix("key_").unwrap_or_default();
            let is_one = key.len() == 1
                && key != "t"
                && key
                    .bytes()
                    .all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit());
            is_one || matches!(key, "enter" | "space" | "left" | "up" | "right" | "down")
        }
        "cutscene" => rest
            .split_once('.')
            .is_some_and(|(question, answer)| is_word(question) && is_word(answer)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{Body, Choice, Dialog, Keyboard, Question, Window, WindowKind, is_input};

    fn inputs(body: Body) -> Vec<String> {
        let window = Window {
            group: String::new(),
            title: String::new(),
            body,
        };
        window.inputs()
    }

    #[test]
    fn a_dialog_can_be_shut_and_has_a_button_or_two() {
        let dialog = |kind, second: Option<&str>| {
            Body::Dialog(Dialog {
                kind,
                text: String::new(),
                first: String::new(),
                second: second.map(ToOwned::to_owned),
            })
        };
        assert_eq!(
            inputs(dialog(WindowKind::Notification, None)),
            ["notification.primary", "notification.close"]
        );
        assert_eq!(
            inputs(dialog(WindowKind::Warning, Some("no"))),
            ["warning.primary", "warning.secondary", "warning.close"]
        );
        assert_eq!(Window::new(WindowKind::Confirmation).inputs().len(), 3);
    }

    #[test]
    fn letters_that_steer_are_nothing_by_themselves() {
        let keyboard = |steers| {
            Body::Keyboard(Keyboard {
                keys: vec![65, 66, 49, 38, 84, 200, 66],
                steers,
                repeats: true,
            })
        };
        let named = |names: &[&str]| -> Vec<String> {
            names
                .iter()
                .map(|name| format!("keyboard.key_{name}"))
                .collect()
        };
        assert_eq!(inputs(keyboard(true)), named(&["b", "1", "up"]));
        assert_eq!(inputs(keyboard(false)), named(&["a", "b", "1", "up"]));
    }

    #[test]
    fn an_answer_without_a_name_goes_by_its_place() {
        let option = |id: &str| Choice {
            id: id.to_owned(),
            text: "?".to_owned(),
        };
        let question = |name: &str| {
            Body::Question(Question {
                name: name.to_owned(),
                options: vec![option("yes"), option("")],
            })
        };
        assert_eq!(
            inputs(question("quiz")),
            ["cutscene.quiz.yes", "cutscene.quiz.2"]
        );
        assert!(inputs(question("")).is_empty(), "nobody can answer it");
    }

    #[test]
    fn what_can_be_waited_for_is_written_in_one_way() {
        for name in [
            "warning.secondary",
            "keyboard.key_a",
            "keyboard.key_7",
            "keyboard.key_space",
            "cutscene.a_1.2",
        ] {
            assert!(is_input(name), "{name}");
        }
        for name in [
            "warning.third",
            "keyboard.key_t",
            "keyboard.key_A",
            "keyboard.key_",
            "keyboard.a",
            "cutscene.a",
            "cutscene.a.b.c",
            "cutscene.A.b",
            "cutscene..b",
            "primary",
            "",
        ] {
            assert!(!is_input(name), "{name}");
        }
    }
}
