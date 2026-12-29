//! Furniture that has been thrown, on its way.
//!
//! A piece is where it goes as soon as it is thrown, and only clients see it fly there. The room keeps in mind how, so
//! that variables can say where they see it by now, how many squares lie behind it, and how many people and how much
//! furniture it has come past. What stood on its way is counted as it is thrown, but for the square it sets out from.
//! The last throw of a piece is known until it leaves the room, and which of all that is told is up to the extra that
//! had it thrown.
//!
//! What it has come past is [looked at](Room::watch_shots) once in a cycle as long as anything flies, and triggers that
//! wait for one of those variables hear of it then. They hear nothing as it is thrown.

use std::collections::BTreeMap;

use super::Job;
use super::event::{Cause, Event};
use super::variables::Varied;
use crate::floor::Position;
use crate::furniture::ItemId;
use crate::furniture::wired::{Holder, Moments, Origins, Variable};
use crate::room::Room;
use crate::room::visitor::Client;

/// How many throws a room knows of. The oldest are forgotten first.
const MOST: usize = 1_024;

/// The most squares that are on the way of a piece, with the one it sets out from.
const LONGEST: u16 = 256;

/// What every variable about a throw is called at the beginning.
const PREFIX: &str = "@projectile.animation.";

/// What there is to know of a throw, each by the bit an extra has for it. That it flies is only so and has no number.
const TOLD: [&str; 7] = [
    "tiles_travelled",
    "user_collisions",
    "furni_collisions",
    "position.x",
    "position.y",
    "position.altitude",
    FLIES,
];

const FLIES: &str = "is_travelling";

/// Both numbers of the square in one, which is told where each of them is.
const SQUARE: &str = "position";

/// What triggers can wait for, in the order they hear of it.
const WATCHED: [&str; 4] = [
    "tiles_travelled",
    "user_collisions",
    "furni_collisions",
    FLIES,
];

/// The variable of a throw that a name stands for, if it does for one.
fn of_a_shot(name: &str) -> Option<&str> {
    name.strip_prefix(PREFIX)
        .filter(|&name| name == SQUARE || TOLD.contains(&name))
}

/// The whole number nearest to one, and the higher of two that are as near.
fn nearest(number: f64) -> i32 {
    let below = number.floor();
    whole(if number - below >= 0.5 {
        below + 1.0
    } else {
        below
    })
}

/// A number that is a whole one already.
#[expect(
    clippy::cast_possible_truncation,
    reason = "squares and heights in hundredths are far from what does not fit"
)]
const fn whole(number: f64) -> i32 {
    number as i32
}

/// Where a throw begins or ends: the square, and the height in hundredths.
type Place = [i32; 3];

fn place((square, z): (Position, f64)) -> Place {
    [square.x.into(), square.y.into(), nearest(z * 100.0)]
}

/// A piece that has been thrown.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Shot {
    from: Place,
    to: Place,
    /// How many people and how many pieces stood on each square of the way, but for the first.
    passed: Vec<[i32; 2]>,
    /// When it was thrown, in thousandths of a second.
    began: u64,
    /// How many of them it takes.
    takes: u16,
    /// What is told of it, a bit for each of [`TOLD`].
    tells: i32,
}

impl Shot {
    /// The squares a piece comes past in a straight line, with the one it sets out from. It goes one on along the longer
    /// side each time.
    fn way(from: Position, to: Position) -> Vec<Position> {
        let longer = from.x.abs_diff(to.x).max(from.y.abs_diff(to.y));
        let steps = longer.min(LONGEST - 1);
        let along = |from: u16, to: u16, share: f64| {
            let (from, to) = (f64::from(from), f64::from(to));
            u16::try_from(nearest(from + (to - from) * share)).unwrap_or_default()
        };
        (0..=steps)
            .map(|step| {
                let share = if steps == 0 {
                    0.0
                } else {
                    f64::from(step) / f64::from(steps)
                };
                Position::new(along(from.x, to.x, share), along(from.y, to.y, share))
            })
            .collect()
    }

    /// A piece is thrown from one place to another, and is on its way for so long from now on. `there` says how many people
    /// and how many other pieces are on a square.
    fn new(
        from: (Position, f64),
        to: (Position, f64),
        (began, takes): (u64, u16),
        tells: i32,
        there: impl Fn(Position) -> [usize; 2],
    ) -> Self {
        let way = Self::way(from.0, to.0).into_iter().skip(1);
        let count = |many: usize| i32::try_from(many).unwrap_or(i32::MAX);
        Self {
            from: place(from),
            to: place(to),
            passed: way.map(|square| there(square).map(count)).collect(),
            began,
            takes,
            tells,
        }
    }

    /// How much of its way lies behind it, from nought to one.
    fn share(&self, now: u64) -> f64 {
        if self.takes == 0 {
            return 1.0;
        }
        let gone_by = now.saturating_sub(self.began).min(self.takes.into());
        u16::try_from(gone_by).map_or(1.0, f64::from) / f64::from(self.takes)
    }

    fn flies(&self, now: u64) -> bool {
        self.share(now) < 1.0
    }

    /// How many squares lie behind it.
    fn squares(&self, now: u64) -> usize {
        let steps = u16::try_from(self.passed.len()).unwrap_or(u16::MAX);
        let squares = whole((self.share(now) * f64::from(steps)).floor());
        usize::try_from(squares).unwrap_or_default()
    }

    /// Where it is on one side of the room, or how high.
    fn at(&self, [from, to]: [i32; 2], now: u64) -> i32 {
        nearest(f64::from(from) + f64::from(to - from) * self.share(now))
    }

    /// How much it has come past of what stood on its way.
    fn met(&self, of: impl Fn(&[i32; 2]) -> i32, now: u64) -> i32 {
        let reached = self.passed.iter().take(self.squares(now));
        reached.map(of).fold(0, i32::saturating_add)
    }

    /// Whether a variable says something of it now.
    fn has(&self, name: &str, now: u64) -> bool {
        if name == SQUARE {
            return self.has("position.x", now) && self.has("position.y", now);
        }
        let bit = TOLD.iter().position(|&told| told == name);
        let is_told = bit.is_some_and(|bit| self.tells & (1 << bit) != 0);
        is_told && (name != FLIES || self.flies(now))
    }

    /// What the variable is now, if it has a number.
    fn number(&self, name: &str, now: u64) -> Option<i32> {
        if !self.has(name, now) {
            return None;
        }
        let [from_x, from_y, from_z] = self.from;
        let [to_x, to_y, to_z] = self.to;
        let x = || self.at([from_x, to_x], now);
        let y = || self.at([from_y, to_y], now);
        Some(match name {
            SQUARE => ((x() & 0xFF) << 8) | (y() & 0xFF),
            "position.x" => x(),
            "position.y" => y(),
            "position.altitude" => self.at([from_z, to_z], now),
            "tiles_travelled" => i32::try_from(self.squares(now)).unwrap_or(i32::MAX),
            "user_collisions" => self.met(|&[people, _]| people, now),
            "furni_collisions" => self.met(|&[_, pieces]| pieces, now),
            _ => return None,
        })
    }

    /// What triggers can wait for as it is now. While it flies that is a number as well.
    fn watched(&self, now: u64) -> Seen {
        WATCHED.map(|name| {
            if name == FLIES {
                self.has(name, now).then_some(1)
            } else {
                self.number(name, now)
            }
        })
    }
}

/// What [`WATCHED`] has been when it was looked at.
type Seen = [Option<i32>; WATCHED.len()];

/// Something about a throw is not as it was.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Change {
    id: ItemId,
    name: &'static str,
    before: Option<i32>,
    after: Option<i32>,
}

/// What has been thrown in a room.
#[derive(Debug, Default)]
pub(super) struct Shots {
    /// The last throw of each piece, with its number among all of them.
    all: BTreeMap<ItemId, (u64, Shot)>,
    /// What was seen last of those that still fly, in the order they have been looked at from.
    watched: Vec<(ItemId, Seen)>,
    thrown: u64,
    /// Whether it is planned already to look at them.
    is_planned: bool,
    /// Whether triggers hear of them right now. A signal has its turn then like anything else that waits, and does not go
    /// before what comes of it.
    pub(super) are_told_of: bool,
}

impl Shots {
    /// A piece has been thrown now.
    fn begin(&mut self, id: ItemId, shot: Shot, now: u64) {
        let seen = shot.watched(now);
        match self.watched.iter_mut().find(|(other, _)| *other == id) {
            Some((_, before)) => *before = seen,
            None => self.watched.push((id, seen)),
        }
        self.thrown += 1;
        self.all.insert(id, (self.thrown, shot));
        while self.all.len() > MOST {
            let oldest = self.all.iter().min_by_key(|(_, (number, _))| *number);
            let Some(oldest) = oldest.map(|(&id, _)| id) else {
                break;
            };
            self.forget(oldest);
        }
    }

    /// A piece is gone.
    pub(super) fn forget(&mut self, id: ItemId) {
        self.all.remove(&id);
        self.watched.retain(|&(other, _)| other != id);
    }

    /// What is not as it was when they were last looked at. Nobody looks at one again that has landed.
    fn look(&mut self, now: u64) -> Vec<Change> {
        let mut changes = Vec::new();
        let all = &self.all;
        self.watched.retain_mut(|(id, seen)| {
            let Some((_, shot)) = all.get(id) else {
                return false;
            };
            let before = std::mem::replace(seen, shot.watched(now));
            let both = before.into_iter().zip(*seen);
            for (name, (before, after)) in WATCHED.into_iter().zip(both) {
                if before != after {
                    changes.push(Change {
                        id: *id,
                        name,
                        before,
                        after,
                    });
                }
            }
            shot.flies(now)
        });
        changes
    }

    /// Whether a variable is one of a throw, and says something of the last of this piece.
    fn has(&self, id: ItemId, name: &str, now: u64) -> bool {
        let shot = self.all.get(&id);
        let name = of_a_shot(name);
        shot.zip(name)
            .is_some_and(|((_, shot), name)| shot.has(name, now))
    }

    fn number(&self, id: ItemId, name: &str, now: u64) -> Option<i32> {
        let (_, shot) = self.all.get(&id)?;
        shot.number(of_a_shot(name)?, now)
    }
}

impl<C: Client> Room<C> {
    /// Keeps in mind that a piece has just been thrown from one place to another, for so many thousandths of a second.
    pub(super) fn note_shot(
        &mut self,
        id: ItemId,
        from: (Position, f64),
        to: (Position, f64),
        takes: u16,
        tells: i32,
    ) {
        let now = self.wired.clock.time_of_flight();
        let there = |square: Position| {
            let others = self.ground.arrangement.at(square);
            let others = others.filter(|other| other.item.id != id).count();
            [self.everybody_at(square).len(), others]
        };
        let shot = Shot::new(from, to, (now, takes), tells, there);
        self.wired.shots.begin(id, shot, now);
        if !self.wired.shots.is_planned {
            self.plan_watch();
        }
    }

    fn plan_watch(&mut self) {
        self.wired.shots.is_planned = true;
        let next = self.wired.clock.next_cycle();
        self.wired.plan(next, Job::WatchShots);
    }

    /// Looks what has become of everything that flies, and has triggers go off that wait for that. Nobody does so while
    /// nobody is there.
    pub(super) fn watch_shots(&mut self) {
        let is_anybody_there = !self.visitors.is_empty() || !self.residents.is_empty();
        let changes = if is_anybody_there {
            let now = self.wired.clock.time_of_flight();
            self.wired.shots.look(now)
        } else {
            Vec::new()
        };
        self.wired.shots.are_told_of = true;
        for change in changes {
            if self.ground.arrangement.item(change.id).is_some() {
                self.happen(event_of(&change));
            }
        }
        self.wired.shots.are_told_of = false;
        if self.wired.shots.watched.is_empty() {
            self.wired.shots.is_planned = false;
        } else {
            self.plan_watch();
        }
    }

    /// Whether a piece has a variable that says something of its last throw.
    pub(super) fn has_shot_fact(&self, id: ItemId, name: &str) -> bool {
        let now = self.wired.clock.time_of_flight();
        self.wired.shots.has(id, name, now)
    }

    /// What that variable is, if it has a number.
    pub(super) fn fact_of_shot(&self, id: ItemId, name: &str) -> Option<i32> {
        let now = self.wired.clock.time_of_flight();
        self.wired.shots.number(id, name, now)
    }
}

/// What triggers hear of something about a throw that is not as it was.
fn event_of(change: &Change) -> Event {
    let became = match (change.before, change.after) {
        (None, _) => Moments::GOT,
        (_, None) => Moments::LOST,
        (Some(before), Some(after)) if after > before => Moments::RAISED,
        _ => Moments::LOWERED,
    };
    let numbers = [change.before, change.after].map(Option::unwrap_or_default);
    Event {
        varied: Some(Varied {
            table: None,
            origin: Origins::WIRED,
            variable: Variable::BuiltIn(format!("{PREFIX}{}", change.name)),
            holder: Holder::Furni,
            became,
            numbers: numbers.into(),
        }),
        ..Event::new(Cause::Varied, None).with(change.id)
    }
}

#[cfg(test)]
mod tests {
    use super::{Change, MOST, SQUARE, Shot, Shots, TOLD};
    use crate::floor::Position;
    use crate::furniture::ItemId;

    /// What the emulator's own class makes of throws that came up at random. Each line has where one begins and ends, with
    /// the heights in hundredths, when it was thrown, how long it takes and what is told of it. After that come its squares
    /// with how many people and pieces stood on each, or only how many squares there are if those are too many to write down.
    /// The rest is what its variables are at some moments: `-` for what is not told, and `yes` for what has no number.
    const THROWN: &str = include_str!("../../../tests/golden/wired_thrown.txt");

    fn numbers(text: &str) -> Vec<i32> {
        let parts = text.split([' ', ',']);
        parts.filter_map(|part| part.parse().ok()).collect()
    }

    fn square(x: i32, y: i32) -> Position {
        let part = |number| u16::try_from(number).unwrap_or_default();
        Position::new(part(x), part(y))
    }

    /// The bit for each variable in the order of the recording.
    const ALL: i32 = 0b111_1111;

    #[test]
    fn a_throw_goes_on_its_way_as_in_the_emulator() {
        let mut count = 0;
        for line in THROWN.lines().filter(|line| !line.starts_with('#')) {
            let mut parts = line.split(" | ");
            let begins = parts.next().map(numbers).unwrap_or_default();
            assert_eq!(begins.len(), 9, "{line}");
            let [x, y, z, to_x, to_y, to_z, began, takes, tells] = *begins else {
                return;
            };
            let way = parts.next().unwrap_or_default();
            let stood: Vec<_> = way.split(' ').map(numbers).collect();
            let there = |at: Position| {
                let stood = stood.iter().find_map(|stood| match **stood {
                    [x, y, people, pieces] if square(x, y) == at => Some([people, pieces]),
                    _ => None,
                });
                let count = |many| usize::try_from(many).unwrap_or_default();
                stood.unwrap_or_default().map(count)
            };
            let (from, to) = (square(x, y), square(to_x, to_y));
            let height = |z: i32| f64::from(z) / 100.0;
            let time = |time: i32| u64::try_from(time).unwrap_or_default();
            let shot = Shot::new(
                (from, height(z)),
                (to, height(to_z)),
                (time(began), u16::try_from(takes).unwrap_or(u16::MAX)),
                tells,
                there,
            );
            let squares = Shot::way(from, to);
            if let [squares_there] = *numbers(way) {
                assert_eq!(i32::try_from(squares.len()), Ok(squares_there), "{line}");
            } else {
                let there = stood.iter().filter_map(|stood| match **stood {
                    [x, y, ..] => Some(square(x, y)),
                    _ => None,
                });
                let there: Vec<_> = there.collect();
                assert_eq!(squares, there, "{line}");
            }
            for moment in parts {
                let (at, theirs) = moment.split_once(' ').unwrap_or_default();
                let now = at.parse().unwrap_or_default();
                let ours = TOLD.iter().copied().chain([SQUARE]).map(|name| {
                    let number = shot.number(name, now);
                    match number.map(|number| number.to_string()) {
                        Some(number) => number,
                        None if shot.has(name, now) => "yes".to_owned(),
                        None => "-".to_owned(),
                    }
                });
                assert_eq!(ours.collect::<Vec<_>>().join(" "), theirs, "{line}");
                count += 1;
            }
        }
        assert!(count > 900, "only {count} moments");
    }

    /// Two squares to the east, half a second for each.
    fn thrown(now: u64) -> Shot {
        let (from, to) = ((square(0, 0), 0.0), (square(2, 0), 0.0));
        Shot::new(from, to, (now, 1_000), ALL, |_| [1, 0])
    }

    #[test]
    fn what_becomes_of_a_throw_is_seen_once_and_nobody_looks_when_it_has_landed() {
        let mut shots = Shots::default();
        let id = ItemId::new(7);
        let change = |name, before, after| Change {
            id,
            name,
            before,
            after,
        };
        shots.begin(id, thrown(0), 0);
        assert_eq!(shots.look(0), []);
        let half = [
            change("tiles_travelled", Some(0), Some(1)),
            change("user_collisions", Some(0), Some(1)),
        ];
        assert_eq!(shots.look(500), half);
        assert_eq!(shots.look(600), []);
        let end = [
            change("tiles_travelled", Some(1), Some(2)),
            change("user_collisions", Some(1), Some(2)),
            change("is_travelling", Some(1), None),
        ];
        assert_eq!(shots.look(1_000), end);
        assert_eq!(shots.watched, []);
        let behind = "@projectile.animation.tiles_travelled";
        assert_eq!(
            shots.number(id, behind, 9_000),
            Some(2),
            "it is still known"
        );

        shots.forget(id);
        assert_eq!(shots.number(id, behind, 9_000), None);
        assert!(!shots.has(id, behind, 9_000));
    }

    #[test]
    fn the_oldest_throws_are_forgotten_first() {
        let mut shots = Shots::default();
        let most = i32::try_from(MOST).unwrap_or(i32::MAX);
        for id in 0..most {
            shots.begin(ItemId::new(id), thrown(0), 0);
        }
        // The first is thrown again, and so the second is the oldest.
        shots.begin(ItemId::new(0), thrown(0), 0);
        shots.begin(ItemId::new(most), thrown(0), 0);
        assert_eq!(shots.all.len(), MOST);
        assert_eq!(shots.watched.len(), MOST);
        assert!(shots.all.contains_key(&ItemId::new(0)));
        assert!(!shots.all.contains_key(&ItemId::new(1)));
    }
}
