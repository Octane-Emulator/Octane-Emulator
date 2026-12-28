//! A football that follows whoever walks into it, one square for each of their steps, until they stop or turn.
//!
//! It goes far once they stop on it, step off it straight ahead, or click it from beside it. One that is hit while it
//! rolls goes on in a zigzag.

use super::Task;
use crate::floor::{Direction, Position};
use crate::furniture::ItemId;
use crate::room::Room;
use crate::room::visitor::Client;
use crate::room::wired::Who;

/// How long it takes to begin rolling, in thousandths of a second.
const BEGINS_AFTER: u64 = 50;

/// How hard it is shot, and what each square takes off that.
const SHOT: i32 = 55;
const PER_SQUARE: i32 = 11;

/// The states it has: it lies, it is dribbled, it is shot.
const LIES: &str = "0";
const DRIBBLED: &str = "2";
const FLIES: &str = "5";

/// How such a ball rolls.
#[derive(Debug, Clone, Copy)]
struct Shot {
    way: Direction,
    /// How hard it still goes. Nothing is a dribble.
    force: i32,
    is_dribble: bool,
    /// The two ways it goes by turns, and whether the second is next.
    zigzag: Option<([Direction; 2], bool)>,
    /// How many squares it has gone since it bounced.
    since_bounce: Option<u32>,
    serial: u64,
}

/// Such a ball.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Dribble {
    /// The way the last one went who stepped onto it.
    way: Option<Direction>,
    shot: Option<Shot>,
}

/// How long it takes for the next square with what force is left, in thousandths of a second. `None` if it stops.
const fn wait_with(force: i32) -> Option<u64> {
    match force {
        44 | 55 => Some(100),
        33 => Some(200),
        22 => Some(250),
        11 => Some(500),
        _ => None,
    }
}

fn turned(way: Direction, by: i32) -> Direction {
    Direction::from_rotation(i32::from(way.rotation()) + by)
}

impl<C: Client> Room<C> {
    /// Somebody clicks it.
    pub(super) fn shoot(&mut self, who: Who, id: ItemId) {
        self.send_flying(who, id, SHOT);
    }

    /// Somebody has stepped onto it.
    pub(super) fn dribble(&mut self, who: Who, id: ItemId) {
        let ball = self.ground.arrangement.floor_item(id);
        let at = ball.map(|ball| ball.position);
        let goal = self.unit_of(who).map(crate::walking::Unit::goal);
        let way = self.way_of(who);
        self.games.dribbles.entry(id).or_default().way = way;
        self.send_flying(who, id, if goal == at { SHOT } else { 0 });
    }

    /// Somebody has stepped off it, to this square.
    pub(super) fn stop_dribbling(
        &mut self,
        who: Who,
        id: ItemId,
        (from, to): (Position, Position),
    ) {
        let way = Direction::towards(from, to);
        let dribble = self.games.dribbles.entry(id).or_default();
        if way.is_some() && dribble.way == way {
            return self.shoot(who, id);
        }
        dribble.shot = None;
        self.put_in(id, LIES);
    }

    fn send_flying(&mut self, who: Who, id: ItemId, force: i32) {
        let Some(way) = self.way_of(who) else { return };
        let serial = self.games.next_serial();
        let dribble = self.games.dribbles.entry(id).or_default();
        let was_flying = dribble.shot.is_some_and(|shot| !shot.is_dribble);
        let zigzag = was_flying && force > 0;
        dribble.shot = Some(Shot {
            way,
            force,
            is_dribble: force == 0,
            zigzag: zigzag.then(|| ([turned(way, -1), turned(way, 1)], false)),
            since_bounce: None,
            serial,
        });
        self.timetable.plan(BEGINS_AFTER, Task::Dribble(id, serial));
    }

    /// Whether it cannot go to a square. It does not get out by the door.
    fn is_blocked(&self, at: Option<Position>) -> bool {
        let layout = &self.ground.layout;
        let tile = at.and_then(|at| layout.tile(at));
        !tile.is_some_and(|tile| tile.is_walkable()) || at == Some(layout.door())
    }

    /// The square it goes to, and which way that is. It may have to bounce for it.
    fn aim_shot(&self, from: Position, shot: &mut Shot) -> Option<(Position, Direction)> {
        let ahead = |way| self.ground.layout.step(from, way, 0);
        let is_free = |way: &Direction| !self.is_blocked(ahead(*way));
        if let Some(([one, other], is_other)) = &mut shot.zigzag {
            let (first, second) = if *is_other {
                (*other, *one)
            } else {
                (*one, *other)
            };
            let way = if is_free(&first) {
                *is_other = !*is_other;
                first
            } else {
                [second, shot.way].into_iter().find(is_free)?
            };
            return Some((ahead(way)?, way));
        }
        if !is_free(&shot.way) {
            shot.way = self.bounced(from, shot.way);
            shot.since_bounce = Some(0);
        }
        Some((ahead(shot.way)?, shot.way))
    }

    /// The way it goes on after it has hit something.
    fn bounced(&self, from: Position, way: Direction) -> Direction {
        if !way.is_diagonal() {
            return way.opposite();
        }
        let is_wall = |side| self.is_blocked(self.ground.layout.step(from, side, 0));
        // It goes to one side and ahead at once. Off a wall to the side it goes on ahead, and the other way round.
        let (one, other) = (turned(way, -1), turned(way, 1));
        let (across, ahead) = if one.offset().0 == 0 {
            (other, one)
        } else {
            (one, other)
        };
        let rotation = i32::from(way.rotation());
        match (is_wall(across), is_wall(ahead)) {
            (true, false) => Direction::from_rotation(-rotation),
            (false, true) => Direction::from_rotation(4 - rotation),
            _ => way.opposite(),
        }
    }

    /// It rolls on to the next square, or comes to lie still.
    pub(super) fn dribble_on(&mut self, id: ItemId, serial: u64) {
        let shot = self
            .games
            .dribbles
            .get(&id)
            .and_then(|dribble| dribble.shot);
        let Some(mut shot) = shot.filter(|shot| shot.serial == serial) else {
            return;
        };
        let from = self.ground.arrangement.floor_item(id);
        let Some(from) = from.map(|ball| ball.position) else {
            return;
        };
        let next = self.aim_shot(from, &mut shot);
        let Some((to, way)) = next.filter(|&(to, _)| self.ground.layout.tile(to).is_some()) else {
            return self.stop_shot(id);
        };
        if let Some(gone) = &mut shot.since_bounce {
            *gone += 1;
            let is_somebody_there = self.visitors.iter().any(|v| v.unit.position() == to);
            if *gone > 1 && !shot.is_dribble && is_somebody_there {
                shot.way = shot.way.opposite();
                shot.since_bounce = Some(0);
            }
        }
        shot.force -= PER_SQUARE;
        self.put_in(id, if shot.is_dribble { DRIBBLED } else { FLIES });
        if let Some(dribble) = self.games.dribbles.get_mut(&id) {
            dribble.shot = Some(shot);
        }
        if !shot.is_dribble {
            match wait_with(shot.force) {
                Some(wait) => self.timetable.plan(wait, Task::Dribble(id, serial)),
                None => self.stop_shot(id),
            }
        }
        self.carry_ball(id, to, Some(way));
        self.save(id);
    }

    fn stop_shot(&mut self, id: ItemId) {
        if let Some(dribble) = self.games.dribbles.get_mut(&id) {
            dribble.shot = None;
        }
        self.put_in(id, LIES);
    }
}
