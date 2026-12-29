//! What somebody sends in to have a window set, and whether it will do.

use polaris_protocol::{PacketReader, ReadError};

use super::{Body, Choice, Dialog, Keyboard, MOST_READ, Question, Window, WindowKind, name_of_key};
use crate::furniture::ItemId;

/// How long what is in a window may be, in letters: what is at its top, what there is to read, what is on a button, what its
/// group is called, and what an answer says.
const TITLE: usize = 80;
const TEXT: usize = 2_000;
const BUTTON: usize = 40;
const GROUP: usize = 64;
const ANSWER: usize = 120;
/// How long a question or an answer may be called.
const NAME: usize = 40;
/// How many answers there can be.
const ANSWERS: usize = 20;

/// A window as somebody wants it to be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order {
    /// The furniture that has it.
    pub item: ItemId,
    /// The window, or nothing if it is of no sort there is.
    pub window: Option<Window>,
}

/// Why a window could not be set, as the client has words for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flaw {
    /// It is not of the sort that the furniture has.
    Kind,
    /// There is too much at its top.
    Title,
    /// There is too much to read.
    Text,
    /// There is too much on a button.
    Button,
    /// The name of its group is too long.
    GroupTooLong,
    /// Whoever wants it so may not say so.
    NotAllowed,
    /// The furniture is not there.
    Gone,
    /// Nothing is done by wired in the room.
    Stopped,
    /// The name of its group has something in it that no name has.
    Group,
    /// It has no keys, one twice, or one there is not.
    Keys,
    /// The question is not called anything that will do.
    Name,
    /// Another in the room is called that.
    NameTaken,
    /// There are too many answers, or none.
    Answers,
    /// One of them is called something that will not do.
    AnswerName,
    /// Two of them are called the same.
    AnswerTwice,
    /// One of them says nothing, or too much.
    Answer,
}

impl Flaw {
    /// The client's number for it. Without any it is told zero.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Kind => 1,
            Self::Title => 2,
            Self::Text => 3,
            Self::Button => 4,
            Self::GroupTooLong => 5,
            Self::NotAllowed => 6,
            Self::Gone => 7,
            Self::Stopped => 9,
            Self::Group => 10,
            Self::Keys => 19,
            Self::Name => 23,
            Self::NameTaken => 24,
            Self::Answers => 25,
            Self::AnswerName => 26,
            Self::AnswerTwice => 27,
            Self::Answer => 28,
        }
    }
}

/// Whether a name has nothing but small letters, digits and lines in it.
pub(super) fn is_plain(name: &str) -> bool {
    let is_fine = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_';
    name.bytes().all(is_fine)
}

fn is_longer(text: &str, most: usize) -> bool {
    text.chars().count() > most
}

impl Order {
    /// Reads one. More keys or answers than any window has are none.
    ///
    /// # Errors
    ///
    /// [`ReadError`] if there is less of it than there should be.
    pub fn read(body: &mut PacketReader<'_>) -> Result<Self, ReadError> {
        let item = ItemId::new(body.read_i32()?);
        let kind = WindowKind::of(body.read_i16()?);
        let group = body.read_string()?.into_owned();
        let title = body.read_string()?.into_owned();
        let Some(kind) = kind else {
            return Ok(Self { item, window: None });
        };
        let body = match kind {
            WindowKind::Keyboard => Body::Keyboard(keyboard(body)?),
            WindowKind::Question => Body::Question(question(body)?),
            kind => {
                let text = body.read_string()?.into_owned();
                let first = body.read_string()?.into_owned();
                let has_second = match kind {
                    WindowKind::Warning => body.read_bool()?,
                    kind => kind == WindowKind::Confirmation,
                };
                let second = has_second.then(|| body.read_string()).transpose()?;
                Body::Dialog(Dialog {
                    kind,
                    text,
                    first,
                    second: second.map(std::borrow::Cow::into_owned),
                })
            }
        };
        let window = Some(Window { group, title, body });
        Ok(Self { item, window })
    }

    /// The window with `clean` done to every line that people read, or nothing if it will not do for any furniture anyway.
    #[must_use]
    pub fn worded(&self, clean: impl Fn(&str) -> String) -> Option<Window> {
        let window = self.window.as_ref()?;
        let will_do = self.flaw(window.kind(), |_| false).is_none();
        will_do.then(|| window.clone().worded(clean))
    }

    /// What is wrong with it for furniture that has a window of some sort, if anything is. `is_taken` says whether another
    /// question of the room is called something.
    #[must_use]
    pub fn flaw(&self, kind: WindowKind, is_taken: impl Fn(&str) -> bool) -> Option<Flaw> {
        let window = self.window.as_ref();
        let Some(window) = window.filter(|window| window.kind() == kind) else {
            return Some(Flaw::Kind);
        };
        if is_longer(&window.title, TITLE) {
            return Some(Flaw::Title);
        }
        if let Body::Question(question) = &window.body {
            return question.flaw(is_taken);
        }
        if is_longer(&window.group, GROUP) {
            return Some(Flaw::GroupTooLong);
        }
        if !is_plain(&window.group) {
            return Some(Flaw::Group);
        }
        match &window.body {
            Body::Dialog(dialog) => dialog.flaw(),
            Body::Keyboard(keyboard) => keyboard.flaw(),
            Body::Question(_) => None,
        }
    }
}

/// How many of something follow, or none if that is more than there can be.
fn count(body: &mut PacketReader<'_>) -> Result<Option<usize>, ReadError> {
    let count = usize::try_from(body.read_i32()?).ok();
    Ok(count.filter(|&count| count <= MOST_READ))
}

fn keyboard(body: &mut PacketReader<'_>) -> Result<Keyboard, ReadError> {
    let Some(count) = count(body)? else {
        return Ok(Keyboard {
            keys: Vec::new(),
            ..Keyboard::default()
        });
    };
    let keys = (0..count).map(|_| body.read_i32());
    Ok(Keyboard {
        keys: keys.collect::<Result<_, _>>()?,
        steers: body.read_bool()?,
        repeats: body.read_bool()?,
    })
}

fn question(body: &mut PacketReader<'_>) -> Result<Question, ReadError> {
    let name = body.read_string()?.into_owned();
    let count = count(body)?.unwrap_or_default();
    let options = (0..count).map(|_| {
        Ok::<_, ReadError>(Choice {
            id: body.read_string()?.into_owned(),
            text: body.read_string()?.into_owned(),
        })
    });
    let options = options.collect::<Result<_, _>>()?;
    Ok(Question { name, options })
}

impl Dialog {
    fn flaw(&self) -> Option<Flaw> {
        if is_longer(&self.text, TEXT) {
            return Some(Flaw::Text);
        }
        let mut buttons = std::iter::once(&self.first).chain(&self.second);
        let is_too_much = buttons.any(|button| is_longer(button, BUTTON));
        is_too_much.then_some(Flaw::Button)
    }
}

impl Keyboard {
    fn flaw(&self) -> Option<Flaw> {
        let mut known = self.keys.clone();
        known.sort_unstable();
        known.dedup();
        let is_known = |&key: &i32| name_of_key(key).is_some();
        let will_do =
            !known.is_empty() && known.len() == self.keys.len() && known.iter().all(is_known);
        (!will_do).then_some(Flaw::Keys)
    }
}

impl Question {
    fn flaw(&self, is_taken: impl Fn(&str) -> bool) -> Option<Flaw> {
        let is_name = |name: &str| name.len() <= NAME && is_plain(name);
        if self.name.is_empty() || !is_name(&self.name) {
            return Some(Flaw::Name);
        }
        if is_taken(&self.name) {
            return Some(Flaw::NameTaken);
        }
        if self.options.is_empty() || self.options.len() > ANSWERS {
            return Some(Flaw::Answers);
        }
        if self.options.iter().any(|option| !is_name(&option.id)) {
            return Some(Flaw::AnswerName);
        }
        let mut names = self.names();
        names.sort_unstable();
        names.dedup();
        if names.len() < self.options.len() {
            return Some(Flaw::AnswerTwice);
        }
        let is_nothing = |text: &str| {
            text.trim().is_empty() || is_longer(text, ANSWER) || text.contains(['\n', '\r'])
        };
        let is_wrong = self.options.iter().any(|option| is_nothing(&option.text));
        is_wrong.then_some(Flaw::Answer)
    }
}
