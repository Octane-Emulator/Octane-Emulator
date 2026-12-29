//! Boxes that find the furniture or the people that the others with them are about.
//!
//! One by itself says [what it seeks](Sought). What it finds goes with what others have found already, or
//! is all that is left of it: see [`Selector::settle`].

use std::cmp::Ordering;
use std::collections::BTreeSet;

use super::drawing;
use super::kind::SelectorKind;
use super::setup::{self, Lift, LiftWay};
use super::source::{FurniSource, Picks, Source, UserSource};
use super::variable::{Having, Holder};
use crate::furniture::ItemId;

/// A selector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selector {
    /// Whether only what has been found already can be found, and nothing else is left of that.
    pub narrows: bool,
    /// Whether it finds all but what it seeks.
    pub inverts: bool,
    /// What it seeks.
    pub seeks: Sought,
}

/// What a selector seeks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sought {
    /// Furniture in part of the room.
    FurniIn(Area),
    /// People in part of the room.
    PeopleIn(Area),
    /// Furniture on some squares around somebody or something.
    FurniNear(Surroundings),
    /// People on some squares around somebody or something.
    PeopleNear(Surroundings),
    /// Furniture like some other.
    Alike {
        /// What it is to be like. A piece stays picked though it leaves the room.
        picks: Picks,
        /// Whether it has to be in the same state as well.
        same_state: bool,
    },
    /// Furniture at some height.
    High {
        /// Below it, at it or above it.
        comparison: Comparison,
        /// The height, in hundredths.
        hundredths: u16,
    },
    /// Furniture where other furniture is.
    OnFurni {
        /// Whether it is above it.
        relation: Relation,
        /// The other furniture.
        picks: Picks,
    },
    /// People where furniture is.
    PeopleOnFurni(Picks),
    /// The furniture that was picked for it. A piece stays picked though it leaves the room.
    These(Vec<ItemId>),
    /// The furniture that came along with a signal.
    FurniSignalled,
    /// The people that came along with a signal.
    PeopleSignalled,
    /// Some sorts of people.
    Sorts(Sorts),
    /// Whoever plays a game, in the team of this number or in any if it is none.
    Players(Option<u8>),
    /// Whoever does something, or has just done so.
    Doing(Action),
    /// Whoever has one of some names, which are in small letters with tabs between them.
    Named(String),
    /// Whoever has the thing of this number in their hand.
    Holding(i32),
    /// Whoever is in a group.
    Members {
        /// Whether it is the group of this number, and not that of the room.
        is_other: bool,
        /// Its number.
        group: i32,
    },
    /// What the selectors in other stacks find.
    Elsewhere {
        /// Whether all of the stacks have to find it.
        by_all: bool,
        /// How many of the stacks chance is to pick, or none for all of them.
        count: u8,
        /// Boxes in the stacks. One stays picked though it leaves the room.
        items: Vec<ItemId>,
    },
    /// Whoever or whatever has a variable.
    Having(Having),
}

/// Part of a room, from a square to the right and down. As they are stored these can be any numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Area {
    /// The column it begins in.
    pub x: i32,
    /// The row it begins in.
    pub y: i32,
    /// How many columns there are of it.
    pub width: i32,
    /// How many rows.
    pub height: i32,
}

impl Area {
    /// The furthest it can go on a form.
    const FURTHEST: i32 = 64;

    /// The part of a room that is as near to these numbers as can be.
    #[must_use]
    pub fn new([x, y, width, height]: [i32; 4]) -> Self {
        let bounded = |number: i32| number.clamp(0, Self::FURTHEST);
        Self {
            x: bounded(x),
            y: bounded(y),
            width: bounded(width),
            height: bounded(height),
        }
    }

    /// Whether there is nothing of it, and a selector that is about it does nothing at all.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// Whether a square is in it.
    #[must_use]
    pub fn contains(self, x: u16, y: u16) -> bool {
        let is_within = |from: i32, length: i32, at: u16| {
            let along = i64::from(at) - i64::from(from);
            (0..i64::from(length)).contains(&along)
        };
        is_within(self.x, self.width, x) && is_within(self.y, self.height, y)
    }
}

/// Some squares around somebody or something.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Surroundings {
    /// Whom or what they are around.
    pub around: Source,
    /// The furniture that was picked, if they are around that. A piece stays picked though it leaves the
    /// room.
    pub items: Vec<ItemId>,
    /// Which of the squares that were drawn whoever or whatever it is stands on: so far to the right of the
    /// middle, and so far down.
    pub root: (i32, i32),
    /// The squares that were drawn, by how far they are from the middle.
    pub squares: Vec<(i32, i32)>,
}

impl Surroundings {
    /// The furthest the root can be from the middle on a form.
    const FURTHEST: i32 = 64;

    /// The squares that numbers on a form stand for.
    #[must_use]
    pub fn drawn(numbers: &[i32]) -> Vec<(i32, i32)> {
        drawing::read(numbers)
    }

    /// The numbers its squares have on a form.
    pub(super) fn drawing(&self) -> Vec<i32> {
        drawing::write(&self.squares)
    }

    /// A root as near to this as can be.
    pub(super) fn root(x: i32, y: i32) -> (i32, i32) {
        let bounded = |number: i32| number.clamp(-Self::FURTHEST, Self::FURTHEST);
        (bounded(x), bounded(y))
    }

    /// The squares it is about when whoever or whatever it is around is at some place.
    pub(crate) fn chosen(&self, at: (i32, i32)) -> impl Iterator<Item = (i32, i32)> {
        self.squares
            .iter()
            .map(move |&square| self.place(at, square))
    }

    /// All the squares it could be about then.
    pub(crate) fn all(&self, at: (i32, i32)) -> impl Iterator<Item = (i32, i32)> {
        drawing::all().map(move |square| self.place(at, square))
    }

    const fn place(&self, at: (i32, i32), (x, y): (i32, i32)) -> (i32, i32) {
        let x = at.0.saturating_add(x.saturating_sub(self.root.0));
        let y = at.1.saturating_add(y.saturating_sub(self.root.1));
        (x, y)
    }
}

/// How something is to compare with a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Comparison {
    /// There is less of it.
    Less,
    /// It is the same.
    #[default]
    Equal,
    /// There is more of it.
    Greater,
}

impl Comparison {
    /// The one the client knows by a number. Any other number is for the same.
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            0 => Self::Less,
            2 => Self::Greater,
            _ => Self::Equal,
        }
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Less => 0,
            Self::Equal => 1,
            Self::Greater => 2,
        }
    }

    /// Whether something compares like that.
    pub(crate) const fn is_met(self, by: Ordering) -> bool {
        matches!(
            (self, by),
            (Self::Less, Ordering::Less)
                | (Self::Equal, Ordering::Equal)
                | (Self::Greater, Ordering::Greater)
        )
    }
}

/// Where furniture is to be, next to other furniture on the same square.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Relation {
    /// On top of it, or further up.
    #[default]
    Above,
    /// Under it.
    Below,
    /// As high as it is, which it is itself.
    Level,
    /// Anywhere, which includes it.
    Anywhere,
}

impl Relation {
    /// The one the client knows by a number. Any other number is for what is on top.
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            1 => Self::Below,
            2 => Self::Level,
            3 => Self::Anywhere,
            _ => Self::Above,
        }
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Above => 0,
            Self::Below => 1,
            Self::Level => 2,
            Self::Anywhere => 3,
        }
    }
}

/// Some of the sorts of people there are, and one at least.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sorts(u8);

impl Sorts {
    /// Those who are at a computer themselves.
    const PLAYERS: u8 = 1;
    const PETS: u8 = 2;
    const BOTS: u8 = 4;

    /// The sorts the client has a number for. Any other number is for players.
    #[must_use]
    pub fn of(number: i32) -> Self {
        let bits = u8::try_from(number).ok();
        Self(
            bits.filter(|bits| (1..8).contains(bits))
                .unwrap_or(Self::PLAYERS),
        )
    }

    /// The number the client has for them.
    #[must_use]
    pub fn number(self) -> i32 {
        self.0.into()
    }

    pub(crate) const fn has_players(self) -> bool {
        self.0 & Self::PLAYERS != 0
    }

    pub(crate) const fn has_pets(self) -> bool {
        self.0 & Self::PETS != 0
    }

    pub(crate) const fn has_bots(self) -> bool {
        self.0 & Self::BOTS != 0
    }
}

/// Something people do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// They wave.
    Wave,
    /// They blow a kiss.
    Kiss,
    /// They laugh.
    Laugh,
    /// They respect somebody.
    Respect,
    /// They are awake.
    Awake,
    /// They are asleep.
    Asleep,
    /// They sit.
    Sit,
    /// They neither sit nor lie down.
    Stand,
    /// They lie down.
    Lie,
    /// They hold up a sign: any, or the one of this number.
    Sign(Option<u8>),
    /// They dance: any dance, or the one of this number.
    Dance(Option<u8>),
}

impl Action {
    /// The highest number of a sign.
    const LAST_SIGN: u8 = 17;
    /// The highest number of a dance.
    const LAST_DANCE: u8 = 4;

    /// The one the client knows by a number, with the sign or the dance it is to be. Any other number is for
    /// sitting.
    #[must_use]
    pub const fn of(number: i32, sign: Option<u8>, dance: Option<u8>) -> Self {
        match number {
            0 => Self::Wave,
            1 => Self::Kiss,
            2 => Self::Laugh,
            3 => Self::Respect,
            4 => Self::Awake,
            5 => Self::Asleep,
            7 => Self::Stand,
            8 => Self::Lie,
            10 => Self::Sign(sign),
            11 => Self::Dance(dance),
            _ => Self::Sit,
        }
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Wave => 0,
            Self::Kiss => 1,
            Self::Laugh => 2,
            Self::Respect => 3,
            Self::Awake => 4,
            Self::Asleep => 5,
            Self::Sit => 6,
            Self::Stand => 7,
            Self::Lie => 8,
            Self::Sign(_) => 10,
            Self::Dance(_) => 11,
        }
    }

    /// Whether somebody who does something does this: any sign and any dance will do where none is said.
    pub(crate) fn is_done_by(self, done: Self) -> bool {
        match (self, done) {
            (Self::Sign(None), Self::Sign(_)) | (Self::Dance(None), Self::Dance(_)) => true,
            _ => self == done,
        }
    }

    /// Whether the client has something people do by a number.
    #[must_use]
    pub const fn is_known(number: i32) -> bool {
        matches!(number, 0..=8 | 10 | 11)
    }

    /// The sign of a number, if there is one.
    #[must_use]
    pub fn sign(number: i32) -> Option<u8> {
        let sign = u8::try_from(number).ok();
        sign.filter(|&sign| sign <= Self::LAST_SIGN)
    }

    /// The dance of a number, if there is one.
    #[must_use]
    pub fn dance(number: i32) -> Option<u8> {
        let dance = u8::try_from(number).ok();
        dance.filter(|dance| (1..=Self::LAST_DANCE).contains(dance))
    }

    /// What somebody has chosen on a form: a sign by its number, and a dance as `dance 2`.
    pub(super) fn chosen(number: i32, text: &str) -> Self {
        let text = text.trim();
        let last = text.rsplit(' ').next().unwrap_or_default();
        Self::of(
            number,
            text.parse().ok().and_then(Self::sign),
            last.parse().ok().and_then(Self::dance),
        )
    }

    /// What says on a form which sign or dance it is to be.
    pub(super) fn text(self) -> String {
        match self {
            Self::Sign(Some(sign)) => sign.to_string(),
            Self::Dance(Some(dance)) => format!("dance {dance}"),
            _ => String::new(),
        }
    }
}

/// An extra that leaves only some of what the selectors with it have found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Filter {
    /// Whether it is about the people, and not about the furniture.
    pub of_people: bool,
    /// How many it leaves. If it is none it leaves them all.
    pub amount: u16,
    /// The number of the box that has the variable which says how many, if it is one.
    pub variable: Option<ItemId>,
    /// What has that variable.
    pub holder: Holder,
    /// Whether chance picks which furniture is left, and not the order it was found in. Of people it always
    /// does.
    pub is_random: bool,
}

impl Filter {
    /// The most it can leave.
    const MOST: i32 = 10_000;

    /// One that nobody has set.
    #[must_use]
    pub const fn new(of_people: bool) -> Self {
        Self {
            of_people,
            amount: 0,
            variable: None,
            holder: Holder::User,
            is_random: true,
        }
    }

    /// As near to this many as it can leave.
    #[must_use]
    pub fn amount(number: i32) -> u16 {
        u16::try_from(number.clamp(0, Self::MOST)).unwrap_or_default()
    }
}

impl Sought {
    /// How many stacks chance can pick for one that is about others.
    const MOST_STACKS: i32 = 20;

    /// What one seeks that nobody has set.
    pub(super) fn fresh(kind: SelectorKind) -> Self {
        match kind {
            SelectorKind::FurniIn => Self::FurniIn(Area::default()),
            SelectorKind::PeopleIn => Self::PeopleIn(Area::default()),
            SelectorKind::FurniNear => Self::FurniNear(Surroundings::default()),
            SelectorKind::PeopleNear => Self::PeopleNear(Surroundings::default()),
            SelectorKind::Alike => Self::Alike {
                picks: Picks {
                    source: FurniSource::Picked,
                    items: Vec::new(),
                },
                same_state: false,
            },
            SelectorKind::High => Self::High {
                comparison: Comparison::Equal,
                hundredths: 0,
            },
            SelectorKind::OnFurni => Self::OnFurni {
                relation: Relation::Above,
                picks: Picks::default(),
            },
            SelectorKind::PeopleOnFurni => Self::PeopleOnFurni(Picks::default()),
            SelectorKind::These => Self::These(Vec::new()),
            SelectorKind::FurniSignalled => Self::FurniSignalled,
            SelectorKind::PeopleSignalled => Self::PeopleSignalled,
            SelectorKind::Sorts => Self::Sorts(Sorts::of(1)),
            SelectorKind::Players => Self::Players(None),
            SelectorKind::Doing => Self::Doing(Action::Sit),
            SelectorKind::Named => Self::Named(String::new()),
            SelectorKind::Holding => Self::Holding(0),
            SelectorKind::Members => Self::Members {
                is_other: false,
                group: 0,
            },
            SelectorKind::Elsewhere => Self::Elsewhere {
                by_all: false,
                count: 0,
                items: Vec::new(),
            },
            SelectorKind::FurniHaving => Self::Having(Having::fresh(Holder::Furni)),
            SelectorKind::PeopleHaving => Self::Having(Having::fresh(Holder::User)),
        }
    }

    /// The kind of selector that seeks it.
    pub(super) const fn kind(&self) -> SelectorKind {
        match self {
            Self::FurniIn(_) => SelectorKind::FurniIn,
            Self::PeopleIn(_) => SelectorKind::PeopleIn,
            Self::FurniNear(_) => SelectorKind::FurniNear,
            Self::PeopleNear(_) => SelectorKind::PeopleNear,
            Self::Alike { .. } => SelectorKind::Alike,
            Self::High { .. } => SelectorKind::High,
            Self::OnFurni { .. } => SelectorKind::OnFurni,
            Self::PeopleOnFurni(_) => SelectorKind::PeopleOnFurni,
            Self::These(_) => SelectorKind::These,
            Self::FurniSignalled => SelectorKind::FurniSignalled,
            Self::PeopleSignalled => SelectorKind::PeopleSignalled,
            Self::Sorts(_) => SelectorKind::Sorts,
            Self::Players(_) => SelectorKind::Players,
            Self::Doing(_) => SelectorKind::Doing,
            Self::Named(_) => SelectorKind::Named,
            Self::Holding(_) => SelectorKind::Holding,
            Self::Members { .. } => SelectorKind::Members,
            Self::Elsewhere { .. } => SelectorKind::Elsewhere,
            Self::Having(having) if matches!(having.of, Holder::Furni) => SelectorKind::FurniHaving,
            Self::Having(_) => SelectorKind::PeopleHaving,
        }
    }

    /// A height of so many hundredths, or as near to it as there is.
    pub(super) fn hundredths(number: i32) -> u16 {
        Lift::new(LiftWay::To, number).hundredths
    }

    /// A height as it was written, in hundredths. What is no height is the floor.
    #[must_use]
    pub fn height(text: &str) -> u16 {
        let height = text.trim().parse().ok();
        height
            .filter(|height: &f64| height.is_finite())
            .map_or(0, setup::hundredths)
    }

    /// A team by its number, or any if there is no such team.
    #[must_use]
    pub fn team(number: i32) -> Option<u8> {
        let team = u8::try_from(number).ok();
        team.filter(|team| (1..=4).contains(team))
    }

    /// As near to this many stacks as chance can pick.
    #[must_use]
    pub fn stacks(number: i32) -> u8 {
        u8::try_from(number.clamp(0, Self::MOST_STACKS)).unwrap_or_default()
    }

    /// Some names as they are kept: in small letters, with a tab between each two and none after the last.
    #[must_use]
    pub fn names(text: &str) -> String {
        let text = text.replace("\r\n", "\t").replace(['\r', '\n'], "\t");
        text.to_lowercase().trim_end_matches('\t').to_owned()
    }

    /// Whether it is about what the selectors beside it find.
    pub(crate) fn is_about_found(&self) -> bool {
        match self {
            Self::OnFurni { picks, .. } | Self::PeopleOnFurni(picks) => {
                picks.source == FurniSource::Selector
            }
            Self::Having(having) if having.by_number && having.with.is_variable => {
                let what = &having.with.what;
                match what.holder {
                    Holder::Furni => what.furni.source == FurniSource::Selector,
                    Holder::User => what.users == UserSource::Selector,
                    Holder::Context | Holder::Room => false,
                }
            }
            _ => false,
        }
    }

    /// Whether it goes by whoever set the trigger off, and finds nothing if nobody did.
    pub(crate) const fn needs_somebody(&self) -> bool {
        match self {
            Self::Having(having) => {
                having.by_number && having.with.is_variable && having.with.what.needs_somebody()
            }
            _ => false,
        }
    }

    /// The furniture that has to be in the room to be picked for it.
    pub(super) const fn picks(&self) -> Option<&Picks> {
        match self {
            Self::OnFurni { picks, .. } | Self::PeopleOnFurni(picks) => Some(picks),
            Self::Having(having) => Some(&having.with.what.furni),
            _ => None,
        }
    }

    pub(super) const fn picks_mut(&mut self) -> Option<&mut Picks> {
        match self {
            Self::OnFurni { picks, .. } | Self::PeopleOnFurni(picks) => Some(picks),
            Self::Having(having) => Some(&mut having.with.what.furni),
            _ => None,
        }
    }
}

impl Selector {
    /// The same for one that seeks around somebody or something. It never finds anything further away, though
    /// it finds all but what it seeks.
    pub(crate) fn settle_near<T: Copy + Ord>(
        &self,
        found: Vec<T>,
        near: impl IntoIterator<Item = T>,
        before: &[T],
    ) -> Vec<T> {
        let found = if self.inverts {
            let near = near.into_iter();
            let mut others: Vec<T> = near.filter(|one| !found.contains(one)).collect();
            let mut seen = BTreeSet::new();
            others.retain(|&one| seen.insert(one));
            others
        } else {
            found
        };
        if self.narrows {
            let found = found.into_iter();
            return found.filter(|one| before.contains(one)).collect();
        }
        let new = found.into_iter().filter(|one| !before.contains(one));
        before.iter().copied().chain(new).collect()
    }

    /// What is found once this one has found something, where `before` was already and `all` is all it could
    /// have been.
    pub(crate) fn settle<T: Copy + Ord>(
        &self,
        found: Vec<T>,
        all: impl IntoIterator<Item = T>,
        before: &[T],
    ) -> Vec<T> {
        let is_found: BTreeSet<T> = found.iter().copied().collect();
        let was_found: BTreeSet<T> = before.iter().copied().collect();
        match (self.narrows, self.inverts) {
            (true, true) => {
                let before = before.iter().copied();
                before.filter(|one| !is_found.contains(one)).collect()
            }
            (true, false) => {
                let found = found.into_iter();
                found.filter(|one| was_found.contains(one)).collect()
            }
            (false, true) => {
                let others = all.into_iter();
                let others =
                    others.filter(|one| !is_found.contains(one) && !was_found.contains(one));
                before.iter().copied().chain(others).collect()
            }
            (false, false) => {
                let new = found.into_iter().filter(|one| !was_found.contains(one));
                before.iter().copied().chain(new).collect()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, Area, Selector, Sought};

    #[test]
    fn what_is_found_goes_with_what_was_found_before() {
        let settled = |narrows, inverts| {
            let selector = Selector {
                narrows,
                inverts,
                seeks: Sought::FurniSignalled,
            };
            selector.settle(vec![4, 2], 1..=5, &[1, 2])
        };
        assert_eq!(settled(false, false), [1, 2, 4]);
        assert_eq!(settled(false, true), [1, 2, 3, 5]);
        assert_eq!(settled(true, false), [2]);
        assert_eq!(settled(true, true), [1]);
    }

    #[test]
    fn an_area_that_is_stored_with_wild_numbers_is_no_trouble() {
        let area = Area {
            x: i32::MIN,
            y: i32::MIN,
            width: i32::MAX,
            height: i32::MAX,
        };
        assert!(!area.contains(5, 5));
        assert!(Area::new([1, 1, 2, 1]).contains(2, 1));
        assert!(!Area::new([1, 1, 2, 1]).contains(3, 1));
    }

    #[test]
    fn a_dance_is_the_last_word_and_a_sign_the_only_one() {
        assert_eq!(Action::chosen(11, " dance 3 "), Action::Dance(Some(3)));
        assert_eq!(Action::chosen(11, "dance 5"), Action::Dance(None));
        assert_eq!(Action::chosen(10, "17"), Action::Sign(Some(17)));
        assert_eq!(Action::chosen(10, "sign 3"), Action::Sign(None));
        assert_eq!(Action::chosen(9, ""), Action::Sit);
    }
}
