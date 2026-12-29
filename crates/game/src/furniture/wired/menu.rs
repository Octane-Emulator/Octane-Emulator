//! The buttons that boxes put in a menu of their own, about people or about furniture.
//!
//! Each such box is one button of the room. It says on whom or on what it is there, and in which cases: up to three
//! [clauses](Clause) about variables have to hold for it to be seen, and up to three more for it to work.

use super::letters::length;
use super::source::UserSource;
use super::variable::{Holder, Order, Variable};

/// How many numbers there are on the form of such a box.
pub(super) const NUMBERS: usize = 50;

/// How many variables, and as many sources of people that go with them.
pub(super) const VARIABLES: usize = 12;

/// How many numbers a clause has.
const CLAUSE: usize = 7;

/// How many clauses there are about either whether it is seen or whether it works.
const CLAUSES: usize = 3;

/// The numbers on the form that say on what the button is.
const FLOOR: usize = 43;
const WALL: usize = 44;
const PLAYERS: usize = 45;
const PETS: usize = 46;
const BOTS: usize = 47;
const WHOSE_PLAYERS: usize = 48;
const WHOSE_PETS: usize = 49;

/// What the numbers of a clause are that nobody has filled in: that somebody has a variable, or that its number is the
/// same as one of the room's.
const ANY: [i32; CLAUSE] = [0, 0, 1, 1, 0, 0, -10];

/// The numbers of the form of a box that nobody has set.
pub(super) const USUAL: [i32; NUMBERS] = usual();

#[expect(
    clippy::indexing_slicing,
    reason = "it is worked out while this is compiled, and would not be if it went too far"
)]
const fn usual() -> [i32; NUMBERS] {
    let mut numbers = [0; NUMBERS];
    numbers[0] = 1;
    let mut clause = 0;
    while clause < 2 * CLAUSES {
        let mut at = 0;
        while at < CLAUSE {
            numbers[1 + clause * CLAUSE + at] = ANY[at];
            at += 1;
        }
        clause += 1;
    }
    let mut ticked = FLOOR;
    while ticked <= BOTS {
        numbers[ticked] = 1;
        ticked += 1;
    }
    numbers
}

/// A button that a box puts in a menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    /// The name triggers know it by. Without one it is not there.
    pub name: String,
    /// What is written on it.
    pub label: String,
    /// All that is chosen on the form, as the client has it.
    pub numbers: [i32; NUMBERS],
    /// The variables its clauses are about, two for each.
    pub variables: [Option<Variable>; VARIABLES],
    /// Whose those are if people have them.
    pub users: [UserSource; VARIABLES],
}

impl Default for Button {
    fn default() -> Self {
        Self {
            name: String::new(),
            label: String::new(),
            numbers: USUAL,
            variables: [const { None }; VARIABLES],
            users: [UserSource::Trigger; VARIABLES],
        }
    }
}

/// Something that has to hold for a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Clause<'a> {
    /// What it asks.
    pub asks: Asks<'a>,
    /// The variable, what sort of thing has it, and who if people do.
    pub what: Asked<'a>,
}

/// A variable a clause is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Asked<'a> {
    /// Which it is, if any was chosen.
    pub variable: Option<&'a Variable>,
    /// What has it, by the client's number.
    pub holder: i32,
    /// Whether whoever looks at the menu has it, or whoever was clicked.
    pub users: UserSource,
}

/// What a clause asks of a variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asks<'a> {
    /// Whether something has it.
    Has,
    /// Whether it does not.
    HasNot,
    /// Whether its number compares with another in some way. There is no such way for some numbers of the client's.
    Compares(Option<Order>, Against<'a>),
    /// Something there is no such thing as.
    Nothing,
}

/// What the number of a variable is compared with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Against<'a> {
    /// A number.
    Number(i32),
    /// That of another variable.
    Variable(Asked<'a>),
    /// Something there is no such thing as.
    Nothing,
}

/// Whether a button is seen, or whether it works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum About {
    /// Whether it is seen.
    Seen,
    /// Whether it works.
    Working,
}

/// The players a button is there for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Whose {
    /// All.
    All,
    /// Those in the same team as whoever looks at it.
    SameTeam,
    /// All but them.
    Others,
    /// Only they themselves.
    Own,
    /// Those in another team than theirs.
    OtherTeams,
}

/// Why a button is none there can be, or why one that was chosen is not there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuFault {
    /// It has a name that cannot be one.
    Name,
    /// There is nothing on it, or something that cannot be.
    Label,
    /// It is on nothing, or on something there is not.
    Target,
    /// There is another by that name in the same menu.
    TwiceThere,
    /// One of its clauses cannot be asked.
    Clause,
    /// A trigger is to wait for one that is not there.
    NoSuchButton,
}

impl MenuFault {
    /// What whoever has filled in the form is told: a key into the client's own texts.
    pub(super) const fn text(self) -> &'static str {
        match self {
            Self::Name => "wiredfurni.error.context_menu.invalid_id",
            Self::Label => "wiredfurni.error.context_menu.invalid_text",
            Self::Target => "wiredfurni.error.context_menu.invalid_restrictions",
            Self::TwiceThere => "wiredfurni.error.context_menu.duplicate_id",
            Self::Clause => "wiredfurni.error.context_menu.invalid_predicate",
            Self::NoSuchButton => "wiredfurni.error.context_menu.invalid_item",
        }
    }
}

impl Button {
    /// The longest name, and the longest label in the client's units.
    const LONGEST_NAME: usize = 32;
    const LONGEST_LABEL: usize = 100;

    /// How many buttons a menu has at most.
    pub(crate) const MOST: usize = 50;

    /// What is on some form: its name and its label with a tab between them, and the numbers as far as there are any.
    #[must_use]
    pub fn on_form(text: &str, numbers: &[i32]) -> Self {
        let (name, label) = text.split_once('\t').unwrap_or((text, ""));
        let mut all = USUAL;
        for (number, sent) in all.iter_mut().zip(numbers) {
            *number = *sent;
        }
        Self {
            name: name.to_owned(),
            label: label.to_owned(),
            numbers: all,
            ..Self::default()
        }
    }

    /// Its name and its label, as they are on the form.
    #[must_use]
    pub fn text(&self) -> String {
        format!("{}\t{}", self.name, self.label)
    }

    fn number(&self, index: usize) -> i32 {
        self.numbers.get(index).copied().unwrap_or_default()
    }

    fn is_ticked(&self, index: usize) -> bool {
        self.number(index) == 1
    }

    /// Whether it is there at all.
    #[must_use]
    pub const fn is_there(&self) -> bool {
        !self.name.is_empty()
    }

    /// Whether it is in the menu about people, and not in that about furniture.
    #[must_use]
    pub fn is_for_people(&self) -> bool {
        self.number(0) != 0
    }

    /// Whether it is on what hangs on walls, or on what stands on the floor.
    pub(crate) fn is_on_furniture(&self, hangs: bool) -> bool {
        self.is_ticked(if hangs { WALL } else { FLOOR })
    }

    /// The players it is on, if it is on any.
    pub(crate) fn on_players(&self) -> Option<Whose> {
        self.is_ticked(PLAYERS)
            .then(|| match self.number(WHOSE_PLAYERS) {
                1 => Whose::SameTeam,
                2 => Whose::Others,
                3 => Whose::Own,
                4 => Whose::OtherTeams,
                _ => Whose::All,
            })
    }

    /// Whether it is on a pet, that belongs to whoever looks at it or not.
    pub(crate) fn is_on_pet(&self, is_theirs: bool) -> bool {
        self.is_ticked(PETS)
            && match self.number(WHOSE_PETS) {
                1 => is_theirs,
                2 => !is_theirs,
                _ => true,
            }
    }

    /// Whether it is on bots.
    pub(crate) fn is_on_bots(&self) -> bool {
        self.is_ticked(BOTS)
    }

    /// The clauses that have to hold for it to be seen, or to work.
    pub(crate) fn clauses(&self, about: About) -> impl Iterator<Item = Clause<'_>> {
        let first = match about {
            About::Seen => 0,
            About::Working => 1,
        };
        (0..CLAUSES).filter_map(move |index| self.clause(first + 2 * index))
    }

    /// The clause in some place, those for being seen and for working being in turns, unless it is left out.
    fn clause(&self, place: usize) -> Option<Clause<'_>> {
        let numbers = self.numbers.get(1 + place * CLAUSE..)?;
        let &[
            is_there,
            asks,
            holder,
            order,
            is_variable,
            number,
            other,
            ..,
        ] = numbers
        else {
            return None;
        };
        let asked = |slot: usize, holder: i32| Asked {
            variable: self.variables.get(slot).and_then(Option::as_ref),
            holder,
            users: self.users.get(slot).copied().unwrap_or_default(),
        };
        let against = match is_variable {
            0 => Against::Number(number),
            1 => Against::Variable(asked(2 * place + 1, other)),
            _ => Against::Nothing,
        };
        (is_there != 0).then(|| Clause {
            asks: match asks {
                0 => Asks::Has,
                1 => Asks::HasNot,
                2 => {
                    let is_known = (0..=5).contains(&order);
                    Asks::Compares(is_known.then(|| Order::sent(order)), against)
                }
                _ => Asks::Nothing,
            },
            what: asked(2 * place, holder),
        })
    }

    /// The variables, each with what sort of thing has it.
    pub(super) fn named(&self) -> [Option<(Holder, &Variable)>; VARIABLES] {
        std::array::from_fn(|slot| {
            // Each clause says of the first of its two what has it in its third number, and of the other in its last.
            let number = 1 + slot.div_euclid(2) * CLAUSE + if slot % 2 == 0 { 2 } else { 6 };
            let holder = Holder::sent(self.number(number));
            Some((holder, self.variables.get(slot)?.as_ref()?))
        })
    }

    /// The same with only the sources of people there are for its menu.
    #[must_use]
    pub fn settled(mut self) -> Self {
        let is_for_people = self.is_for_people();
        for users in &mut self.users {
            if !is_for_people || *users != UserSource::Clicked {
                *users = UserSource::Trigger;
            }
        }
        self
    }

    /// Whether there can be such a button, whatever its clauses are about.
    ///
    /// # Errors
    ///
    /// What is wrong with it.
    pub fn check(&self) -> Result<(), MenuFault> {
        let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
        if self.name.len() > Self::LONGEST_NAME || !self.name.bytes().all(is_plain) {
            return Err(MenuFault::Name);
        }
        let is_blank = self.label.chars().all(|c| c <= ' ');
        if (self.is_there() && is_blank)
            || length(&self.label) > Self::LONGEST_LABEL
            || self.label.contains(['\t', '\r', '\n'])
        {
            return Err(MenuFault::Label);
        }
        let mut ticks = [0].into_iter().chain(FLOOR..=BOTS);
        let are_sound = ticks.all(|index| matches!(self.number(index), 0 | 1))
            && (0..=4).contains(&self.number(WHOSE_PLAYERS))
            && (0..=2).contains(&self.number(WHOSE_PETS));
        let mut targets = if self.is_for_people() {
            PLAYERS..=BOTS
        } else {
            FLOOR..=WALL
        };
        if are_sound && targets.any(|index| self.is_ticked(index)) {
            Ok(())
        } else {
            Err(MenuFault::Target)
        }
    }

    /// Whether it is the same button as another to whoever clicks it.
    pub(super) fn is_same_as(&self, other: &Self) -> bool {
        self.is(other.is_for_people(), &other.name)
    }

    /// Whether it is there under this name, in this menu.
    pub(super) fn is(&self, is_for_people: bool, name: &str) -> bool {
        self.is_there() && self.is_for_people() == is_for_people && self.name == name
    }
}

impl Asked<'_> {
    /// What sort of thing has it, where the client's number stands for one that a menu can be about.
    pub(crate) const fn holder(&self) -> Option<Holder> {
        match self.holder {
            0 => Some(Holder::Furni),
            1 => Some(Holder::User),
            -10 => Some(Holder::Room),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        About, Against, Asks, BOTS, Button, FLOOR, MenuFault, NUMBERS, PETS, PLAYERS, USUAL, WALL,
    };
    use crate::furniture::wired::source::UserSource;
    use crate::furniture::wired::variable::Order;

    fn with(numbers: &[(usize, i32)]) -> Button {
        let mut all = USUAL;
        for &(index, number) in numbers {
            if let Some(slot) = all.get_mut(index) {
                *slot = number;
            }
        }
        Button::on_form("wave\tWave", &all)
    }

    #[test]
    fn a_form_nobody_has_filled_in_is_for_people_and_asks_nothing() {
        let button = Button::on_form("", &[]);
        assert_eq!(button, Button::default());
        assert!(button.is_for_people());
        assert!(!button.is_there());
        assert_eq!(button.text(), "\t");
        assert_eq!(button.clauses(About::Seen).count(), 0);
        assert_eq!(button.check(), Ok(()), "it can be there without a name");
        assert_eq!(USUAL.len(), NUMBERS);
        assert_eq!(USUAL.get(1..8), Some(&[0, 0, 1, 1, 0, 0, -10][..]));
    }

    #[test]
    fn what_is_too_much_on_a_form_is_left_out() {
        let numbers = [0; 60];
        assert_eq!(Button::on_form("a\tb\tc", &numbers).numbers, [0; NUMBERS]);
        assert_eq!(Button::on_form("a\tb\tc", &[]).label, "b\tc");
    }

    #[test]
    fn the_first_thing_that_is_wrong_is_told() {
        let checked = |text: &str| Button::on_form(text, &[]).check();
        assert_eq!(checked("no spaces\t"), Err(MenuFault::Name));
        assert_eq!(
            checked(&format!("{}\tText", "a".repeat(33))),
            Err(MenuFault::Name)
        );
        assert_eq!(checked(&format!("{}\tText", "a".repeat(32))), Ok(()));
        assert_eq!(checked("wave\t "), Err(MenuFault::Label));
        assert_eq!(
            checked(&format!("wave\t{}", "x".repeat(101))),
            Err(MenuFault::Label)
        );
        assert_eq!(checked("wave\ta\tb"), Err(MenuFault::Label));
        assert_eq!(checked("wave\ta\nb"), Err(MenuFault::Label));
        for wrong in [(0, 2), (FLOOR, 2), (48, 5), (49, 3), (48, -1)] {
            assert_eq!(with(&[wrong]).check(), Err(MenuFault::Target), "{wrong:?}");
        }
        let nobody = with(&[(PLAYERS, 0), (PETS, 0), (BOTS, 0)]);
        assert_eq!(nobody.check(), Err(MenuFault::Target));
        let nothing = with(&[(0, 0), (FLOOR, 0), (WALL, 0)]);
        assert_eq!(nothing.check(), Err(MenuFault::Target));
        assert_eq!(
            with(&[(0, 0), (PLAYERS, 0), (PETS, 0), (BOTS, 0)]).check(),
            Ok(())
        );
    }

    #[test]
    fn clauses_are_in_turns_for_being_seen_and_for_working() {
        // The second for being seen, and the first for working.
        let mut button = with(&[(15, 1), (16, 2), (18, 5), (19, 1), (8, 1), (9, 1)]);
        button.users = [UserSource::Clicked; 12];
        let seen: Vec<_> = button.clauses(About::Seen).collect();
        assert_eq!(seen.len(), 1);
        assert!(matches!(
            seen.first().map(|clause| clause.asks),
            Some(Asks::Compares(Some(Order::AtLeast), Against::Variable(_)))
        ));
        let working: Vec<_> = button.clauses(About::Working).collect();
        assert_eq!(
            working.first().map(|clause| clause.asks),
            Some(Asks::HasNot)
        );
    }

    #[test]
    fn a_menu_about_furniture_knows_only_who_looks_at_it() {
        let mut button = with(&[]);
        button.users = [UserSource::Clicked; 12];
        assert_eq!(button.clone().settled().users, [UserSource::Clicked; 12]);
        button.users = [UserSource::Selector; 12];
        assert_eq!(button.settled().users, [UserSource::Trigger; 12]);
        let mut about_furniture = with(&[(0, 0)]);
        about_furniture.users = [UserSource::Clicked; 12];
        assert_eq!(about_furniture.settled().users, [UserSource::Trigger; 12]);
    }
}
