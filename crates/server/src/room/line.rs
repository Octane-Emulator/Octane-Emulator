//! The lines of people who wait for a place in a room that is full.
//!
//! A place that comes free is held for whoever was first in line, until their client has come to it. So
//! nobody who happens to walk in takes it from them. Who is in the hotel, how many are in a room and what
//! anybody is told is the hotel's business.

use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

/// What somebody waits to do in a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aim {
    /// To watch, which gets them no further: whoever is first in line gets in.
    Watch,
    /// To go in.
    Visit,
}

impl Aim {
    /// The one a client means by a number.
    #[must_use]
    pub const fn from_wire(number: i32) -> Option<Self> {
        match number {
            1 => Some(Self::Watch),
            2 => Some(Self::Visit),
            _ => None,
        }
    }
}

/// Where in a line somebody is, as they are told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    /// Who.
    pub user: i32,
    /// What they wait for.
    pub aim: Aim,
    /// Whether they are in the club, whose members are counted apart.
    pub is_in_club: bool,
    /// How many of their kind are before them.
    pub ahead: i32,
}

/// A room, as far as it matters for how many fit in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hall {
    /// Which.
    pub room: i32,
    /// How many people are in it.
    pub crowd: i32,
    /// How many may be.
    pub max_users: i32,
}

/// The lines before all rooms.
#[derive(Debug)]
pub struct Lines {
    /// How long a place is held for whoever it is for.
    holds_for: Duration,
    lines: BTreeMap<i32, Line>,
}

#[derive(Debug, Default)]
struct Line {
    waiting: Vec<(i32, Aim)>,
    /// For whom a place is held, and until when.
    held: HashMap<i32, Instant>,
}

impl Line {
    fn leave(&mut self, user: i32) -> bool {
        let before = self.waiting.len();
        self.waiting.retain(|&(other, _)| other != user);
        self.waiting.len() < before
    }

    fn is_over(&self) -> bool {
        self.waiting.is_empty() && self.held.is_empty()
    }
}

impl Lines {
    /// Lines before rooms in which places are held for so long.
    #[must_use]
    pub const fn new(holds_for: Duration) -> Self {
        Self {
            holds_for,
            lines: BTreeMap::new(),
        }
    }

    /// Puts somebody at the end of the line, wherever in it they were.
    pub fn join(&mut self, room: i32, user: i32, aim: Aim) {
        let line = self.lines.entry(room).or_default();
        line.leave(user);
        line.waiting.push((user, aim));
    }

    /// Has somebody wait for something else, in the same place. Says whether they are in the line.
    pub fn switch(&mut self, room: i32, user: i32, aim: Aim) -> bool {
        let line = self.lines.get_mut(&room);
        let place = line.and_then(|line| line.waiting.iter_mut().find(|(other, _)| *other == user));
        place.map(|place| place.1 = aim).is_some()
    }

    /// Takes somebody out of a line, and lets go of the place held for them. Says whether they were in it.
    pub fn leave(&mut self, room: i32, user: i32) -> bool {
        let Some(line) = self.lines.get_mut(&room) else {
            return false;
        };
        line.held.remove(&user);
        let was_in_line = line.leave(user);
        self.tidy();
        was_in_line
    }

    /// Takes somebody who is about to enter a room out of every line, and lets go of every place held for
    /// them. Says before which other rooms something has changed, and before that one if they were in line.
    pub fn leave_all(&mut self, user: i32, entered: i32) -> Vec<i32> {
        let mut changed = Vec::new();
        for (&room, line) in &mut self.lines {
            let had_place = line.held.remove(&user).is_some();
            if line.leave(user) || had_place && room != entered {
                changed.push(room);
            }
        }
        self.tidy();
        changed
    }

    /// Whether somebody is in line for a room.
    #[must_use]
    pub fn is_waiting(&self, room: i32, user: i32) -> bool {
        let line = self.lines.get(&room);
        line.is_some_and(|line| line.waiting.iter().any(|&(other, _)| other == user))
    }

    /// Ends a line, and says who was in it.
    pub fn end(&mut self, room: i32) -> Vec<i32> {
        let line = self.lines.remove(&room).unwrap_or_default();
        line.waiting.into_iter().map(|(user, _)| user).collect()
    }

    /// Holds a place for somebody.
    pub fn hold(&mut self, room: i32, user: i32, until: Instant) {
        self.lines.entry(room).or_default().held.insert(user, until);
    }

    /// Whether there is a place for somebody. What is held for others is taken.
    #[must_use]
    pub fn has_place(&mut self, hall: Hall, user: i32, now: Instant) -> bool {
        let line = self.lines.get(&hall.room);
        let is_held = line.is_some_and(|line| line.held.get(&user).is_some_and(|&end| end > now));
        is_held || self.has_room(hall, now)
    }

    /// Whether fewer people are in a room, or have a place held in it, than fit in. Nobody has one any more
    /// who has not come in time.
    fn has_room(&mut self, hall: Hall, now: Instant) -> bool {
        let line = self.lines.get_mut(&hall.room);
        let held = line.map_or(0, |line| {
            line.held.retain(|_, end| *end > now);
            line.held.len()
        });
        let held = i32::try_from(held).unwrap_or(i32::MAX);
        hall.crowd.saturating_add(held) < hall.max_users
    }

    /// Whose turn it is, if there is a place: the first in line who is still in the hotel. It is held for
    /// them from now on. The error is that there is no place, and that nothing has changed.
    ///
    /// # Errors
    ///
    /// [`NoPlace`] when the room is full.
    pub fn next(
        &mut self,
        hall: Hall,
        now: Instant,
        is_here: impl Fn(i32) -> bool,
    ) -> Result<Option<(i32, Aim)>, NoPlace> {
        if !self.has_room(hall, now) {
            return Err(NoPlace);
        }
        let Some(line) = self.lines.get_mut(&hall.room) else {
            return Ok(None);
        };
        let first = line.waiting.iter().position(|&(user, _)| is_here(user));
        let gone = first.map_or(line.waiting.len(), |first| first.saturating_add(1));
        let next = line
            .waiting
            .drain(..gone)
            .next_back()
            .filter(|_| first.is_some());
        self.tidy();
        if let Some((user, _)) = next
            && let Some(until) = now.checked_add(self.holds_for)
        {
            self.hold(hall.room, user, until);
        }
        Ok(next)
    }

    /// Where everybody in a line is. `is_in_club` does not know those who are not in the hotel.
    #[must_use]
    pub fn positions(&self, room: i32, is_in_club: impl Fn(i32) -> Option<bool>) -> Vec<Position> {
        let mut positions: Vec<Position> = Vec::new();
        let waiting = self.lines.get(&room).map(|line| line.waiting.as_slice());
        for &(user, aim) in waiting.unwrap_or_default() {
            let Some(is_in_club) = is_in_club(user) else {
                continue;
            };
            let before = positions.iter();
            let ahead = before.filter(|other| (other.aim, other.is_in_club) == (aim, is_in_club));
            positions.push(Position {
                user,
                aim,
                is_in_club,
                ahead: i32::try_from(ahead.count()).unwrap_or(i32::MAX),
            });
        }
        positions
    }

    fn tidy(&mut self) {
        self.lines.retain(|_, line| !line.is_over());
    }
}

/// A room is full.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the room is full")]
pub struct NoPlace;
