//! Finding the way from one square of a room to another.
//!
//! A* over the floor, with the reference implementation's walking rules kept as they are, because
//! each of them is visible in the room: which diagonals a unit may cut, how far it may climb or
//! fall, whether it may cross a seat it was not sent to, and whether somebody in the way stops it.
//! The paths are held to the emulator's own search, square for square, by `tests/path_fidelity.rs`.
//!
//! # Two departures, both deliberate
//!
//! **The search owns its working state.** The reference implementation reuses one set of buffers
//! per room behind a lock, and its searches take turns. Here the buffers belong to the [`Search`],
//! which is borrowed exclusively while it runs, so there is nothing to lock.
//!
//! **There is no clock.** The reference implementation gives up after 25 milliseconds and the unit
//! stays where it is, so whether a click works can depend on how busy the machine is. A search ends
//! on its own: each square is expanded at most once, and a floor has at most 65,536 of them.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::layout::Layout;
use crate::tile::{Position, Tile, TileState};

/// What one straight step costs.
pub const MOVEMENT_COST: u32 = 10;

/// What one diagonal step costs.
///
/// The reference implementation has two numbers for this. Its tiles carry a fourteen, which is what
/// a diagonal measures, but only code that nothing calls any more reads it; the search that runs
/// uses eleven. The two disagree where a unit can choose between a few more steps along the sides
/// and fewer across the corners: at eleven it takes the fewer steps.
pub const DIAGONAL_MOVEMENT_COST: u32 = 11;

/// How near the door, in squares, somebody standing stops being an obstacle to a path.
///
/// This is about planning only. A unit still cannot step onto a square somebody stands on when it
/// gets there, so this helps when they have moved on by then, as people arriving usually have.
pub const DOOR_THRESHOLD: f64 = 2.0;

/// How far above a unit a seat may be and still be climbed onto.
const SEAT_CLIMB_LIMIT: f64 = 2.0;

/// The steps a unit may try, straight ones first. Their order changes nothing: which of two equally
/// short paths is found is up to the order squares leave the queue in.
const MOVES: [(i32, i32); 8] = [
    (-1, 0),
    (1, 0),
    (0, -1),
    (0, 1),
    (1, 1),
    (-1, -1),
    (-1, 1),
    (1, -1),
];

/// How many of [`MOVES`] are straight.
const STRAIGHT_MOVES: usize = 4;

/// How a room lets a unit walk.
#[derive(Debug, Clone, Copy, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a setting of its own, from the hotel's configuration or the room's; folding \
              them into one value would hide which is which"
)]
pub struct Rules {
    /// How far a unit may climb in one step, and how far it may fall when falling is not allowed.
    pub max_step_height: f64,
    /// Whether a unit may step down further than it may climb.
    pub allow_falling: bool,
    /// Whether a unit may step diagonally at all.
    pub diagonals: bool,
    /// Whether a diagonal may pass between two squares that are both unwalkable.
    pub retro_diagonals: bool,
    /// Where the door is; see [`DOOR_THRESHOLD`].
    pub door: Option<Position>,
    /// Whether units pass through each other in this room, and may share a square.
    pub allow_walkthrough: bool,
    /// Whether a unit sent to a square somebody stands on walks to the square beside it, rather
    /// than nowhere.
    pub approach_occupied: bool,
}

impl Default for Rules {
    /// The reference implementation's own defaults, for a room with no door to speak of.
    fn default() -> Self {
        Self {
            max_step_height: 1.5,
            allow_falling: true,
            diagonals: true,
            retro_diagonals: false,
            door: None,
            allow_walkthrough: false,
            approach_occupied: true,
        }
    }
}

impl Rules {
    /// Whether the difference in height between two squares can be taken in one step.
    ///
    /// Only a climb onto open floor is limited; a seat has a limit of its own.
    pub(crate) fn allow_rise(&self, from: &Tile, to: &Tile) -> bool {
        let rise = to.stack_height() - from.stack_height();
        let too_far_down = !self.allow_falling && rise < -self.max_step_height;
        let too_far_up = to.state() == TileState::Open && rise > self.max_step_height;

        !too_far_down && !too_far_up
    }
}

/// What walking needs to know about a room, for one unit in it. Never written to.
pub trait Grid {
    /// How many squares across.
    fn width(&self) -> u16;

    /// How many squares down.
    fn length(&self) -> u16;

    /// The square at a position, or nothing where the floor has none.
    fn tile(&self, position: Position) -> Option<&Tile>;

    /// Whether somebody other than the walker, and the pet it rides, stands there.
    fn is_occupied(&self, position: Position) -> bool;

    /// Whether the walker may enter a square whatever its state: a teleporter it is using, a gate
    /// it may open.
    fn may_override(&self, position: Position) -> bool;
}

/// An empty room: every square as its model describes it, and nobody in it.
impl Grid for Layout {
    fn width(&self) -> u16 {
        Self::width(self)
    }

    fn length(&self) -> u16 {
        Self::length(self)
    }

    fn tile(&self, position: Position) -> Option<&Tile> {
        Self::tile(self, position)
    }

    fn is_occupied(&self, _position: Position) -> bool {
        false
    }

    fn may_override(&self, _position: Position) -> bool {
        false
    }
}

/// How many people stand on each square.
///
/// A count and not a flag, because several can share a square: at the door, and anywhere in a room
/// that lets people walk through each other. One of them leaving does not make it free.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Occupied {
    width: u16,
    length: u16,
    counts: Vec<u16>,
}

impl Occupied {
    /// A floor of this size with nobody on it.
    #[must_use]
    pub fn for_floor(width: u16, length: u16) -> Self {
        Self {
            width,
            length,
            counts: vec![0; usize::from(width) * usize::from(length)],
        }
    }

    /// Says somebody came to stand here. A position off the floor is ignored.
    pub fn insert(&mut self, position: Position) {
        if let Some(count) = self.count_mut(position) {
            *count = count.saturating_add(1);
        }
    }

    /// Says somebody who stood here does no longer.
    pub fn remove(&mut self, position: Position) {
        if let Some(count) = self.count_mut(position) {
            *count = count.saturating_sub(1);
        }
    }

    /// Whether anybody stands here.
    #[must_use]
    pub fn contains(&self, position: Position) -> bool {
        node_of(position, self.width, self.length)
            .and_then(|node| self.counts.get(node))
            .is_some_and(|&count| count > 0)
    }

    fn count_mut(&mut self, position: Position) -> Option<&mut u16> {
        let node = node_of(position, self.width, self.length)?;
        self.counts.get_mut(node)
    }
}

/// A room's floor with people standing on it.
#[derive(Debug, Clone, Copy)]
pub struct Floor<'a> {
    layout: &'a Layout,
    occupied: &'a Occupied,
}

impl<'a> Floor<'a> {
    /// A floor and who is standing on it.
    #[must_use]
    pub const fn new(layout: &'a Layout, occupied: &'a Occupied) -> Self {
        Self { layout, occupied }
    }
}

impl Grid for Floor<'_> {
    fn width(&self) -> u16 {
        self.layout.width()
    }

    fn length(&self) -> u16 {
        self.layout.length()
    }

    fn tile(&self, position: Position) -> Option<&Tile> {
        self.layout.tile(position)
    }

    fn is_occupied(&self, position: Position) -> bool {
        self.occupied.contains(position)
    }

    fn may_override(&self, _position: Position) -> bool {
        false
    }
}

/// Where a path has to end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// On the target itself.
    OnTarget,
    /// On the first square reached that is next to the target.
    BesideTarget,
}

/// What a search knows about one square. Each mark is the stamp of the search that made it, so an
/// older search's marks read as no mark at all and nothing has to be wiped between searches.
#[derive(Debug, Clone, Copy, Default)]
struct Node {
    /// The search that last found a way here; `cost` and `parent` belong to it.
    reached: u32,
    /// The search that last finished with this square.
    finished: u32,
    /// What the best way here costs.
    cost: u32,
    /// The square that way comes from.
    parent: usize,
}

/// A pathfinder, with working state it reuses from one search to the next.
///
/// One belongs to whatever owns the room.
#[derive(Debug, Default)]
pub struct Search {
    stamp: u32,
    nodes: Vec<Node>,
    /// Ordered by total cost, then by what remains, then by square, so equal routes always come out
    /// the same way.
    queue: BinaryHeap<Reverse<(u32, u32, usize)>>,
    expanded: usize,
}

impl Search {
    /// A pathfinder that has not run yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// How many squares the last search looked around from, for tests and for looking into a slow
    /// room.
    #[must_use]
    pub const fn expanded(&self) -> usize {
        self.expanded
    }

    /// The way to a square a unit was sent to, or to beside it when somebody stands there and the
    /// room's rules say to come close. Empty when the unit should stay where it is.
    pub fn route(
        &mut self,
        grid: &impl Grid,
        rules: &Rules,
        start: Position,
        target: Position,
    ) -> Vec<Position> {
        // A square that is no floor is refused here even to a unit that may override it, as the
        // reference implementation refuses it before it searches.
        if grid
            .tile(target)
            .is_none_or(|tile| tile.state() == TileState::Invalid)
        {
            return Vec::new();
        }

        let path = self.find(grid, rules, start, target, Ending::OnTarget);
        if path.is_empty()
            && rules.approach_occupied
            && !rules.allow_walkthrough
            && grid.is_occupied(target)
        {
            return self.find(grid, rules, start, target, Ending::BesideTarget);
        }

        path
    }

    /// A shortest path: the squares after `start`, up to and including the one it ends on. Empty
    /// when there is none, and when the start already is the target or, where that will do, beside
    /// it.
    pub fn find(
        &mut self,
        grid: &impl Grid,
        rules: &Rules,
        start: Position,
        target: Position,
        ending: Ending,
    ) -> Vec<Position> {
        let (width, length) = (grid.width(), grid.length());
        let (Some(start_node), Some(target_tile)) =
            (node_of(start, width, length), grid.tile(target))
        else {
            return Vec::new();
        };
        let walk = Walk {
            grid,
            rules,
            target: *target_tile,
            ending,
        };

        self.prepare(usize::from(width) * usize::from(length));
        self.reach(start_node, 0, start_node, walk.estimate(start));

        while let Some(Reverse((_, _, node))) = self.queue.pop() {
            // A square is queued again whenever a cheaper way to it is found, and the cheapest
            // comes off first: the entries behind it are out of date.
            let Some(cost) = self.finish(node) else {
                continue;
            };
            let Some(at) = position_of(node, width) else {
                continue;
            };
            if walk.is_over(at) {
                return self.trace(width, start_node, node);
            }
            let Some(from) = grid.tile(at) else {
                continue;
            };
            self.expanded += 1;

            for (index, offset) in MOVES.into_iter().enumerate() {
                let diagonal = index >= STRAIGHT_MOVES;
                if diagonal && !rules.diagonals {
                    break;
                }
                let Some(next) = step_from(at, offset) else {
                    continue;
                };
                let (Some(next_node), Some(to)) = (node_of(next, width, length), grid.tile(next))
                else {
                    continue;
                };
                if self.is_finished(next_node) {
                    continue;
                }

                if walk.may_step(from, to, diagonal) {
                    let step_cost = if diagonal {
                        DIAGONAL_MOVEMENT_COST
                    } else {
                        MOVEMENT_COST
                    };
                    self.reach(next_node, cost + step_cost, node, walk.estimate(next));
                }
            }
        }

        Vec::new()
    }

    /// Makes the working state ready for a search over this many squares.
    fn prepare(&mut self, squares: usize) {
        if self.nodes.len() < squares {
            self.nodes.resize(squares, Node::default());
        }

        // After four thousand million searches the stamps come round again, and marks from the
        // first of them would read as fresh.
        self.stamp = self.stamp.checked_add(1).unwrap_or_else(|| {
            self.nodes.fill(Node::default());
            1
        });

        self.queue.clear();
        self.expanded = 0;
    }

    /// Records a way to a square and queues it, if it is the first or the cheapest so far.
    fn reach(&mut self, node: usize, cost: u32, parent: usize, estimate: u32) {
        let Some(known) = self.nodes.get_mut(node) else {
            return;
        };
        if known.reached == self.stamp && known.cost <= cost {
            return;
        }

        known.reached = self.stamp;
        known.cost = cost;
        known.parent = parent;
        self.queue.push(Reverse((cost + estimate, estimate, node)));
    }

    /// Finishes with a square and says what reaching it cost, or nothing if that was done before.
    fn finish(&mut self, node: usize) -> Option<u32> {
        let known = self.nodes.get_mut(node)?;
        if known.finished == self.stamp {
            return None;
        }

        known.finished = self.stamp;
        Some(known.cost)
    }

    /// Whether this search has finished with a square.
    fn is_finished(&self, node: usize) -> bool {
        self.nodes
            .get(node)
            .is_some_and(|known| known.finished == self.stamp)
    }

    /// The way back from a square to the start, read forwards.
    fn trace(&self, width: u16, start_node: usize, end_node: usize) -> Vec<Position> {
        let mut path = Vec::new();
        let mut node = end_node;

        while node != start_node {
            let (Some(position), Some(known)) = (position_of(node, width), self.nodes.get(node))
            else {
                break;
            };
            path.push(position);
            node = known.parent;
        }

        path.reverse();
        path
    }
}

/// One search's question: over which floor, by which rules, to where.
struct Walk<'a, G> {
    grid: &'a G,
    rules: &'a Rules,
    target: Tile,
    ending: Ending,
}

impl<G: Grid> Walk<'_, G> {
    /// Whether a path may end here.
    fn is_over(&self, at: Position) -> bool {
        let target = self.target.position();
        if at == target {
            return true;
        }
        if self.ending == Ending::OnTarget {
            return false;
        }

        let (dx, dy) = (at.x.abs_diff(target.x), at.y.abs_diff(target.y));
        if self.rules.diagonals {
            dx.max(dy) == 1
        } else {
            (dx, dy) == (0, 1) || (dx, dy) == (1, 0)
        }
    }

    /// What the rest of the way costs at the least, were nothing in it.
    fn estimate(&self, from: Position) -> u32 {
        let target = self.target.position();
        let dx = u32::from(from.x.abs_diff(target.x));
        let dy = u32::from(from.y.abs_diff(target.y));

        let distance = if self.rules.diagonals {
            MOVEMENT_COST * dx.max(dy) + (DIAGONAL_MOVEMENT_COST - MOVEMENT_COST) * dx.min(dy)
        } else {
            MOVEMENT_COST * (dx + dy)
        };

        match self.ending {
            Ending::OnTarget => distance,
            // One step shorter, and that step may be a diagonal.
            Ending::BesideTarget => distance.saturating_sub(DIAGONAL_MOVEMENT_COST),
        }
    }

    /// Whether the walker may step from one square onto the next.
    ///
    /// The rules come in the reference implementation's order. It matters around the override, which
    /// settles the rules after it and not the ones before.
    fn may_step(&self, from: &Tile, to: &Tile, diagonal: bool) -> bool {
        let is_target = to.position() == self.target.position();

        if diagonal {
            if !self.rules.retro_diagonals && self.is_pinched(from.position(), to.position()) {
                return false;
            }
            if !to.is_walkable() && !is_target {
                return false;
            }
        }

        // The reference implementation measures this climb to the search's target, not to this
        // seat. When the seat is the target, which is somebody clicking a chair, that is the same
        // thing; any other seat is refused a few lines down anyway. It shows only on a seat the
        // walker may override, passed on the way to somewhere more than two higher.
        if to.state() == TileState::Sit
            && self.target.stack_height() - from.stack_height() > SEAT_CLIMB_LIMIT
        {
            return false;
        }

        if self.grid.may_override(to.position()) {
            return true;
        }

        let may_enter = match to.state() {
            TileState::Open => true,
            TileState::Sit | TileState::Lay => is_target,
            TileState::Blocked | TileState::Invalid => false,
        };
        let is_in_the_way = self.grid.is_occupied(to.position())
            && !self.rules.allow_walkthrough
            && !self.is_by_the_door(to.position());

        may_enter && self.rules.allow_rise(from, to) && !is_in_the_way
    }

    /// Whether a diagonal passes between two squares that are both unwalkable. One alone is a
    /// corner, and a unit rounds it.
    fn is_pinched(&self, from: Position, to: Position) -> bool {
        let is_open = |x, y| {
            self.grid
                .tile(Position::new(x, y))
                .is_some_and(|tile| tile.is_walkable())
        };

        !is_open(to.x, from.y) && !is_open(from.x, to.y)
    }

    /// Whether a square is close enough to the door that somebody on it is no obstacle.
    fn is_by_the_door(&self, position: Position) -> bool {
        self.rules
            .door
            .is_some_and(|door| door.distance(position) <= DOOR_THRESHOLD)
    }
}

/// Where a position is when squares are counted row by row, if it is on the floor.
fn node_of(position: Position, width: u16, length: u16) -> Option<usize> {
    (position.x < width && position.y < length)
        .then(|| usize::from(position.y) * usize::from(width) + usize::from(position.x))
}

/// The position a square's number stands for.
fn position_of(node: usize, width: u16) -> Option<Position> {
    let width = usize::from(width);
    let x = u16::try_from(node.checked_rem(width)?).ok()?;
    let y = u16::try_from(node.checked_div(width)?).ok()?;

    Some(Position::new(x, y))
}

/// Where a step lands, unless it falls off the top or the left.
fn step_from(from: Position, (dx, dy): (i32, i32)) -> Option<Position> {
    let x = u16::try_from(i32::from(from.x) + dx).ok()?;
    let y = u16::try_from(i32::from(from.y) + dy).ok()?;

    Some(Position::new(x, y))
}
