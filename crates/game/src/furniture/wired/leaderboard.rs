//! Boards beside variables that say who has the most of them, or the least.
//!
//! An extra that lies with boxes for variables of people has everybody in the room shown a board above some square. It ranks
//! whoever has one of those variables, be they there or not, and says which columns there are and what they are called. It
//! has nothing to do with the boards for the best scores, which are furniture.

use std::collections::BTreeMap;

use super::letters::length;
use super::variable::{Holder, Variable};
use crate::furniture::ItemId;

/// How many numbers, texts and variables a board is written down with.
const NUMBERS: usize = 19;
const TEXTS: usize = 17;
const VARIABLES: usize = 12;

/// How many numbers there have to be at least. The others came later, and are the usual ones where they are missing.
const FEWEST_NUMBERS: usize = 14;

/// How many columns there can be, and how many variables can have names of their own.
const MOST_COLUMNS: usize = 4;
const MOST_NAMES: usize = 10;

/// Which of the texts is the number that others are compared with. All the others are read by people.
const LITERAL: usize = 6;

/// What stands for no variable, and for none that comes before another.
const NONE: &str = "0";
const NONE_BETWEEN: &str = "n";

/// What stands for no column.
const NO_COLUMN: i32 = -1;

/// How long a title, a line below it, the name of a column and that of a variable can be, in the client's units.
const LONGEST_TITLE: usize = 50;
const LONGEST_LINE: usize = 80;
const LONGEST_HEAD: usize = 12;
const SHORTEST_HEAD: usize = 2;
const LONGEST_NAME: usize = 22;

/// How far beside its square a board can hang.
const FURTHEST: i32 = 32;

/// How long the numbers can be when they are written with something in between, the variables likewise, and the texts in
/// bytes.
const MOST_OF_NUMBERS: usize = 400;
const MOST_OF_VARIABLES: usize = 240;
const MOST_OF_TEXT: usize = 1_000;

/// Why a board cannot be set like that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeaderboardFault {
    /// There is something on the form that no form of the client's has.
    Form,
    /// The name of a column is too short or too long.
    ColumnName,
    /// It has no title.
    Title,
    /// Only those are to be on it who have another variable, and no such one was chosen.
    Filter,
    /// That is to be as much as one of the room, and none was chosen.
    Global,
}

impl LeaderboardFault {
    /// What whoever has set it is told: a key into the client's own texts.
    pub(super) fn text(self) -> &'static str {
        match self {
            Self::Form => "wiredfurni.error.variable_leaderboard.invalid_configuration",
            Self::ColumnName => "wiredfurni.error.variable_leaderboard.column_name_length",
            Self::Title => "wiredfurni.error.variable_leaderboard.title_required",
            Self::Filter => "wiredfurni.error.variable_leaderboard.filter_required",
            Self::Global => "wiredfurni.error.variable_leaderboard.global_operand_required",
        }
    }
}

/// What the order of a board goes by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RankedBy {
    /// The number of the variable.
    Number,
    /// When somebody got it.
    Got,
    /// When it changed last.
    Changed,
}

/// What a column says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Head {
    /// Who it is.
    Name,
    /// What the variable is for them.
    Number,
    /// When it changed last.
    Changed,
    /// When they got it.
    Got,
    /// The level it gets them to.
    Level,
    /// What the number is called.
    Caption,
}

impl Head {
    const ALL: [Self; 6] = [
        Self::Name,
        Self::Number,
        Self::Changed,
        Self::Got,
        Self::Level,
        Self::Caption,
    ];

    fn of(number: i32) -> Option<Self> {
        let number = usize::try_from(number).ok()?;
        Self::ALL.get(number).copied()
    }

    /// The number clients know it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Name => 0,
            Self::Number => 1,
            Self::Changed => 2,
            Self::Got => 3,
            Self::Level => 4,
            Self::Caption => 5,
        }
    }

    /// How wide it is unless somebody says so, by the client's number.
    const fn usual_width(self) -> i32 {
        match self {
            Self::Name => 3,
            Self::Changed | Self::Got => 1,
            Self::Caption => 2,
            Self::Number | Self::Level => 0,
        }
    }
}

/// A column of a board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardColumn {
    /// What it says.
    pub head: Head,
    /// What stands above it.
    pub name: String,
    /// How wide it is, by the client's number.
    pub width: i32,
}

/// What the number of another variable has to be for somebody to be on a board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wanted {
    /// Anything.
    Anything,
    /// This.
    Number(i64),
    /// What a variable of the room is, by the client's name for it.
    Global(String),
}

/// Who is on a board: only those who have another variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardFilter {
    /// The client's name for that variable.
    pub variable: String,
    /// What it has to be for them.
    pub wanted: Wanted,
}

/// What a board is set to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leaderboard {
    /// What stands above it.
    pub title: String,
    /// The line below that.
    pub line: String,
    /// What the order goes by, and whether the greatest or latest comes first.
    pub order: (RankedBy, bool),
    /// How many are on a page, by the client's number.
    pub page_size: i32,
    /// The columns. The first says who it is.
    pub columns: Vec<BoardColumn>,
    /// Who is on it, if that is not everybody who has the variable.
    pub filter: Option<BoardFilter>,
    /// What some variables are called on it, by the client's names for them.
    pub names: BTreeMap<String, String>,
    /// The square it hangs above, which may be on no floor.
    pub tile: (i32, i32),
    /// How far beside it, and how high, in the client's units.
    pub offset: i32,
    /// See `offset`.
    pub altitude: i32,
}

/// The client's name for a variable that something of this sort is to have, whichever way it was written. One that names
/// something else stays as it is.
fn name_of(holder: Holder, written: &str) -> String {
    let written = written.trim_matches(|sign| sign <= ' ');
    if matches!(written, "" | NONE | NONE_BETWEEN) {
        return NONE.to_owned();
    }
    let is_of_others = Holder::named(written).is_some_and(|other| other != holder);
    match Variable::sent(written) {
        Some(variable @ Variable::Made(_)) if !is_of_others => variable.on_the_wire(holder),
        _ => written.to_owned(),
    }
}

/// The box whose variable a client means that something of this sort has.
pub(crate) fn box_of(holder: Holder, name: &str) -> Option<ItemId> {
    let name = name_of(holder, name);
    let is_of_it = Holder::named(&name) == Some(holder);
    match Variable::sent(&name) {
        Some(Variable::Made(id)) if is_of_it => Some(id),
        _ => None,
    }
}

/// A number the way a client writes one: without anything before it that says nothing.
fn plain_number(text: &str) -> Option<i64> {
    let number: i64 = text.parse().ok()?;
    (number.to_string() == text).then_some(number)
}

impl Leaderboard {
    /// One on a square that nobody has set.
    fn unset((x, y): (i32, i32)) -> Self {
        let column = |head: Head, name: &str| BoardColumn {
            head,
            name: name.to_owned(),
            width: head.usual_width(),
        };
        Self {
            title: String::new(),
            line: String::new(),
            order: (RankedBy::Number, true),
            page_size: 0,
            columns: vec![
                column(Head::Name, "Username"),
                column(Head::Number, "Value"),
            ],
            filter: None,
            names: BTreeMap::new(),
            tile: (x, y),
            offset: 0,
            altitude: 0,
        }
    }

    /// The numbers on the form of one that nobody has set.
    pub(super) fn usual_numbers(tile: (i32, i32)) -> Vec<i32> {
        Self::unset(tile).numbers()
    }

    /// One that somebody sets with these numbers, texts and variables on the form. An old client has the variables among
    /// the texts.
    pub(super) fn on_a_form(
        numbers: &[i32],
        text: &str,
        variables: &[String],
    ) -> Result<(Self, Vec<String>), LeaderboardFault> {
        let texts: Vec<&str> = text.split('\t').collect();
        let (texts, variables): (&[&str], Vec<String>) = match texts.split_at_checked(TEXTS) {
            _ if text.is_empty() => return Err(LeaderboardFault::Form),
            Some((texts, [])) if variables.len() <= VARIABLES => {
                let said = |name: &String| match name.as_str() {
                    "" | NONE_BETWEEN => NONE.to_owned(),
                    name => name.to_owned(),
                };
                let mut named: Vec<String> = variables.iter().map(said).collect();
                named.resize(VARIABLES, NONE.to_owned());
                (texts, named)
            }
            Some((texts, named)) if named.len() == VARIABLES => {
                (texts, named.iter().map(|&name| name.to_owned()).collect())
            }
            _ => return Err(LeaderboardFault::Form),
        };
        let board = Self::read(numbers, &texts.join("\t"), &variables)?;
        Ok((board, variables))
    }

    /// The same texts with each that people read put into other words.
    #[must_use]
    pub fn worded(text: &str, word: impl Fn(&str) -> String) -> String {
        let texts = text.split('\t').enumerate();
        let texts = texts.map(|(index, text)| {
            if index == LITERAL || index >= TEXTS {
                text.to_owned()
            } else {
                word(text)
            }
        });
        texts.collect::<Vec<_>>().join("\t")
    }

    /// One that is written down like this.
    ///
    /// # Errors
    ///
    /// The [`LeaderboardFault`], which is the first there is of them.
    pub fn read(
        numbers: &[i32],
        text: &str,
        variables: &[String],
    ) -> Result<Self, LeaderboardFault> {
        let wrong = LeaderboardFault::Form;
        let texts: Vec<&str> = text.split('\t').collect();
        let is_whole = numbers.len() >= FEWEST_NUMBERS
            && variables.len() >= VARIABLES
            && variables.iter().all(|name| !name.is_empty())
            && texts.len() == TEXTS;
        if !is_whole {
            return Err(wrong);
        }
        let number = |index: usize| numbers.get(index).copied().unwrap_or_default();
        let said = |index: usize| texts.get(index).copied().unwrap_or_default();
        let chosen = |index: usize| variables.get(index).map_or(NONE, String::as_str);

        let order = order_of(number(0)).ok_or(wrong)?;
        let count = usize::try_from(number(1)).ok();
        let count = count.filter(|count| (1..=MOST_COLUMNS).contains(count));
        let count = count.ok_or(wrong)?;
        let flags = [number(6), number(7), number(8)];
        let given_names = usize::try_from(number(9)).ok();
        let given_names = given_names.filter(|&names| names <= MOST_NAMES);
        let given_names = given_names.ok_or(wrong)?;
        let page_size = number(18);
        if flags.iter().any(|flag| !(0..=1).contains(flag)) || !(0..=2).contains(&page_size) {
            return Err(wrong);
        }
        let columns = columns(numbers, &texts, count)?;

        let (title, line) = (said(0), said(1));
        if title.is_empty() {
            return Err(LeaderboardFault::Title);
        }
        if length(title) > LONGEST_TITLE || length(line) > LONGEST_LINE {
            return Err(wrong);
        }
        let filtered = (
            name_of(Holder::User, chosen(0)),
            name_of(Holder::Room, chosen(1)),
        );
        let filter = filter(flags.map(|flag| flag == 1), filtered, said(LITERAL))?;
        let mut names = BTreeMap::new();
        for index in 0..given_names {
            let variable = name_of(Holder::User, chosen(2 + index));
            let name = said(7 + index);
            let is_name = variable != NONE && (1..=LONGEST_NAME).contains(&length(name));
            if !is_name || names.insert(variable, name.to_owned()).is_some() {
                return Err(wrong);
            }
        }
        let offset = number(12);
        if !(-FURTHEST..=FURTHEST).contains(&offset) {
            return Err(wrong);
        }
        let board = Self {
            title: title.to_owned(),
            line: line.to_owned(),
            order,
            page_size,
            columns,
            filter,
            names,
            tile: (number(10), number(11)),
            offset,
            altitude: number(13),
        };
        if board.fits() { Ok(board) } else { Err(wrong) }
    }

    /// Whether there is room for all of it where it is written down.
    fn fits(&self) -> bool {
        let numbers = self.numbers();
        let numbers = numbers.iter().map(|number| number.to_string().len() + 1);
        let variables = self.variables();
        let variables = variables.iter().map(|name| length(name) + 1);
        numbers.sum::<usize>() <= MOST_OF_NUMBERS + 1
            && variables.sum::<usize>() <= MOST_OF_VARIABLES + 1
            && self.text().len() <= MOST_OF_TEXT
    }

    /// Its numbers as they are written down.
    #[must_use]
    pub fn numbers(&self) -> Vec<i32> {
        let count = |count: usize| i32::try_from(count).unwrap_or(i32::MAX);
        let column = |index: usize| self.columns.get(index);
        let (does_filter, compares, by_global) = match &self.filter {
            None => (false, false, false),
            Some(filter) => (
                true,
                filter.wanted != Wanted::Anything,
                matches!(filter.wanted, Wanted::Global(_)),
            ),
        };
        let mut numbers = Vec::with_capacity(NUMBERS);
        numbers.extend([order_number(self.order), count(self.columns.len())]);
        let heads = (0..MOST_COLUMNS).map(column);
        numbers.extend(heads.map(|column| column.map_or(NO_COLUMN, |own| own.head.number())));
        numbers.extend([does_filter, compares, by_global].map(i32::from));
        numbers.extend([
            count(self.names.len()),
            self.tile.0,
            self.tile.1,
            self.offset,
            self.altitude,
        ]);
        let widths = (0..MOST_COLUMNS).map(column);
        numbers.extend(widths.map(|column| column.map_or(0, |own| own.width)));
        numbers.push(self.page_size);
        numbers
    }

    /// The variables on it.
    #[must_use]
    pub fn variables(&self) -> Vec<String> {
        let none = || NONE.to_owned();
        let filter = self.filter.as_ref();
        let own = filter.map_or_else(none, |filter| filter.variable.clone());
        let global = match filter.map(|filter| &filter.wanted) {
            Some(Wanted::Global(name)) => name.clone(),
            _ => none(),
        };
        let mut variables = vec![own, global];
        variables.extend(self.names.keys().cloned());
        variables.resize(VARIABLES, none());
        variables
    }

    /// Its texts, one after the other.
    #[must_use]
    pub fn text(&self) -> String {
        let mut texts = vec![self.title.clone(), self.line.clone()];
        texts.extend(self.columns.iter().map(|column| column.name.clone()));
        texts.resize(LITERAL, String::new());
        texts.push(match self.filter.as_ref().map(|filter| &filter.wanted) {
            Some(Wanted::Number(number)) => number.to_string(),
            _ => String::new(),
        });
        texts.extend(self.names.values().cloned());
        texts.resize(TEXTS, String::new());
        texts.join("\t")
    }

    /// Whether any column says this.
    pub(crate) fn has(&self, head: Head) -> bool {
        self.columns.iter().any(|column| column.head == head)
    }

    /// What a variable is called on a board that does not say so: its name in words that begin with capitals.
    pub(crate) fn suggested(name: &str) -> String {
        let words =
            name.split(|sign: char| matches!(sign, '_' | '-') || sign.is_ascii_whitespace());
        let words = words.filter(|word| !word.is_empty()).map(|word| {
            let word = word.to_lowercase();
            let mut letters = word.chars();
            let first = letters.next().map(|first| {
                let mut capital = first.to_uppercase();
                match (capital.next(), capital.next()) {
                    (Some(capital), None) => capital,
                    _ => first,
                }
            });
            first.into_iter().chain(letters).collect::<String>()
        });
        let words: Vec<String> = words.collect();
        if words.is_empty() {
            "Variable".to_owned()
        } else {
            words.join(" ")
        }
    }
}

/// What the order goes by that has a number, and whether the greatest comes first.
const fn order_of(number: i32) -> Option<(RankedBy, bool)> {
    Some(match number {
        0 => (RankedBy::Number, true),
        1 => (RankedBy::Number, false),
        2 => (RankedBy::Got, false),
        3 => (RankedBy::Got, true),
        4 => (RankedBy::Changed, false),
        5 => (RankedBy::Changed, true),
        _ => return None,
    })
}

/// The number of an order.
pub(crate) const fn order_number(order: (RankedBy, bool)) -> i32 {
    match order {
        (RankedBy::Number, true) => 0,
        (RankedBy::Number, false) => 1,
        (RankedBy::Got, false) => 2,
        (RankedBy::Got, true) => 3,
        (RankedBy::Changed, false) => 4,
        (RankedBy::Changed, true) => 5,
    }
}

/// The columns that some numbers and texts say, each only once and the names of people first.
fn columns(
    numbers: &[i32],
    texts: &[&str],
    count: usize,
) -> Result<Vec<BoardColumn>, LeaderboardFault> {
    let mut columns: Vec<BoardColumn> = Vec::with_capacity(count);
    for index in 0..count {
        let head = numbers.get(2 + index).and_then(|&head| Head::of(head));
        let head = head.filter(|&head| columns.iter().all(|other| other.head != head));
        let head = head.ok_or(LeaderboardFault::Form)?;
        let name = texts.get(2 + index).copied().unwrap_or_default();
        if !(SHORTEST_HEAD..=LONGEST_HEAD).contains(&length(name)) {
            return Err(LeaderboardFault::ColumnName);
        }
        let width = numbers.get(14 + index).copied();
        let width = width.filter(|width| (0..=3).contains(width));
        columns.push(BoardColumn {
            head,
            name: name.to_owned(),
            width: width.unwrap_or_else(|| head.usual_width()),
        });
    }
    let is_of_people = columns
        .first()
        .is_some_and(|first| first.head == Head::Name);
    if is_of_people {
        Ok(columns)
    } else {
        Err(LeaderboardFault::Form)
    }
}

/// Who is to be on a board, by whether not everybody is, whether a number is compared and whether that is with one of the
/// room, the two variables that were chosen, and the number that was typed.
fn filter(
    [does_filter, compares, by_global]: [bool; 3],
    (variable, global): (String, String),
    literal: &str,
) -> Result<Option<BoardFilter>, LeaderboardFault> {
    let (has_variable, has_global) = (variable != NONE, global != NONE);
    let is_silent = !has_global && !by_global && literal.is_empty();
    if !does_filter {
        let is_fine = !has_variable && !compares && is_silent;
        return if is_fine {
            Ok(None)
        } else {
            Err(LeaderboardFault::Form)
        };
    }
    if !has_variable {
        return Err(LeaderboardFault::Filter);
    }
    let wanted = match (compares, by_global) {
        (false, _) if is_silent => Wanted::Anything,
        (true, true) if !has_global => return Err(LeaderboardFault::Global),
        (true, true) if literal.is_empty() => Wanted::Global(global),
        (true, false) if !has_global => {
            Wanted::Number(plain_number(literal).ok_or(LeaderboardFault::Form)?)
        }
        _ => return Err(LeaderboardFault::Form),
    };
    Ok(Some(BoardFilter { variable, wanted }))
}

#[cfg(test)]
mod tests {
    use super::{Holder, Leaderboard, box_of, name_of};

    #[test]
    fn a_variable_goes_by_one_name_however_it_was_written() {
        for written in ["12", "custom:12", "user:12", " 12 "] {
            assert_eq!(name_of(Holder::User, written), "user:12");
        }
        for none in ["", "n", "0", " "] {
            assert_eq!(name_of(Holder::User, none), "0");
        }
        for other in ["furni:12", "-125", "user:@position_x", "x"] {
            assert_eq!(name_of(Holder::User, other), other);
            assert_eq!(box_of(Holder::User, other), None);
        }
    }

    #[test]
    fn a_variable_is_called_by_its_name_in_words() {
        let names = ["coins_won", "XP__of-DAY", "_", ""].map(Leaderboard::suggested);
        assert_eq!(names, ["Coins Won", "Xp Of Day", "Variable", "Variable"]);
    }
}
