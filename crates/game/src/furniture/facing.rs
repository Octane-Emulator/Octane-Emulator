//! Which ways a piece of furniture can face.

use std::sync::OnceLock;

use crate::floor::Direction;

/// The ways a piece of furniture is drawn facing. There is one at least: of furniture whose drawing says
/// nothing there are no `Facings`, and it is turned as if it could face any way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Facings {
    /// A bit for each direction, by its number.
    ways: u8,
    /// The way it faces unless somebody says otherwise.
    usual: Option<Direction>,
}

impl Facings {
    /// These, if there are any. The usual way counts as far as it is one of them.
    #[must_use]
    pub fn new(
        ways: impl IntoIterator<Item = Direction>,
        usual: Option<Direction>,
    ) -> Option<Self> {
        let ways = ways.into_iter().fold(0, |ways, way| ways | bit(way));
        let facings = Self { ways, usual: None };
        (ways != 0).then_some(Self {
            usual: usual.filter(|&way| facings.has(way)),
            ..facings
        })
    }

    /// Whether it can face some way.
    #[must_use]
    pub const fn has(self, way: Direction) -> bool {
        self.ways & bit(way) != 0
    }

    /// Whether there is only one way it can face.
    #[must_use]
    pub const fn is_single(self) -> bool {
        self.ways.is_power_of_two()
    }

    /// The ways it can face, in the order of their numbers.
    pub fn iter(self) -> impl Iterator<Item = Direction> {
        Direction::ALL.into_iter().filter(move |&way| self.has(way))
    }

    /// The way it faces that is turned to the next one, clockwise or not. One that faces a way it cannot
    /// counts as facing the next it can.
    #[must_use]
    pub fn turned(self, from: Direction, clockwise: bool) -> Direction {
        let on = |from: Direction, by: i32| {
            let turns = (1..=8).map(|turn| i32::from(from.rotation()) + by * turn);
            let mut ways = turns.map(Direction::from_rotation);
            ways.find(|&way| self.has(way)).unwrap_or(from)
        };
        let from = if self.has(from) { from } else { on(from, 1) };
        on(from, if clockwise { 1 } else { -1 })
    }

    /// The way a piece that faces `now` is turned to face the way it `was`, by its number: that way or one
    /// beside it, or else none.
    #[must_use]
    pub fn restored(self, now: Direction, was: u8) -> Direction {
        if was > 7 {
            return now;
        }
        let was = i32::from(was);
        let near = [was, was + 1, was - 1].map(Direction::from_rotation);
        near.into_iter().find(|&way| self.has(way)).unwrap_or(now)
    }

    /// The way a piece faces that somebody puts down facing some way.
    #[must_use]
    pub fn placed(self, way: Direction) -> Direction {
        let mut ways = self.iter();
        self.heading(way).or_else(|| ways.next()).unwrap_or(way)
    }

    /// The way a piece faces that goes some way: that one, or the usual one if there is any.
    #[must_use]
    pub fn heading(self, way: Direction) -> Option<Direction> {
        if self.has(way) { Some(way) } else { self.usual }
    }
}

const fn bit(way: Direction) -> u8 {
    1 << way.rotation()
}

/// Which ways a piece is drawn facing, which is found out after it is first seen.
///
/// Whoever finds out tells the piece itself, and everything made of it knows from then on. It happens once,
/// and what was found stays.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Drawing(OnceLock<Option<Facings>>);

impl Drawing {
    /// A drawing of which this is known.
    #[must_use]
    pub fn of(facings: Option<Facings>) -> Self {
        Self(OnceLock::from(facings))
    }

    /// Notes what was found, unless something was before.
    pub fn learn(&self, facings: Option<Facings>) {
        self.0.get_or_init(|| facings);
    }

    /// Whether anybody has looked.
    #[must_use]
    pub fn is_known(&self) -> bool {
        self.0.get().is_some()
    }

    /// The ways it can face, if they are known.
    #[must_use]
    pub fn facings(&self) -> Option<Facings> {
        self.0.get().copied().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::{Drawing, Facings};
    use crate::floor::Direction;

    #[test]
    fn what_faces_no_way_that_is_known_has_no_facings() {
        assert_eq!(Facings::new([], Some(Direction::North)), None);
    }

    #[test]
    fn the_usual_way_counts_only_if_it_is_one_of_them() {
        let ways = [Direction::East, Direction::South];
        let heading = |usual| Facings::new(ways, usual)?.heading(Direction::West);
        assert_eq!(heading(Some(Direction::South)), Some(Direction::South));
        assert_eq!(heading(Some(Direction::North)), None);
    }

    #[test]
    fn what_was_found_first_stays() {
        let single = Facings::new([Direction::East], None);
        let drawing = Drawing::default();
        assert!(!drawing.is_known());
        drawing.learn(single);
        drawing.learn(None);
        assert_eq!(drawing.facings(), single);
        assert_ne!(drawing, Drawing::of(None));
    }
}
