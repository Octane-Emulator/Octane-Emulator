//! What boxes do with tables.

use super::address::{Address, Amount, Criterion, subject};
use super::{Layout, Rows};
use crate::furniture::ItemId;
use crate::furniture::wired::setup::Quantifier;
use crate::furniture::wired::variable::{Holder, Order, Subject};

/// The table a box is about, and what has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Owned {
    /// What has it.
    pub of: Holder,
    /// The box that makes it, if one was chosen.
    pub variable: Option<ItemId>,
    /// Where whatever has it comes from, by the client's number.
    pub(in crate::furniture::wired) source: i32,
}

impl Default for Owned {
    fn default() -> Self {
        Self {
            of: Holder::Room,
            variable: None,
            source: 0,
        }
    }
}

impl Owned {
    /// The table a box makes for something of some sort, which comes from a source by the client's number.
    #[must_use]
    pub fn new(of: Holder, variable: Option<ItemId>, source: i32) -> Self {
        Self {
            of,
            variable,
            source: of.source(source),
        }
    }

    /// The same, these being the pieces that were picked.
    pub(crate) fn subject(&self, items: &[ItemId]) -> Subject {
        subject(self.of, self.variable, self.source, items)
    }

    /// Whether whoever set the trigger off has it.
    const fn needs_somebody(&self) -> bool {
        matches!(self.of, Holder::User) && self.source == 0
    }
}

/// What can be done with the rows of a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Handling {
    /// One is put at the end.
    #[default]
    Append,
    /// One is put in somewhere, and all behind it move on.
    Insert,
    /// One takes the place of another, or an empty one.
    Replace,
    /// One is taken out, and all behind it move up.
    Remove,
    /// The first is.
    RemoveFirst,
    /// The last is.
    RemoveLast,
    /// Two take each other's place.
    Swap,
    /// One goes to another place, and those between move up or on.
    Move,
    /// All are taken out.
    Clear,
    /// One is taken out of its place, which is empty then.
    Empty,
    /// They come in any order.
    Shuffle,
}

impl Handling {
    const ALL: [Self; 11] = [
        Self::Append,
        Self::Insert,
        Self::Replace,
        Self::Remove,
        Self::RemoveFirst,
        Self::RemoveLast,
        Self::Swap,
        Self::Move,
        Self::Clear,
        Self::Empty,
        Self::Shuffle,
    ];

    /// The one with a number, if there is one.
    #[must_use]
    pub fn of(number: i32) -> Option<Self> {
        let number = usize::try_from(number).ok()?;
        Self::ALL.get(number).copied()
    }

    /// Its number, in the client and in the database.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Append => 0,
            Self::Insert => 1,
            Self::Replace => 2,
            Self::Remove => 3,
            Self::RemoveFirst => 4,
            Self::RemoveLast => 5,
            Self::Swap => 6,
            Self::Move => 7,
            Self::Clear => 8,
            Self::Empty => 9,
            Self::Shuffle => 10,
        }
    }

    /// Whether it can be done with rows that lie like this.
    #[must_use]
    pub const fn is_for(self, rows: Rows) -> bool {
        match rows {
            Rows::Listed => !matches!(self, Self::Empty),
            Rows::Placed => matches!(self, Self::Replace | Self::Swap | Self::Clear | Self::Empty),
        }
    }

    /// Whether a row is put in, whose numbers have to be said.
    pub(crate) const fn takes_numbers(self) -> bool {
        matches!(self, Self::Append | Self::Insert | Self::Replace)
    }

    /// Whether it is about the row in one place, or in two.
    pub(crate) const fn takes_places(self) -> (bool, bool) {
        let takes_two = matches!(self, Self::Swap | Self::Move);
        let takes_one = matches!(
            self,
            Self::Insert | Self::Replace | Self::Remove | Self::Empty
        );
        (takes_one || takes_two, takes_two)
    }
}

/// An effect that does something with the rows of tables.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Upkeep {
    /// The table, and what has it.
    pub table: Owned,
    /// What is done.
    pub handling: Handling,
    /// The place of the row it is done with.
    pub first: Address,
    /// The other place, if there is one.
    pub second: Address,
    /// The numbers of a row that is put in, by the columns. All others are zero.
    pub numbers: Vec<(i32, Amount)>,
    /// The furniture that was picked for any of it.
    pub items: Vec<ItemId>,
}

impl Upkeep {
    pub(in crate::furniture::wired) fn needs_somebody(&self) -> bool {
        self.table.needs_somebody()
            || self.first.needs_somebody()
            || self.second.needs_somebody()
            || self.numbers.iter().any(|(_, own)| own.needs_somebody())
    }

    /// The number a new row gets in some column, if anything is said of that.
    pub(crate) fn number_in(&self, column: i32) -> Option<&Amount> {
        let mut numbers = self.numbers.iter();
        numbers.find(|(own, _)| *own == column).map(|(_, own)| own)
    }
}

/// How many of the rows of a table have to be as somebody wants them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Share {
    /// All of them.
    All,
    /// One at least.
    #[default]
    Any,
    /// Not all.
    NotAll,
    /// None.
    None,
    /// Fewer than some number.
    Fewer,
    /// As many as that.
    Exactly,
    /// More.
    More,
}

impl Share {
    /// The one with a number. Any there is none for is [`Any`](Self::Any).
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            0 => Self::All,
            2 => Self::NotAll,
            3 => Self::None,
            4 => Self::Fewer,
            5 => Self::Exactly,
            6 => Self::More,
            _ => Self::Any,
        }
    }

    /// Its number.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::All => 0,
            Self::Any => 1,
            Self::NotAll => 2,
            Self::None => 3,
            Self::Fewer => 4,
            Self::Exactly => 5,
            Self::More => 6,
        }
    }

    /// Whether it goes with a number.
    pub(crate) const fn takes_number(self) -> bool {
        matches!(self, Self::Fewer | Self::Exactly | Self::More)
    }

    /// Whether so many of so many rows are enough, `number` being the one that goes with it.
    pub(crate) const fn is_met(self, met: i64, of: i64, number: i64) -> bool {
        match self {
            Self::All => met == of,
            Self::Any => met > 0,
            Self::NotAll => met < of,
            Self::None => met == 0,
            Self::Fewer => met < number,
            Self::Exactly => met == number,
            Self::More => met > number,
        }
    }
}

/// What can be asked of a table without looking at its rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum State {
    /// Whether there is nothing in it.
    #[default]
    Empty,
    /// Whether there is no room left.
    Full,
    /// How many rows there are.
    Length,
    /// How many more there is room for.
    Room,
}

impl State {
    /// The one with a number. Any there is none for is [`Empty`](Self::Empty).
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            2 => Self::Full,
            3 => Self::Length,
            4 => Self::Room,
            _ => Self::Empty,
        }
    }

    /// Its number.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Empty => 0,
            Self::Full => 2,
            Self::Length => 3,
            Self::Room => 4,
        }
    }

    /// Whether it is a number, which is compared with another.
    pub(crate) const fn is_number(self) -> bool {
        matches!(self, Self::Length | Self::Room)
    }
}

/// A condition on what is in tables. Everything on its form is remembered, whether it goes by it or not.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Survey {
    /// The table, and what has it.
    pub table: Owned,
    /// Whether it asks for the [state](Self::state) of the table, and not for rows.
    pub is_about_state: bool,
    /// Whether it looks at the row in one place only.
    pub is_about_one: bool,
    /// Where that is.
    pub place: Address,
    /// What has to be so of a row.
    pub criteria: Vec<Criterion>,
    /// Whether any of that is enough.
    pub is_any_enough: bool,
    /// For how many of the rows it has to be so.
    pub share: Share,
    /// The number that goes with that.
    pub count: Amount,
    /// What it asks about the table.
    pub state: State,
    /// How that has to compare with a number.
    pub order: Order,
    /// The number.
    pub with: Amount,
    /// Whether it has to be so of all tables.
    pub quantifier: Quantifier,
    /// The furniture that was picked for any of it.
    pub items: Vec<ItemId>,
}

/// Which of several rows is taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Which {
    /// The first.
    #[default]
    First,
    /// The last.
    Last,
    /// Any.
    Any,
}

impl Which {
    /// The one with a number. Any there is none for is [`First`](Self::First).
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            1 => Self::Last,
            2 => Self::Any,
            _ => Self::First,
        }
    }

    /// Its number.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::First => 0,
            Self::Last => 1,
            Self::Any => 2,
        }
    }
}

/// An extra that marks a row of a table, so that the boxes of the stack can go by it.
///
/// It is marked under the name of a variable that goes with the occasion, which is the place of the row then, or -1 if
/// there is no such row.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Bookmark {
    /// The table, and what has it.
    pub table: Owned,
    /// The box that makes the variable under whose name the row is marked.
    pub name: Option<ItemId>,
    /// Whether it looks for a row, and does not take the one in some place.
    pub is_search: bool,
    /// The place.
    pub place: Address,
    /// What has to be so of the row it looks for.
    pub criteria: Vec<Criterion>,
    /// Whether any of that is enough.
    pub is_any_enough: bool,
    /// Which it takes if there are several.
    pub which: Which,
    /// The furniture that was picked for any of it.
    pub items: Vec<ItemId>,
}

impl Bookmark {
    /// What there is to say of the row that is marked, beside what is in its columns.
    pub(crate) const FOUND: &str = "found";
    pub(crate) const PLACE: &str = "index";
    pub(crate) const LENGTH: &str = "length";
    pub(crate) const IS_THERE: &str = "occupied";

    /// What a client can choose of the row that is marked under this name in a table like this.
    pub(crate) fn names(name: &str, table: &Layout) -> Vec<String> {
        let [found, place] = [Self::FOUND, Self::PLACE];
        let own = [
            format!("@array.{name}.{found}"),
            format!("@array.{name}.{place}"),
            format!("{name}.{place}"),
        ];
        let columns = table.columns.iter();
        let columns = columns.map(|column| format!("{name}.{}", column.name));
        own.into_iter().chain(columns).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{Handling, Share, State, Which};

    #[test]
    fn everything_has_its_number() {
        for number in 0..=10 {
            assert_eq!(Handling::of(number).map(Handling::number), Some(number));
        }
        assert_eq!((Handling::of(11), Handling::of(-1)), (None, None));
        for number in 0..=6 {
            assert_eq!(Share::of(number).number(), number);
        }
        assert_eq!(Share::of(7), Share::Any);
        for number in [0, 2, 3, 4] {
            assert_eq!(State::of(number).number(), number);
        }
        assert_eq!(State::of(1), State::Empty);
        assert_eq!([0, 1, 2, 3].map(|n| Which::of(n).number()), [0, 1, 2, 0]);
    }

    #[test]
    fn all_of_no_rows_are_as_they_should_be() {
        assert!(Share::All.is_met(0, 0, 0));
        assert!(!Share::Any.is_met(0, 0, 0));
        assert!(!Share::NotAll.is_met(0, 0, 0));
        assert!(Share::None.is_met(0, 0, 0));
    }
}
