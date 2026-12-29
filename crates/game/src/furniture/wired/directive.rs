//! What boxes tell people, have them say and do by a command, and keep them from: talking, being heard, clicking.

use super::letters::cut;
use super::setup::Message;
use super::source::UserSource;

/// What sort of thing such an effect does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DirectiveKind {
    /// It shows people a window with something to read.
    Alert,
    /// It has people say something.
    Utter,
    /// It has people carry out a command.
    Command,
    /// It keeps people from saying anything for a while.
    Mute,
    /// It says who hears what somebody has just said.
    Audience,
    /// It says what becomes of the clicks of people.
    Clicks,
}

/// What such an effect does, and whom it is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Directive {
    /// It shows people a window with something to read.
    Alert(Message),
    /// It has people say something, which either only they themselves hear or the room does.
    Utter(Message),
    /// It has people carry out a command.
    Command(Dictation),
    /// It keeps people from saying anything for a while.
    Mute(Mute),
    /// It says who hears what somebody has just said.
    Audience(Hearers),
    /// It says what becomes of the clicks of people.
    Clicks(Clicks),
}

/// A command that people carry out because a box says so.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Dictation {
    /// The command as somebody has typed it, with a colon before it or without one.
    pub line: String,
    /// Who carries it out.
    pub users: UserSource,
    /// The user who has set the box, and has to be allowed to have it do that. It is zero for whoever has the box.
    pub author: i32,
}

/// For how long people are to say nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mute {
    /// How many minutes.
    pub minutes: u16,
    /// What they are told, if there is anything.
    pub message: String,
    /// Who.
    pub users: UserSource,
}

/// Who hears what somebody has just said, besides themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Hearers {
    /// They do.
    pub users: UserSource,
    /// The colour of the mark on the bubble, by the client's number.
    pub colour: i32,
}

/// What becomes of the clicks of people.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Clicks {
    /// Those on people, by the client's number: they are as usual, go to what is behind them, or through them.
    pub on_people: u8,
    /// Whether those on furniture go through it.
    pub through_furniture: bool,
    /// Whose clicks.
    pub users: UserSource,
}

impl Default for Mute {
    fn default() -> Self {
        Self {
            minutes: 5,
            message: String::new(),
            users: UserSource::default(),
        }
    }
}

impl Mute {
    /// The longest that can be set, in minutes.
    const LONGEST: u16 = 10;

    /// The longest there can be in the database already.
    const LONGEST_STORED: u16 = 1_440;

    /// How long what people are told may be, in the client's units.
    const LONGEST_MESSAGE: usize = 100;

    /// As many minutes as somebody has chosen, as far as they can be.
    #[must_use]
    pub fn chosen(minutes: i32) -> u16 {
        Self::minutes(minutes, Self::LONGEST)
    }

    /// The same for what is in the database already.
    #[must_use]
    pub fn stored(minutes: i32) -> u16 {
        Self::minutes(minutes, Self::LONGEST_STORED)
    }

    fn minutes(minutes: i32, most: u16) -> u16 {
        u16::try_from(minutes.clamp(1, most.into())).unwrap_or(most)
    }

    /// As much of what somebody has typed as people are told.
    #[must_use]
    pub fn typed(text: &str) -> String {
        cut(text, Self::LONGEST_MESSAGE)
    }

    /// How many seconds it is.
    pub(crate) fn seconds(&self) -> i64 {
        i64::from(self.minutes) * 60
    }
}

impl Hearers {
    /// The highest number of a colour.
    const LAST_COLOUR: i32 = 8;

    /// Whether the client has a colour by some number.
    #[must_use]
    pub const fn is_colour(number: i32) -> bool {
        number >= 0 && number <= Self::LAST_COLOUR
    }
}

impl Clicks {
    /// The last thing there is that can become of a click on somebody.
    const LAST: u8 = 2;

    /// What becomes of clicks by the client's numbers. What there is no such thing as is as usual.
    #[must_use]
    pub fn of(on_people: i32, on_furniture: i32, users: UserSource) -> Self {
        let on_people = u8::try_from(on_people).ok();
        Self {
            on_people: on_people.filter(|&on| on <= Self::LAST).unwrap_or_default(),
            through_furniture: on_furniture == 1,
            users,
        }
    }

    /// The numbers the client knows it by.
    #[must_use]
    pub fn numbers(self) -> [i32; 2] {
        [self.on_people.into(), self.through_furniture.into()]
    }
}

impl Directive {
    /// What one does that nobody has set.
    pub(super) fn fresh(kind: DirectiveKind) -> Self {
        match kind {
            DirectiveKind::Alert => Self::Alert(Message::default()),
            DirectiveKind::Utter => Self::Utter(Message::default()),
            DirectiveKind::Command => Self::Command(Dictation::default()),
            DirectiveKind::Mute => Self::Mute(Mute::default()),
            DirectiveKind::Audience => Self::Audience(Hearers::default()),
            DirectiveKind::Clicks => Self::Clicks(Clicks::default()),
        }
    }

    pub(super) const fn kind(&self) -> DirectiveKind {
        match self {
            Self::Alert(_) => DirectiveKind::Alert,
            Self::Utter(_) => DirectiveKind::Utter,
            Self::Command(_) => DirectiveKind::Command,
            Self::Mute(_) => DirectiveKind::Mute,
            Self::Audience(_) => DirectiveKind::Audience,
            Self::Clicks(_) => DirectiveKind::Clicks,
        }
    }

    /// Whom it is about.
    #[must_use]
    pub const fn users(&self) -> UserSource {
        match self {
            Self::Alert(message) | Self::Utter(message) => message.users,
            Self::Command(order) => order.users,
            Self::Mute(mute) => mute.users,
            Self::Audience(audience) => audience.users,
            Self::Clicks(clicks) => clicks.users,
        }
    }

    /// Whether people read something that other things can be written into.
    pub(super) const fn is_worded(&self) -> bool {
        matches!(self, Self::Alert(_) | Self::Utter(_) | Self::Mute(_))
    }
}

#[cfg(test)]
mod tests {
    use super::{Clicks, Hearers, Mute};
    use crate::furniture::wired::source::UserSource;

    #[test]
    fn nobody_is_kept_quiet_for_longer_than_can_be_chosen() {
        assert_eq!([-5, 0, 1, 10, 11].map(Mute::chosen), [1, 1, 1, 10, 10]);
        assert_eq!(
            [0, 11, 1_440, 9_999].map(Mute::stored),
            [1, 11, 1_440, 1_440]
        );
        assert_eq!(Mute::typed(&"x".repeat(120)).len(), 100);
    }

    #[test]
    fn what_there_is_no_number_for_is_as_usual() {
        let numbers =
            |people, furniture| Clicks::of(people, furniture, UserSource::Trigger).numbers();
        assert_eq!(numbers(2, 1), [2, 1]);
        assert_eq!(numbers(3, 2), [0, 0]);
        assert_eq!(numbers(-1, -1), [0, 0]);
        assert_eq!(
            [-1, 0, 8, 9].map(Hearers::is_colour),
            [false, true, true, false]
        );
    }
}
