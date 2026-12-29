//! Variables, and what boxes are set to that do something with them.
//!
//! A variable is something that somebody, a piece of furniture, the room or what is going on has, and mostly
//! a number that goes with it. A [box](Maker) makes one, and then it can be given, taken, changed, compared
//! and waited for. Who has which is the running room's, in `room::wired`.
//!
//! Extras that lie with the box say more about it: what its numbers [are called](Captions), and which
//! variables are [worked out](part) of it.
//!
//! Other boxes have a variable go by [one more name](Echo), or have a name stand for [whichever](Pointer) is called for.
//!
//! One has three names. It is stored as `custom:` and the box that makes it, or as `internal:` and what it
//! is called, if it is there by itself. The client has a number for most of the latter, and otherwise says
//! whose it is first, as in `furni:12` or `user:@name`.

mod age;
mod alias;
mod built_in;
mod calendar;
mod captions;
mod choice;
mod described;
mod levels;
mod listed;
mod maker;
mod operation;
mod part;
mod remarks;
mod subject;
mod watch;

use std::fmt;

use built_in::BuiltIn;

use super::table::is_marked;
use crate::furniture::ItemId;

pub use age::{Age, Unit};
pub use alias::{Echo, Pointer};
pub use calendar::{Calendar, Occasion};
pub(super) use captions::HARD_SPACE;
pub use captions::{Captions, Naming};
pub use choice::{Having, Rank, Ranking};
pub use described::Described;
pub(crate) use levels::Standing;
pub use levels::{Ladder, Levels, Rise};
pub use listed::Listed;
pub use maker::{Lasting, Maker, NameFault};
pub use operation::{Hunt, Operation, Order};
pub(crate) use part::{Part, PartId, Trimmings, setups_beside};
pub(crate) use remarks::remarks;
pub use subject::{Operand, Subject};
pub use watch::{Moments, Origins, VariableWatch};

const MADE: &str = "custom:";
const BUILT_IN: &str = "internal:";

/// What the client writes for a variable that has not been chosen, where another comes after it.
const NONE: &str = "n";

/// The longest number the client writes for a box.
const LONGEST_NUMBER: usize = 10;

/// What a variable is for something that has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Held {
    /// The number, if one goes with it.
    pub number: Option<i32>,
    /// When it was got, in seconds since 1970. The room has always had its own, so there is no saying.
    pub since: i32,
    /// When it changed last, in the same.
    pub changed: i32,
}

/// Whose a variable is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Holder {
    /// People have it.
    #[default]
    User,
    /// Furniture has it.
    Furni,
    /// It goes with what set a stack off, and is gone when that is done.
    Context,
    /// The room has it.
    Room,
}

impl Holder {
    const ALL: [Self; 4] = [Self::User, Self::Furni, Self::Context, Self::Room];

    /// The holder with a number of its own, as it is stored. Any other number is for people.
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            1 => Self::Furni,
            2 => Self::Context,
            3 => Self::Room,
            _ => Self::User,
        }
    }

    /// The holder the client knows by a number. Any it does not know is for people.
    #[must_use]
    pub const fn sent(number: i32) -> Self {
        match number {
            0 => Self::Furni,
            -10 => Self::Room,
            -20 => Self::Context,
            _ => Self::User,
        }
    }

    /// The same where something is counted. Any it does not know is for furniture there.
    #[must_use]
    pub const fn counted(number: i32) -> Self {
        match number {
            1 => Self::User,
            number => match Self::sent(number) {
                Self::User => Self::Furni,
                holder => holder,
            },
        }
    }

    /// The same where something is given away. Any it does not know is for the room there.
    #[must_use]
    pub const fn rewarded(number: i32) -> Self {
        match number {
            0 => Self::Furni,
            1 => Self::User,
            -20 => Self::Context,
            _ => Self::Room,
        }
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn on_the_wire(self) -> i32 {
        match self {
            Self::User => 1,
            Self::Furni => 0,
            Self::Context => -20,
            Self::Room => -10,
        }
    }

    /// What has a variable, as its name in the client says.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        let name = trimmed(name);
        let says = |holder: &Self| name.starts_with(holder.prefix());
        built_in::holder_of(name).or_else(|| Self::ALL.into_iter().find(says))
    }

    /// Whether something of some sort can have a variable that is there by itself, and boxes can ask for it.
    pub(crate) fn can_be_asked_for(self, name: &str) -> bool {
        built_in::find(self, name).is_some_and(BuiltIn::can_be_asked_for)
            || (self == Self::Context && is_marked(name))
    }

    /// Whether a variable that is there by itself, and that something of some sort has, is a number.
    pub(crate) fn has_number(self, name: &str) -> bool {
        built_in::find(self, name).is_none_or(BuiltIn::has_number)
    }

    /// Whether numbers of a variable that is there by itself are called something.
    #[must_use]
    pub fn has_names(self, name: &str) -> bool {
        let texts = built_in::find(self, name).and_then(BuiltIn::texts);
        texts.is_some_and(|texts| !texts.is_empty())
    }

    /// What a number of such a variable is called, if it is called anything.
    pub(crate) fn name_of(self, name: &str, number: i64) -> Option<&'static str> {
        let texts = built_in::find(self, name)?.texts()?;
        let named = texts.iter().find(|&&(of, _)| i64::from(of) == number);
        named.map(|&(_, text)| text)
    }

    /// Whether the number of a variable that is there by itself, and that something of some sort has, can be
    /// changed.
    pub(crate) fn can_set(self, name: &str) -> bool {
        built_in::find(self, name).is_some_and(BuiltIn::can_be_set)
    }

    /// The variables that are there by themselves for something of some sort, in the order of the client's list: what the
    /// client calls each, its name, and whether it is a number.
    pub(crate) fn built_in(self) -> impl Iterator<Item = (&'static str, &'static str, bool)> {
        let own = built_in::listed().filter(move |(holder, ..)| *holder == self);
        own.map(|(_, number, variable)| (number, variable.name(), variable.has_number()))
    }

    /// The name of the one the client knows by a number, if something of this sort has it and somebody may set it by hand,
    /// or give and take it if `is_given`.
    pub(crate) fn changed_by_hand(self, number: &str, is_given: bool) -> Option<&'static str> {
        let mut own = built_in::listed();
        let (.., variable) = own.find(|(holder, own, _)| *holder == self && *own == number)?;
        let may = if is_given {
            variable.can_be_given()
        } else {
            variable.can_be_set()
        };
        may.then(|| variable.name())
    }

    /// The number it is stored by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::User => 0,
            Self::Furni => 1,
            Self::Context => 2,
            Self::Room => 3,
        }
    }

    /// What has a variable that the client names like this, if the name says so.
    pub(in crate::furniture::wired) fn sent_with(name: &str) -> Option<Self> {
        let name = trimmed(name);
        let written = || {
            Self::ALL
                .into_iter()
                .find(|holder| name.starts_with(holder.prefix()))
        };
        built_in::holder_of(name).or_else(written)
    }

    /// What the client writes before a name.
    const fn prefix(self) -> &'static str {
        match self {
            Self::User => "user:",
            Self::Furni => "furni:",
            Self::Context => "ctx:",
            Self::Room => "room:",
        }
    }
}

/// A variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Variable {
    /// One that a box in the room makes.
    Made(ItemId),
    /// One that is there by itself, by what it is called.
    BuiltIn(String),
}

impl Variable {
    /// The variable that was stored under a name.
    #[must_use]
    pub fn stored(name: &str) -> Option<Self> {
        let name = trimmed(name);
        if let Some(called) = name.strip_prefix(BUILT_IN) {
            return Some(Self::BuiltIn(built_in::called(called).to_owned()));
        }
        let number = name.strip_prefix(MADE).unwrap_or(name);
        let number = number.parse().ok().filter(|&number: &i32| number > 0)?;
        Some(Self::Made(ItemId::new(number)))
    }

    /// The variable the client means.
    #[must_use]
    pub fn sent(name: &str) -> Option<Self> {
        let name = trimmed(name);
        if let Some(number) = name.strip_prefix(MADE) {
            return made(number);
        }
        if let Some(called) = name.strip_prefix(BUILT_IN) {
            return named(called);
        }
        if let Some(called) = built_in::numbered(name) {
            return named(called);
        }
        let holder = |holder: Holder| name.strip_prefix(holder.prefix());
        let Some(rest) = Holder::ALL.into_iter().find_map(holder).map(trimmed) else {
            return made(name);
        };
        if rest.starts_with(['@', '~']) {
            named(rest)
        } else {
            made(rest)
        }
    }

    /// Whether the client has said anything about variables.
    pub(super) fn are_sent(names: &[String]) -> bool {
        names.iter().any(|name| !name.trim().is_empty())
    }

    /// What the client calls it, if it is something of this sort that has it.
    #[must_use]
    pub fn on_the_wire(&self, holder: Holder) -> String {
        let prefix = holder.prefix();
        match self {
            Self::Made(id) => format!("{prefix}{id}"),
            Self::BuiltIn(name) if name.is_empty() => String::new(),
            Self::BuiltIn(name) => match built_in::number_of(holder, name) {
                Some(number) => number.to_owned(),
                None => format!("{prefix}{name}"),
            },
        }
    }

    /// What the client is told of some variables, any of which may not have been chosen. It is told nothing
    /// of those after the last that has.
    pub(super) fn list(variables: &[Option<(Holder, &Self)>]) -> Vec<String> {
        let names = variables.iter().map(|variable| {
            let name = variable.map(|(holder, variable)| variable.on_the_wire(holder));
            name.filter(|name| !name.is_empty())
        });
        let names: Vec<Option<String>> = names.collect();
        let last = names.iter().rposition(Option::is_some);
        let count = last.map_or(0, |last| last + 1);
        let names = names.into_iter().take(count);
        names
            .map(|name| name.unwrap_or_else(|| NONE.to_owned()))
            .collect()
    }
}

/// What it is stored as.
impl fmt::Display for Variable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Made(id) => write!(f, "{MADE}{id}"),
            Self::BuiltIn(name) => write!(f, "{BUILT_IN}{name}"),
        }
    }
}

/// The one the box with a number makes, if it is a number as the client writes them.
fn made(number: &str) -> Option<Variable> {
    let is_number = number.len() <= LONGEST_NUMBER && number.bytes().all(|b| b.is_ascii_digit());
    let number: i32 = number.parse().ok().filter(|&number| number > 0)?;
    is_number.then(|| Variable::Made(ItemId::new(number)))
}

fn named(name: &str) -> Option<Variable> {
    let name = built_in::called(name);
    (!name.is_empty()).then(|| Variable::BuiltIn(name.to_owned()))
}

/// A name without what is empty around it, as the reference implementation goes by it.
fn trimmed(name: &str) -> &str {
    name.trim_matches(|character| character <= ' ')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variables_after_the_last_that_was_chosen_are_not_listed() {
        let height = Variable::BuiltIn("@altitude".to_owned());
        let chosen = Some((Holder::Furni, &height));
        assert_eq!(Variable::list(&[chosen, None]), ["-123"]);
        assert_eq!(Variable::list(&[None, chosen]), ["n", "-123"]);
        assert_eq!(Variable::list(&[None, None]), Vec::<String>::new());
    }

    #[test]
    fn a_variable_that_belongs_to_something_else_goes_by_its_name() {
        let height = Variable::BuiltIn("@altitude".to_owned());
        assert_eq!(height.on_the_wire(Holder::Room), "room:@altitude");
    }
}
