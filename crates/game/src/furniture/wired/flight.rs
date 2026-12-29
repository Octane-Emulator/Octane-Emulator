//! How furniture gets to where it is moved: along a curve, or thrown.

use super::source::{FurniSource, Picks, UserSource};
use super::variable::{Holder, Subject, Variable};
use crate::floor::{Direction, Position};
use crate::furniture::{Facings, ItemId};

/// The strongest a piece jumps, up or down.
const STRONGEST: i32 = 1_000;

/// The curve furniture slides along.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Curve {
    /// Its shape.
    pub shape: Shape,
    /// How much of it there is, in hundredths. A jump has a strength instead.
    pub intensity: u8,
    /// How high a jump is, or how deep one below zero.
    pub strength: i16,
    /// Whether a variable says how high it is.
    pub is_variable: bool,
    /// Which variable that is, if one was chosen.
    pub variable: Option<Variable>,
    /// What has it.
    pub holder: Holder,
    /// The people who have it, if it is theirs.
    pub users: UserSource,
    /// The furniture that has it, if it is furniture's. It is found as [`FurniSource::SecondPicks`] where it
    /// was picked.
    pub furni: Picks,
}

/// The shape of a [`Curve`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// It goes the same way at the same pace.
    Straight,
    /// It sets out slowly.
    EaseIn,
    /// It arrives slowly.
    EaseOut,
    /// It does both.
    EaseInOut,
    /// It bounces where it arrives.
    Bounce,
    /// It swings to and fro there.
    Elastic,
    /// It drops there.
    Drop,
    /// It goes there in a bow.
    Jump,
}

impl Shape {
    const ALL: [Self; 8] = [
        Self::Straight,
        Self::EaseIn,
        Self::EaseOut,
        Self::EaseInOut,
        Self::Bounce,
        Self::Elastic,
        Self::Drop,
        Self::Jump,
    ];

    /// The shape with the number nearest to one the client knows shapes by.
    #[must_use]
    pub fn of(number: i32) -> Self {
        if number < 0 {
            return Self::Straight;
        }
        let mut shapes = Self::ALL.into_iter();
        let shape = shapes.find(|shape| shape.number() == number);
        shape.unwrap_or(Self::Jump)
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Straight => 0,
            Self::EaseIn => 1,
            Self::EaseOut => 2,
            Self::EaseInOut => 3,
            Self::Bounce => 4,
            Self::Elastic => 5,
            Self::Drop => 6,
            Self::Jump => 7,
        }
    }
}

impl Curve {
    /// The strength of a jump unless somebody says otherwise.
    pub const USUAL_STRENGTH: i32 = 80;

    /// The intensity of any other curve unless somebody says otherwise.
    pub const USUAL_INTENSITY: i32 = 100;

    /// A curve of some shape, with an intensity and a strength as near to these numbers as can be.
    #[must_use]
    pub fn new(shape: Shape, intensity: i32, strength: i32) -> Self {
        let strength = strength.clamp(-STRONGEST, STRONGEST);
        Self {
            shape,
            intensity: u8::try_from(intensity.clamp(0, 100)).unwrap_or_default(),
            strength: i16::try_from(strength).unwrap_or_default(),
            is_variable: false,
            variable: None,
            holder: Holder::default(),
            users: UserSource::default(),
            furni: Picks::default(),
        }
    }

    /// What says how high a jump is, if a variable does.
    pub(crate) fn height_by(&self) -> Option<Subject> {
        let is_variable = self.is_variable && self.shape == Shape::Jump;
        is_variable.then(|| Subject {
            variable: self.variable.clone(),
            holder: self.holder,
            furni: self.furni.clone(),
            users: self.users,
            cell: None,
        })
    }

    /// The same with a jump as high as a variable says, or as near to that as can be.
    #[must_use]
    pub(crate) fn as_high_as(&self, strength: i32) -> Self {
        let strength = strength.clamp(-STRONGEST, STRONGEST);
        Self {
            strength: i16::try_from(strength).unwrap_or_default(),
            ..self.clone()
        }
    }

    /// How a piece is to move that slides along it.
    #[must_use]
    pub fn bend(&self) -> Bend {
        Bend {
            shape: self.shape,
            amount: if self.shape == Shape::Jump {
                self.strength
            } else {
                self.intensity.into()
            },
            beyond: 0,
        }
    }
}

impl Default for Curve {
    fn default() -> Self {
        Self::new(Shape::Jump, Self::USUAL_INTENSITY, Self::USUAL_STRENGTH)
    }
}

/// How a piece moves on its way, as a client is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bend {
    /// The shape of its way.
    pub shape: Shape,
    /// The intensity of that, or the strength of a jump.
    pub amount: i16,
    /// How many squares it is seen to go further than it does, or less far.
    pub beyond: i8,
}

impl Bend {
    /// No other way than usual.
    pub const STRAIGHT: Self = Self {
        shape: Shape::Straight,
        amount: 0,
        beyond: 0,
    };

    /// Whether it is no more than going there the usual way.
    #[must_use]
    pub fn is_plain(self) -> bool {
        self.shape == Shape::Straight && self.beyond == 0
    }

    /// How high whoever is on it jumps with it.
    #[must_use]
    pub fn jump(self) -> i16 {
        if self.shape == Shape::Jump {
            self.amount
        } else {
            0
        }
    }
}

/// How furniture is thrown.
///
/// The client's form has [two dozen numbers](Self::COUNT) for it, which are kept the way it writes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Throw {
    numbers: [i32; Self::COUNT],
    /// The variable that says how long a square takes, if one was chosen.
    pub time: Option<Variable>,
    /// The variable that says how many squares it goes, if one was chosen.
    pub distance: Option<Variable>,
    /// The furniture that is thrown. Without any it is whatever moves.
    pub items: Vec<ItemId>,
}

/// Where on the form a number is.
#[derive(Debug, Clone, Copy)]
enum Place {
    /// Whether furniture is turned the way it goes.
    Turns = 0,
    /// Which directions there are.
    Compass = 1,
    /// Whether it takes longer to go further.
    IsTimed = 2,
    /// Whether a variable says how long a square takes.
    TimeIsVariable = 3,
    /// How long a square takes, in thousandths of a second.
    Time = 4,
    /// What has that variable.
    TimeHolder = 5,
    /// Whether the columns count that it goes.
    ByColumns = 6,
    /// Whether the rows do.
    ByRows = 7,
    /// Whether the height does.
    ByHeight = 8,
    /// How much less time each square takes than the one before.
    Hurry = 9,
    /// How many eighths it is turned further than the way it goes.
    Askew = 10,
    /// Which variables tell how its flight goes.
    Reports = 11,
    /// Whether whoever throws it turns to where it goes.
    TurnsShooter = 12,
    /// Whether they hop when they do.
    Hops = 13,
    /// Whether it is seen to go as far as it does, further, or a set number of squares.
    Range = 14,
    /// Whether a variable says how many squares.
    DistanceIsVariable = 15,
    /// How many squares.
    Distance = 16,
    /// What has that variable.
    DistanceHolder = 17,
    /// How high it goes on its way.
    Strength = 18,
    /// The people who have the variable for how long a square takes.
    TimeUsers = 19,
    /// The furniture that has it.
    TimeFurni = 20,
    /// The people who have the one for how many squares.
    DistanceUsers = 21,
    /// The furniture that has it.
    DistanceFurni = 22,
    /// Whoever throws it.
    Shooter = 23,
}

/// What one of the numbers can be.
#[derive(Debug, Clone, Copy)]
enum Span {
    /// Anything from one number to another.
    Between(i32, i32),
    /// Where people are found.
    People,
    /// Where furniture is.
    Furniture,
}

/// What each of them can be, in their order.
const SPANS: [Span; Throw::COUNT] = [
    Span::Between(0, 1),
    Span::Between(0, 3),
    Span::Between(0, 1),
    Span::Between(0, 1),
    Span::Between(1, 100_000),
    Span::Between(0, 3),
    Span::Between(0, 1),
    Span::Between(0, 1),
    Span::Between(0, 1),
    Span::Between(0, 100_000),
    Span::Between(0, 7),
    Span::Between(0, 127),
    Span::Between(0, 1),
    Span::Between(0, 1),
    Span::Between(0, 2),
    Span::Between(0, 1),
    Span::Between(-Throw::FURTHEST, Throw::FURTHEST),
    Span::Between(0, 3),
    Span::Between(-STRONGEST, STRONGEST),
    Span::People,
    Span::Furniture,
    Span::People,
    Span::Furniture,
    Span::People,
];

impl Span {
    /// The number it can be that is nearest to one that was sent.
    fn nearest(self, sent: i32) -> i32 {
        match self {
            Self::Between(least, most) => sent.clamp(least, most),
            Self::People => UserSource::of(sent).unwrap_or_default().number(),
            Self::Furniture => FurniSource::of(sent)
                .filter(|&source| source != FurniSource::Picked)
                .unwrap_or_default()
                .number(),
        }
    }
}

/// How flat a way has to be not to be a diagonal, where those are only the ways nearest to one.
const FLAT: f64 = 0.414_213_562_373_095_03;

impl Default for Throw {
    fn default() -> Self {
        Self::new(&[])
    }
}

impl Throw {
    /// How many numbers there are.
    pub const COUNT: usize = 24;

    /// How long a square takes unless somebody says otherwise, in thousandths of a second.
    const USUAL_TIME: i32 = 500;

    /// The most squares a piece is seen to go further.
    const FURTHEST: i32 = 64;

    /// The most squares that count for how long it takes.
    const MOST_TIMED: f64 = 256.0;

    /// A throw of whatever moves, with numbers as near to these as can be. Those that are missing are what
    /// is usual.
    #[must_use]
    pub fn new(numbers: &[i32]) -> Self {
        let mut all = [0; Self::COUNT];
        for (index, (number, span)) in all.iter_mut().zip(SPANS).enumerate() {
            *number = match numbers.get(index) {
                Some(&sent) if sent > 0 || index != Place::Time as usize => span.nearest(sent),
                _ if index == Place::Time as usize => Self::USUAL_TIME,
                _ => (index == Place::Turns as usize).into(),
            };
        }
        Self {
            numbers: all,
            time: None,
            distance: None,
            items: Vec::new(),
        }
    }

    /// The same throw of these pieces, that goes by these variables.
    #[must_use]
    pub fn of(
        self,
        items: Vec<ItemId>,
        time: Option<Variable>,
        distance: Option<Variable>,
    ) -> Self {
        Self {
            time,
            distance,
            items,
            ..self
        }
    }

    /// The numbers the client's form has for it.
    #[must_use]
    pub const fn numbers(&self) -> &[i32; Self::COUNT] {
        &self.numbers
    }

    fn number(&self, place: Place) -> i32 {
        let number = self.numbers.get(place as usize);
        number.copied().unwrap_or_default()
    }

    fn is_ticked(&self, place: Place) -> bool {
        self.number(place) == 1
    }

    /// The variables that it goes by, and what has them: for how long it takes, and for how far it goes.
    pub(super) fn variables(&self) -> [Option<(Holder, &Variable)>; 2] {
        let chosen = |tick: Place, holder: Place, variable: &'_ Option<Variable>| {
            self.is_ticked(tick)
                .then(|| Holder::of(self.number(holder)))
                .filter(|_| variable.is_some())
        };
        [
            chosen(Place::TimeIsVariable, Place::TimeHolder, &self.time).zip(self.time.as_ref()),
            chosen(
                Place::DistanceIsVariable,
                Place::DistanceHolder,
                &self.distance,
            )
            .zip(self.distance.as_ref()),
        ]
    }

    /// Whether how it goes hangs on what variables say, if how long it takes is up to it or not.
    pub(crate) fn needs_numbers(&self, is_timed: bool) -> bool {
        let is_timed =
            is_timed && self.is_ticked(Place::IsTimed) && self.is_ticked(Place::TimeIsVariable);
        let is_far = self.number(Place::Range) != 0 && self.is_ticked(Place::DistanceIsVariable);
        is_timed || is_far
    }

    /// What says how long a square takes, and what how many squares it goes, as far as variables do.
    pub(crate) fn numbers_by(&self) -> [Option<Subject>; 2] {
        let sources = [
            (Place::TimeUsers, Place::TimeFurni),
            (Place::DistanceUsers, Place::DistanceFurni),
        ];
        let mut variables = self.variables().into_iter().zip(sources);
        std::array::from_fn(|_| {
            let (variable, (users, furni)) = variables.next()?;
            let (holder, variable) = variable?;
            Some(Subject {
                variable: Some(variable.clone()),
                holder,
                furni: Picks {
                    source: FurniSource::of(self.number(furni)).unwrap_or_default(),
                    items: self.items.clone(),
                },
                users: UserSource::of(self.number(users)).unwrap_or_default(),
                cell: None,
            })
        })
    }

    /// The same throw with what variables say in place of what was typed, or as near to that as can be. If
    /// nothing says how long a square takes it is as was typed, and if nothing says how many squares it is
    /// seen to go no further than it does.
    #[must_use]
    pub(crate) fn going_by(mut self, time: Option<i32>, distance: Option<i32>) -> Self {
        for (place, number) in [(Place::Time, time), (Place::Distance, distance)] {
            let span = SPANS.get(place as usize);
            let own = self.numbers.get_mut(place as usize);
            if let (Some(span), Some(own), Some(number)) = (span, own, number) {
                *own = span.nearest(number);
            }
        }
        let is_variable = self.numbers.get_mut(Place::DistanceIsVariable as usize);
        if let Some(is_variable) = is_variable.filter(|_| distance.is_some()) {
            *is_variable = 0;
        }
        self
    }

    /// Which of the variables that tell how a flight goes there are, a bit for each. The order of them was
    /// another before the third form of the text a box is stored as.
    #[must_use]
    pub fn with_old_reports(mut self) -> Self {
        /// Which bit each of the old ones is now.
        const NOW: [i32; 7] = [3, 4, 5, 6, 0, 2, 1];
        let old = self.number(Place::Reports);
        let is_on = |bit: &(i32, i32)| old & (1 << bit.0) != 0;
        let now = (0..).zip(NOW).filter(is_on);
        if let Some(reports) = self.numbers.get_mut(Place::Reports as usize) {
            *reports = now.fold(0, |reports, (_, bit)| reports | 1 << bit);
        }
        self
    }

    /// Whether it is about some piece.
    #[must_use]
    pub fn is_about(&self, id: ItemId) -> bool {
        self.items.is_empty() || self.items.contains(&id)
    }

    /// The way from one square to another, of the directions there are, unless they are the same.
    #[must_use]
    pub fn way(&self, from: Position, to: Position) -> Option<Direction> {
        let way = Direction::towards(from, to)?;
        let (columns, rows) = (from.x.abs_diff(to.x), from.y.abs_diff(to.y));
        let compass = self.number(Place::Compass);
        let is_diagonal = match compass {
            0 => way.is_diagonal(),
            1 => f64::from(columns.min(rows)) > f64::from(columns.max(rows)) * FLAT,
            _ => false,
        };
        if is_diagonal {
            return Some(way);
        }
        let is_across = columns > rows || (columns == rows && compass != 2);
        let corner = if is_across {
            Position::new(to.x, from.y)
        } else {
            Position::new(from.x, to.y)
        };
        Direction::towards(from, corner)
    }

    /// The way a piece comes to face that goes from one square to another, if it is turned.
    #[must_use]
    pub fn turns_to(
        &self,
        from: Position,
        to: Position,
        facings: Option<Facings>,
    ) -> Option<Direction> {
        if !self.is_ticked(Place::Turns) {
            return None;
        }
        let way = i32::from(self.way(from, to)?.rotation());
        let way = Direction::from_rotation(way + self.number(Place::Askew));
        match facings {
            Some(facings) => facings.heading(way),
            // One of which nothing is known has the four ways most furniture has.
            None => Some(way).filter(|way| !way.is_diagonal()),
        }
    }

    /// How long a piece takes, in thousandths of a second, or nothing if it takes as long as always.
    #[must_use]
    pub fn time(&self, from: (Position, f64), to: (Position, f64)) -> Option<u16> {
        if !self.is_ticked(Place::IsTimed) {
            return None;
        }
        let (from, from_z) = from;
        let (to, to_z) = to;
        let mut ticks =
            [Place::ByColumns, Place::ByRows, Place::ByHeight].map(|place| self.is_ticked(place));
        if ticks == [false; 3] {
            ticks = [true, true, false];
        }
        let lengths = [
            f64::from(from.x.abs_diff(to.x)),
            f64::from(from.y.abs_diff(to.y)),
            (to_z - from_z).abs(),
        ];
        let lengths = lengths.into_iter().zip(ticks);
        let longest = lengths.filter(|(_, is_ticked)| *is_ticked);
        let mut left = longest.map(|(length, _)| length).fold(0.0, f64::max);
        left = left.min(Self::MOST_TIMED);

        let (time, hurry) = (self.number(Place::Time), self.number(Place::Hurry));
        let mut square = f64::from(time);
        let mut total = 0.0;
        while left > 0.0 {
            total += left.min(1.0) * square.max(1.0);
            left -= 1.0;
            square -= f64::from(hurry);
        }
        Some(thousandths(total))
    }

    /// How many squares a piece is seen to go further than it does. Where a variable
    /// says how many, and nothing has it, it is none.
    #[must_use]
    pub fn beyond(&self, from: Position, to: Position) -> i8 {
        let range = self.number(Place::Range);
        if range == 0 || self.is_ticked(Place::DistanceIsVariable) {
            return 0;
        }
        let squares = self.number(Place::Distance);
        let gone = from.x.abs_diff(to.x).max(from.y.abs_diff(to.y));
        let beyond = if range == 2 {
            squares - i32::from(gone)
        } else {
            squares
        };
        i8::try_from(beyond.clamp(-Self::FURTHEST, Self::FURTHEST)).unwrap_or_default()
    }

    /// Which of the variables that tell how a flight goes there are, a bit for each.
    #[must_use]
    pub fn reports(&self) -> i32 {
        self.number(Place::Reports)
    }

    /// How high it goes on its way.
    #[must_use]
    pub fn strength(&self) -> i16 {
        i16::try_from(self.number(Place::Strength)).unwrap_or_default()
    }

    /// Whom it has turn to where it goes, if anybody.
    #[must_use]
    pub fn shooter(&self) -> Option<UserSource> {
        self.is_ticked(Place::TurnsShooter)
            .then(|| UserSource::of(self.number(Place::Shooter)).unwrap_or_default())
    }

    /// Whether they hop when they do.
    #[must_use]
    pub fn hops(&self) -> bool {
        self.is_ticked(Place::Hops)
    }
}

/// The time nearest to this one, in thousandths of a second, that furniture can take. It is one that is not
/// below zero.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "it has been brought between two numbers that fit"
)]
fn thousandths(time: f64) -> u16 {
    const SHORTEST: f64 = 50.0;
    const LONGEST: f64 = 60_000.0;
    (time + 0.5).floor().clamp(SHORTEST, LONGEST) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A throw with some of its numbers other than usual.
    fn throw(numbers: &[(Place, i32)]) -> Throw {
        let mut all = *Throw::default().numbers();
        for &(place, number) in numbers {
            if let Some(slot) = all.get_mut(place as usize) {
                *slot = number;
            }
        }
        Throw::new(&all)
    }

    const HOME: Position = Position::new(5, 5);

    fn way(compass: i32, columns: i16, rows: i16) -> Option<Direction> {
        let to = |from: u16, by: i16| from.saturating_add_signed(by);
        let to = Position::new(to(HOME.x, columns), to(HOME.y, rows));
        let throw = throw(&[(Place::Compass, compass)]);
        throw.way(HOME, to)
    }

    #[test]
    fn a_way_is_one_of_the_directions_there_are() {
        assert_eq!(way(0, 4, 1), Some(Direction::SouthEast));
        assert_eq!(way(1, 4, 1), Some(Direction::East));
        assert_eq!(way(1, 4, 2), Some(Direction::SouthEast));
        assert_eq!(way(2, -3, 3), Some(Direction::South));
        assert_eq!(way(3, -3, 3), Some(Direction::West));
        assert_eq!(Throw::default().way(HOME, HOME), None);
    }

    #[test]
    fn what_has_only_the_usual_ways_keeps_its_own_on_a_diagonal() {
        let throw = throw(&[(Place::Askew, 1)]);
        let to = Position::new(6, 6);
        assert_eq!(throw.turns_to(HOME, to, None), Some(Direction::South));
        assert_eq!(throw.turns_to(HOME, Position::new(6, 5), None), None);
        let every = Facings::new(Direction::ALL, None);
        assert_eq!(
            throw.turns_to(HOME, Position::new(6, 5), every),
            Some(Direction::SouthEast)
        );
    }

    #[test]
    fn a_throw_takes_as_long_as_it_is_far() {
        let far = |numbers: &[(Place, i32)], to: (u16, u16), z: f64| {
            let mut all = vec![(Place::IsTimed, 1), (Place::Time, 200)];
            all.extend(numbers);
            let to = Position::new(to.0, to.1);
            throw(&all).time((HOME, 0.0), (to, z))
        };
        assert_eq!(far(&[], (8, 6), 9.0), Some(600));
        assert_eq!(far(&[(Place::ByRows, 1)], (8, 6), 9.0), Some(200));
        assert_eq!(far(&[(Place::ByHeight, 1)], (8, 6), 2.25), Some(450));
        // 200, 150 and 100, and never less than one.
        assert_eq!(far(&[(Place::Hurry, 50)], (8, 5), 0.0), Some(450));
        assert_eq!(far(&[(Place::Hurry, 500)], (8, 5), 0.0), Some(202));
        assert_eq!(far(&[], (5, 5), 0.0), Some(50));
        assert_eq!(Throw::default().time((HOME, 0.0), (HOME, 1.0)), None);
    }

    #[test]
    fn a_throw_is_seen_to_go_further_or_a_set_way() {
        let to = Position::new(5, 9);
        let beyond = |range: i32, squares: i32| {
            let throw = throw(&[(Place::Range, range), (Place::Distance, squares)]);
            throw.beyond(HOME, to)
        };
        assert_eq!(beyond(0, 3), 0);
        assert_eq!(beyond(1, 3), 3);
        assert_eq!(beyond(2, 3), -1);
        assert_eq!(beyond(2, -64), -64);
    }
}
