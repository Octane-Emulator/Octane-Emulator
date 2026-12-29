//! The way a piece of furniture finds to somebody or something.
//!
//! It goes onto other furniture if it can stand there, and otherwise, and always if it goes to a person, no further
//! than to where the two touch. What it has to climb costs more than what is level, so that it goes around a pile if
//! that is not much further.
//!
//! The way is looked for from where it ends, until every square is known that a best way leads over. Then there is a
//! choice at each step: straight to where it goes if that is no longer, and otherwise the first there is.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// What a way leads over.
pub trait Terrain {
    /// Whether the piece can be on a square with its corner.
    fn fits(&self, square: (i32, i32)) -> bool;

    /// How high it would stand there.
    fn height(&self, square: (i32, i32)) -> f64;
}

/// Where a way leads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Destination {
    /// The square of whoever or whatever is there. It is that of its corner if it covers several.
    pub square: (i32, i32),
    /// How many squares it covers from there on: columns, and rows.
    pub size: (i32, i32),
    /// Whether it is a person.
    pub is_person: bool,
}

/// What a step costs, and what makes it dearer: that it is across, that it goes up a little, and that it goes up a lot.
const STEP: i64 = 1_000;
const ACROSS: i64 = 1;
const CLIMB: i64 = 2;
const HIGH_CLIMB: i64 = 900;

/// How far up a step has to go for that. A high one is higher where the piece goes onto something.
const RISE: f64 = 0.45;
const HIGH_RISE_BESIDE: f64 = 0.825;
const HIGH_RISE_ONTO: f64 = 1.05;

/// How many squares could be looked at for as much as it takes to find out whether a piece fits on one.
const WORK_TO_ASK: i32 = 12;

/// The eight ways to go from a square, those that count first where any will do first.
const WAYS: [(i32, i32); 8] = [
    (0, -1),
    (1, 0),
    (0, 1),
    (-1, 0),
    (1, -1),
    (1, 1),
    (-1, 1),
    (-1, -1),
];

/// What is known of a square.
#[derive(Debug, Clone, Copy, Default)]
struct Known {
    fits: Option<bool>,
    height: Option<f64>,
    /// How much it costs to get from here to where the way ends.
    rest: Option<i64>,
}

/// The way of one piece.
#[derive(Debug)]
pub struct Route<'a, T> {
    terrain: &'a T,
    /// How large the floor is: columns, and rows.
    floor: (i32, i32),
    /// How many squares the piece covers.
    size: (i32, i32),
    to: Destination,
    /// Whether it stops beside that.
    is_beside: bool,
    start: Option<(i32, i32)>,
    known: Vec<Known>,
    work: i32,
}

impl<'a, T: Terrain> Route<'a, T> {
    /// The way to somewhere for a piece that covers so many squares, on a floor of so many columns and rows.
    #[must_use]
    pub fn new(terrain: &'a T, floor: (i32, i32), size: (i32, i32), to: Destination) -> Self {
        let squares = floor.0.max(0).saturating_mul(floor.1.max(0));
        let squares = usize::try_from(squares).unwrap_or_default();
        let mut route = Self {
            terrain,
            floor,
            size: (size.0.max(1), size.1.max(1)),
            to,
            is_beside: false,
            start: None,
            known: vec![Known::default(); squares],
            work: 0,
        };
        route.is_beside = to.is_person || !route.is_free(to.square);
        route
    }

    /// How much work it has been to find it, in squares that were looked at.
    #[must_use]
    pub const fn work(&self) -> i32 {
        self.work
    }

    /// The squares the piece goes to from this one, at most so many. There are none if it is there, or if there is no
    /// way.
    pub fn walk(&mut self, from: (i32, i32), steps: usize) -> Vec<(i32, i32)> {
        if self.index(from).is_none() || self.is_there(from) {
            return Vec::new();
        }
        self.start = Some(from);
        if !self.search(from) {
            return Vec::new();
        }
        let mut path = Vec::new();
        let mut at = from;
        while path.len() < steps && !self.is_there(at) {
            let Some(next) = self.best_from(at) else {
                break;
            };
            at = next;
            path.push(at);
        }
        path
    }

    /// Finds out how much it costs to get there from every square that a best way leads over. Says whether there is
    /// one.
    fn search(&mut self, from: (i32, i32)) -> bool {
        let mut open = BinaryHeap::new();
        for goal in self.goals() {
            open.push(Reverse((far(goal, from), 0, goal)));
        }
        while let Some(Reverse((estimate, rest, at))) = open.pop() {
            if self.rest(from).is_some_and(|known| estimate > known) {
                break;
            }
            let Some(known) = self.known_mut(at).filter(|known| known.rest.is_none()) else {
                continue;
            };
            known.rest = Some(rest);
            self.work = self.work.saturating_add(1);
            for (x, y) in WAYS {
                let before = (at.0 - x, at.1 - y);
                if self.index(before).is_none()
                    || self.rest(before).is_some()
                    || !self.is_passable(before)
                    || !self.are_joined(before, at)
                {
                    continue;
                }
                let rest = rest + self.cost(before, at);
                open.push(Reverse((rest + far(before, from), rest, before)));
            }
        }
        self.rest(from).is_some()
    }

    fn best_from(&mut self, at: (i32, i32)) -> Option<(i32, i32)> {
        let toward = |to: i32, at: i32| (to - at).signum();
        let straight = (
            toward(self.to.square.0, at.0),
            toward(self.to.square.1, at.1),
        );
        let rest = self.rest(at)?;
        let mut best = None;
        for way in WAYS {
            let next = (at.0 + way.0, at.1 + way.1);
            if !self.are_joined(at, next) {
                continue;
            }
            let Some(after) = self.rest(next) else {
                continue;
            };
            if after + self.cost(at, next) != rest {
                continue;
            }
            if way == straight {
                return Some(next);
            }
            best = best.or(Some(next));
        }
        best
    }

    /// The squares on which the piece is there.
    fn goals(&mut self) -> Vec<(i32, i32)> {
        let ((x, y), (columns, rows)) = (self.to.square, self.to.size);
        if !self.is_beside {
            return vec![(x, y)];
        }
        let around = (x - self.size.0..=x + columns)
            .flat_map(|column| (y - self.size.1..=y + rows).map(move |row| (column, row)));
        let mut goals: Vec<(i32, i32)> = around.collect();
        goals.retain(|&goal| self.distance(goal) == 1 && self.is_passable(goal));
        goals
    }

    const fn is_there(&self, square: (i32, i32)) -> bool {
        let distance = self.distance(square);
        distance == 0 || (self.is_beside && distance == 1)
    }

    /// How many squares there are between the piece and where it goes, or between their corners if it goes onto that.
    const fn distance(&self, (x, y): (i32, i32)) -> i32 {
        let ((to_x, to_y), (columns, rows)) = (self.to.square, self.to.size);
        if !self.is_beside {
            return larger((x - to_x).abs(), (y - to_y).abs());
        }
        let across = larger(to_x - (x + self.size.0 - 1), x - (to_x + columns - 1));
        let down = larger(to_y - (y + self.size.1 - 1), y - (to_y + rows - 1));
        larger(0, larger(across, down))
    }

    fn cost(&mut self, from: (i32, i32), to: (i32, i32)) -> i64 {
        let is_across = from.0 != to.0 && from.1 != to.1;
        let rise = self.height(to) - self.height(from);
        let mut cost = STEP;
        if is_across {
            cost += ACROSS;
        }
        if rise > RISE {
            cost += if is_across { STEP } else { CLIMB };
        }
        let high = if self.is_beside {
            HIGH_RISE_BESIDE
        } else {
            HIGH_RISE_ONTO
        };
        if rise > high {
            cost += (whole(rise * 550.0) - 100).max(HIGH_CLIMB);
        }
        cost
    }

    /// Whether the piece gets from one square to the next. Across, it has to fit on one of the two beside both.
    fn are_joined(&mut self, one: (i32, i32), other: (i32, i32)) -> bool {
        one.0 == other.0
            || one.1 == other.1
            || self.is_passable((one.0, other.1))
            || self.is_passable((other.0, one.1))
    }

    fn is_passable(&mut self, square: (i32, i32)) -> bool {
        if self.index(square).is_none() {
            return false;
        }
        self.start == Some(square)
            || ((!self.is_beside || self.distance(square) > 0) && self.is_free(square))
    }

    fn is_free(&mut self, square: (i32, i32)) -> bool {
        let terrain = self.terrain;
        let Some(known) = self.known_mut(square) else {
            return false;
        };
        if let Some(fits) = known.fits {
            return fits;
        }
        let fits = terrain.fits(square);
        known.fits = Some(fits);
        self.work = self.work.saturating_add(WORK_TO_ASK);
        fits
    }

    fn height(&mut self, square: (i32, i32)) -> f64 {
        let terrain = self.terrain;
        self.known_mut(square).map_or(0.0, |known| {
            *known.height.get_or_insert_with(|| terrain.height(square))
        })
    }

    fn rest(&self, square: (i32, i32)) -> Option<i64> {
        self.known.get(self.index(square)?)?.rest
    }

    fn known_mut(&mut self, square: (i32, i32)) -> Option<&mut Known> {
        let index = self.index(square)?;
        self.known.get_mut(index)
    }

    /// Where it is kept what is known of a square, if it is one of the floor's.
    fn index(&self, (x, y): (i32, i32)) -> Option<usize> {
        let is_inside = x >= 0 && y >= 0 && x < self.floor.0 && y < self.floor.1;
        let index = y.checked_mul(self.floor.0)?.checked_add(x)?;
        usize::try_from(index).ok().filter(|_| is_inside)
    }
}

/// What it costs at least to get from one square to another.
fn far(one: (i32, i32), other: (i32, i32)) -> i64 {
    STEP * i64::from(larger((one.0 - other.0).abs(), (one.1 - other.1).abs()))
}

const fn larger(one: i32, other: i32) -> i32 {
    if one > other { one } else { other }
}

/// A number to the nearest whole one, and up from half way.
fn whole(number: f64) -> i64 {
    let number = (number + 0.5).floor();
    format!("{number:.0}").parse().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{Destination, Route, Terrain};

    /// A floor of twelve squares each way, on some of which a piece of this size cannot be.
    struct Floor {
        size: (i32, i32),
        blocked: HashSet<(i32, i32)>,
        pile: Option<((i32, i32), f64)>,
    }

    impl Floor {
        fn bare(size: (i32, i32)) -> Self {
            Self {
                size,
                blocked: HashSet::new(),
                pile: None,
            }
        }

        fn walk(&self, from: (i32, i32), to: (i32, i32), is_person: bool) -> Vec<(i32, i32)> {
            self.walk_steps(from, to, is_person, 100)
        }

        fn walk_steps(
            &self,
            from: (i32, i32),
            to: (i32, i32),
            is_person: bool,
            steps: usize,
        ) -> Vec<(i32, i32)> {
            let to = Destination {
                square: to,
                size: (1, 1),
                is_person,
            };
            let mut route = Route::new(self, (12, 12), self.size, to);
            let path = route.walk(from, steps);
            assert!(route.work() > 0 || is_person);
            path
        }
    }

    impl Terrain for Floor {
        fn fits(&self, (x, y): (i32, i32)) -> bool {
            let mut squares =
                (x..x + self.size.0).flat_map(|x| (y..y + self.size.1).map(move |y| (x, y)));
            squares.all(|(x, y)| x < 12 && y < 12 && !self.blocked.contains(&(x, y)))
        }

        fn height(&self, square: (i32, i32)) -> f64 {
            let pile = self.pile.filter(|(at, _)| *at == square);
            pile.map_or(0.0, |(_, height)| height)
        }
    }

    #[test]
    fn it_goes_onto_what_it_can_stand_on() {
        let floor = Floor::bare((1, 1));
        assert_eq!(floor.walk((1, 1), (4, 1), false), [(2, 1), (3, 1), (4, 1)]);
        assert_eq!(floor.walk_steps((1, 1), (4, 1), false, 1), [(2, 1)]);
        assert_eq!(floor.walk((4, 1), (4, 1), false), []);
    }

    #[test]
    fn it_stops_beside_people_and_what_it_cannot_stand_on() {
        let mut floor = Floor::bare((1, 1));
        assert_eq!(floor.walk((1, 1), (4, 1), true), [(2, 1), (3, 1)]);
        assert_eq!(floor.walk((3, 0), (4, 1), true), [], "their corners touch");
        floor.blocked.insert((4, 1));
        assert_eq!(floor.walk((1, 1), (4, 1), false), [(2, 1), (3, 1)]);
    }

    #[test]
    fn what_is_wide_stops_when_its_edge_touches() {
        let floor = Floor::bare((2, 2));
        assert_eq!(floor.walk((0, 1), (4, 1), true), [(1, 1), (2, 1)]);
        assert_eq!(floor.walk((2, 1), (4, 1), true), []);
    }

    #[test]
    fn it_goes_around_a_wall_and_stays_where_there_is_no_way() {
        let mut floor = Floor::bare((1, 1));
        floor.blocked.extend((0..11).map(|y| (3, y)));
        let path = floor.walk((1, 9), (5, 9), false);
        assert_eq!(path.last(), Some(&(5, 9)));
        assert!(path.contains(&(3, 11)));
        floor.blocked.insert((3, 11));
        assert_eq!(floor.walk((1, 9), (5, 9), false), []);
    }

    #[test]
    fn it_goes_around_a_high_pile() {
        let mut floor = Floor::bare((1, 1));
        floor.pile = Some(((3, 5), 2.0));
        let path = floor.walk((1, 5), (5, 5), false);
        assert_eq!(path.len(), 4);
        assert!(!path.contains(&(3, 5)));
    }

    #[test]
    fn it_leaves_a_square_it_could_not_be_put_on() {
        let mut floor = Floor::bare((1, 1));
        floor.blocked.insert((1, 1));
        assert_eq!(floor.walk((1, 1), (4, 1), false), [(2, 1), (3, 1), (4, 1)]);
    }
}
