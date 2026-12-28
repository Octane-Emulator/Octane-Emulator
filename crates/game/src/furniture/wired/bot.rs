//! What boxes are set to that have bots do something, or pets, or that wait for a bot to get somewhere.

use super::letters::cut;
use super::source::{Picks, UserSource};

/// Where a box finds the bots or the pets it is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CastSource {
    /// They are those that go by the name on its form.
    #[default]
    Named,
    /// They are among whoever comes from there.
    Among(UserSource),
}

impl CastSource {
    /// The number the client knows a bot by its name by.
    const NAMED_BOT: i32 = 100;

    /// The number it knows a pet by its name by.
    const NAMED_PET: i32 = 102;

    /// The source of bots the client knows by a number. It is their name for any there is none of, and nobody has a bot
    /// walk up to another.
    #[must_use]
    pub const fn of_bots(number: i32) -> Self {
        match UserSource::of(number) {
            Some(source @ (UserSource::Trigger | UserSource::Selector | UserSource::Signal)) => {
                Self::Among(source)
            }
            _ => Self::Named,
        }
    }

    /// The same for a trigger, where bots are found by their name or by selectors.
    #[must_use]
    pub const fn of_awaited(number: i32) -> Self {
        match UserSource::of(number) {
            Some(source @ UserSource::Selector) => Self::Among(source),
            _ => Self::Named,
        }
    }

    /// The source of pets the client knows by a number.
    #[must_use]
    pub const fn of_pets(number: i32) -> Self {
        match UserSource::of(number) {
            Some(source) => Self::Among(source),
            None => Self::Named,
        }
    }

    /// The number the client knows it by where it is about bots.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Named => Self::NAMED_BOT,
            Self::Among(source) => source.number(),
        }
    }

    /// The number it knows it by where it is about pets.
    #[must_use]
    pub const fn number_for_pets(self) -> i32 {
        match self {
            Self::Named => Self::NAMED_PET,
            Self::Among(source) => source.number(),
        }
    }

    const fn needs_somebody(self) -> bool {
        matches!(self, Self::Among(UserSource::Trigger))
    }
}

/// The bots or the pets a box is about: where it finds them, and what those are called that it finds by their name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cast {
    /// Where it finds them.
    pub source: CastSource,
    /// What they are called. Whoever is found otherwise can have any name, but for a pet, which has to have this one if
    /// there is one.
    pub name: String,
}

impl Cast {
    /// How long the name of a pet can be, in the client's units.
    pub const LONGEST_PET_NAME: usize = 32;
}

/// What an effect has bots do, or pets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cue {
    /// Who does it.
    pub cast: Cast,
    /// What they do.
    pub act: Act,
}

/// Something bots can be made to do, or pets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    /// Each bot is taken to any piece of this furniture.
    Teleport(Picks),
    /// Each walks to any piece of it that it is not on.
    Walk(Picks),
    /// They say something for everybody to hear.
    Speak(Speech),
    /// They say something to people.
    Address(Speech, UserSource),
    /// They bring people something to hold in their hand.
    Bring {
        /// What, by the client's number.
        item: i32,
        /// To whom.
        users: UserSource,
    },
    /// They go after people wherever those go.
    Follow {
        /// After whom.
        users: UserSource,
        /// Whether they do, or do no longer.
        is_on: bool,
    },
    /// They put on these clothes, or none if there are none.
    Dress(String),
    /// They dance, by the client's number. Zero is to stop.
    Dance(i32),
    /// Pets walk to any piece of this furniture they can get to.
    Roam(Picks),
}

/// The sorts of acts there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActKind {
    /// Bots are taken to furniture.
    Teleport,
    /// They walk to it.
    Walk,
    /// They say something to everybody.
    Speak,
    /// They say something to people.
    Address,
    /// They bring people something.
    Bring,
    /// They go after people.
    Follow,
    /// They put on other clothes.
    Dress,
    /// They dance.
    Dance,
    /// Pets walk to furniture.
    Roam,
}

/// What a bot is made to say, and how.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Speech {
    /// The words.
    pub text: String,
    /// Whether it does it the other way: whoever talks to everybody shouts, and whoever talks to somebody whispers.
    pub is_other_way: bool,
    /// The width of the bubble, if it is not for the client to say.
    pub width: Option<u8>,
    /// Whether the bubble does not say who it is.
    pub is_anonymous: bool,
}

impl Speech {
    /// What a bot is called and what it says, as somebody has typed the two with a tab between them.
    ///
    /// Empty words at the end do not count, and what is left without a tab is what is said, by nobody.
    #[must_use]
    pub fn on_form(typed: &str) -> (&str, &str) {
        let typed = typed.trim_end_matches('\t');
        typed.split_once('\t').unwrap_or(("", typed))
    }
}

impl Act {
    /// The dance with the highest number.
    const LAST_DANCE: i32 = 4;

    /// How long the description of clothes can be.
    const LONGEST_FIGURE: usize = 512;

    pub(super) fn fresh(kind: ActKind) -> Self {
        let users = UserSource::Trigger;
        match kind {
            ActKind::Teleport => Self::Teleport(Picks::default()),
            ActKind::Walk => Self::Walk(Picks::default()),
            ActKind::Speak => Self::Speak(Speech::default()),
            ActKind::Address => Self::Address(Speech::default(), users),
            ActKind::Bring => Self::Bring { item: 0, users },
            ActKind::Follow => Self::Follow {
                users,
                is_on: false,
            },
            ActKind::Dress => Self::Dress(String::new()),
            ActKind::Dance => Self::Dance(0),
            ActKind::Roam => Self::Roam(Picks {
                source: super::source::FurniSource::Picked,
                items: Vec::new(),
            }),
        }
    }

    /// Which sort it is.
    #[must_use]
    pub const fn kind(&self) -> ActKind {
        match self {
            Self::Teleport(_) => ActKind::Teleport,
            Self::Walk(_) => ActKind::Walk,
            Self::Speak(_) => ActKind::Speak,
            Self::Address(..) => ActKind::Address,
            Self::Bring { .. } => ActKind::Bring,
            Self::Follow { .. } => ActKind::Follow,
            Self::Dress(_) => ActKind::Dress,
            Self::Dance(_) => ActKind::Dance,
            Self::Roam(_) => ActKind::Roam,
        }
    }

    /// The dance nearest to a number.
    #[must_use]
    pub fn dance(number: i32) -> i32 {
        number.clamp(0, Self::LAST_DANCE)
    }

    /// Whether a text describes clothes: parts with a dot between them, each of which is two or three small letters and
    /// at least one number, with a dash before each number.
    #[must_use]
    pub fn is_figure(text: &str) -> bool {
        let is_number = |number: &str| {
            (1..=9).contains(&number.len()) && number.bytes().all(|byte| byte.is_ascii_digit())
        };
        let is_part = |part: &str| {
            let mut pieces = part.split('-');
            let name = pieces.next().unwrap_or_default();
            let mut numbers = pieces.peekable();
            (2..=3).contains(&name.len())
                && name.bytes().all(|byte| byte.is_ascii_lowercase())
                && numbers.peek().is_some()
                && numbers.all(is_number)
        };
        text.len() <= Self::LONGEST_FIGURE && text.split('.').all(is_part)
    }

    /// The furniture it is about, if it is about any.
    pub(super) const fn picks(&self) -> Option<&Picks> {
        match self {
            Self::Teleport(picks) | Self::Walk(picks) | Self::Roam(picks) => Some(picks),
            _ => None,
        }
    }

    pub(super) const fn picks_mut(&mut self) -> Option<&mut Picks> {
        match self {
            Self::Teleport(picks) | Self::Walk(picks) | Self::Roam(picks) => Some(picks),
            _ => None,
        }
    }
}

impl Cue {
    pub(super) fn fresh(kind: ActKind) -> Self {
        Self {
            cast: Cast::default(),
            act: Act::fresh(kind),
        }
    }

    /// Whether it is about whoever set the trigger off, and does nothing if nobody did. Pets see to that themselves.
    pub(super) const fn needs_somebody(&self) -> bool {
        match &self.act {
            Act::Address(_, users) | Act::Bring { users, .. } | Act::Follow { users, .. }
                if matches!(users, UserSource::Trigger) =>
            {
                true
            }
            Act::Dance(_) | Act::Roam(_) => false,
            _ => self.cast.source.needs_somebody(),
        }
    }

    /// Whether somebody says something that other things can be written into.
    pub(super) const fn is_worded(&self) -> bool {
        matches!(self.act, Act::Speak(_) | Act::Address(..))
    }

    /// Whether it rests for half a second after it.
    pub(super) const fn rests(&self) -> bool {
        matches!(self.act, Act::Speak(_) | Act::Roam(_))
    }
}

/// As much of what a bot is called as there is room for.
pub(super) fn called(name: &str, most: usize) -> String {
    cut(name, most)
}

/// Why an effect that has bots do something could not be set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueFault {
    /// The form does not say how it is to be done.
    NoMode,
    /// It says to do it in a way there is none of.
    Mode,
    /// It does not say what is to be brought.
    NoItem,
    /// There is no tab between what the bot is called and its clothes.
    NoFigure,
    /// There is more than one.
    ManyFigures,
    /// What is there is no description of clothes.
    Figure,
    /// No pet has a name as long as that.
    PetName,
    /// The effect cannot wait for that long, or for less than half a second.
    Delay,
}

impl CueFault {
    pub(super) const fn text(self) -> &'static str {
        match self {
            Self::NoMode => "Missing mode",
            Self::Mode => "Mode is invalid",
            Self::NoItem => "Missing item id",
            Self::NoFigure => "Malformed data string",
            Self::ManyFigures => "Malformed data string. Invalid data length",
            Self::Figure => "Invalid figure",
            Self::PetName => "wiredfurni.error.pet.name",
            Self::Delay => "Delay too long",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Act, CastSource, Speech};
    use crate::furniture::wired::UserSource;

    #[test]
    fn clothes_are_parts_with_dots_between_them() {
        for figure in ["hd-180-1", "hr-100-61.ch-210-66.lg-270", "fa-1"] {
            assert!(Act::is_figure(figure), "{figure}");
        }
        for text in [
            "",
            "hd",
            "hd-",
            "HD-1",
            "h-1",
            "hdhd-1",
            "hd-1.",
            ".hd-1",
            "hd--1",
            "hd-1234567890",
            "hd-1 ",
            "hd-a",
        ] {
            assert!(!Act::is_figure(text), "{text}");
        }
        assert!(!Act::is_figure(&["hd-1"; 200].join(".")));
    }

    #[test]
    fn a_line_without_a_name_is_said_by_nobody() {
        assert_eq!(Speech::on_form("Robbie\thello"), ("Robbie", "hello"));
        assert_eq!(
            Speech::on_form("Robbie\thello\tyou"),
            ("Robbie", "hello\tyou")
        );
        assert_eq!(Speech::on_form("Robbie\t\t"), ("", "Robbie"));
        assert_eq!(Speech::on_form("\thello"), ("", "hello"));
        assert_eq!(Speech::on_form("\t"), ("", ""));
    }

    #[test]
    fn a_source_there_is_none_of_is_the_name() {
        assert_eq!(CastSource::of_bots(10), CastSource::Named);
        assert_eq!(CastSource::of_bots(100), CastSource::Named);
        let selected = CastSource::Among(UserSource::Selector);
        assert_eq!(CastSource::of_bots(200), selected);
        assert_eq!(CastSource::of_awaited(201), CastSource::Named);
        assert_eq!(CastSource::of_pets(102).number_for_pets(), 102);
        assert_eq!(CastSource::of_pets(200), selected);
    }
}
