//! Somebody in the room: a user, a pet or a bot.
//!
//! A unit is sent somewhere with [`Unit::send_to`], takes one step each room cycle with
//! [`Unit::tick`], and is told to the clients with [`Unit::announce`]. The rules are the reference
//! implementation's `RoomUnit`, for a floor with no furniture on it.
//!
//! # What waits for the layers it needs
//!
//! Sitting and lying down, walking on and off furniture, standing on top of it and being turned
//! away by a gate need items; riding needs pets. Until items exist nothing makes a square a seat, so
//! a step onto one is refused, as the reference implementation refuses a seat square with no chair
//! on it.

use std::collections::{BTreeMap, VecDeque};

use super::grid::Grid;
use super::rules::Rules;
use super::search::Search;
use super::status::Status;
use crate::floor::{Direction, Position, height};

/// How much ground a unit covers in one cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pace {
    /// One square.
    #[default]
    Walk,
    /// Two squares, until no more than two are left.
    Fast,
}

/// Somebody in the room.
#[derive(Debug, Clone, PartialEq)]
pub struct Unit {
    id: i32,
    position: Position,
    height: f64,
    /// Where the clients last heard the unit was. They draw a step from here to where it is now.
    announced_position: Position,
    announced_height: f64,
    goal: Position,
    path: VecDeque<Position>,
    body: Direction,
    head: Direction,
    statuses: BTreeMap<Status, String>,
    pace: Pace,
    may_walk: bool,
    announcement_due: bool,
    steps_walked: u32,
}

/// What the clients are told about a unit: one record of the room's status packet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusRecord {
    /// The unit, by its number in this room.
    pub id: i32,
    /// Where the unit was when it was last told about.
    pub position: Position,
    /// How high it was then, as text.
    pub height: String,
    /// Which way its head faces.
    pub head: Direction,
    /// Which way its body faces.
    pub body: Direction,
    /// What it is doing: `/key value/key value/`.
    pub statuses: String,
}

impl Unit {
    /// A unit standing in a room, at the height it stands at.
    #[must_use]
    pub const fn new(id: i32, position: Position, height: f64, facing: Direction) -> Self {
        Self {
            id,
            position,
            height,
            announced_position: position,
            announced_height: height,
            goal: position,
            path: VecDeque::new(),
            body: facing,
            head: facing,
            statuses: BTreeMap::new(),
            pace: Pace::Walk,
            may_walk: true,
            announcement_due: false,
            steps_walked: 0,
        }
    }

    /// The unit's number in this room.
    #[must_use]
    pub const fn id(&self) -> i32 {
        self.id
    }

    /// The square it is on. While it walks this is the square it is stepping onto.
    #[must_use]
    pub const fn position(&self) -> Position {
        self.position
    }

    /// How high it stands.
    #[must_use]
    pub const fn height(&self) -> f64 {
        self.height
    }

    /// Where it is going, or where it is when it is going nowhere.
    #[must_use]
    pub const fn goal(&self) -> Position {
        self.goal
    }

    /// The squares still ahead of it.
    pub fn path(&self) -> impl Iterator<Item = Position> {
        self.path.iter().copied()
    }

    /// Which way its body faces.
    #[must_use]
    pub const fn body(&self) -> Direction {
        self.body
    }

    /// Which way its head faces.
    #[must_use]
    pub const fn head(&self) -> Direction {
        self.head
    }

    /// How many steps it has taken since it last set off from standing.
    #[must_use]
    pub const fn steps_walked(&self) -> u32 {
        self.steps_walked
    }

    /// Whether it has somewhere to be and is free to go there.
    ///
    /// This stays true of a unit whose way was blocked, or that stopped beside an occupied square:
    /// it is not where it was sent. It stands still all the same, having no path.
    #[must_use]
    pub fn is_walking(&self) -> bool {
        self.may_walk && self.position != self.goal
    }

    /// Sets how much ground it covers in a cycle.
    pub const fn set_pace(&mut self, pace: Pace) {
        self.pace = pace;
    }

    /// Holds the unit where it is, or lets it go again. A held unit keeps its path and walks on when
    /// it is let go.
    pub const fn allow_walking(&mut self, allowed: bool) {
        self.may_walk = allowed;
    }

    /// The value of a status, if the unit has it.
    #[must_use]
    pub fn status(&self, status: Status) -> Option<&str> {
        self.statuses.get(&status).map(String::as_str)
    }

    /// The unit with a status it has from the start. Unlike one it is given later, it is no news: the
    /// clients hear of it when they first hear of the unit.
    #[must_use]
    pub fn with_status(mut self, status: Status, value: impl Into<String>) -> Self {
        self.statuses.insert(status, value.into());
        self
    }

    /// Gives the unit a status, for the clients to hear of at the next cycle.
    pub fn set_status(&mut self, status: Status, value: impl Into<String>) {
        self.statuses.insert(status, value.into());
        self.announcement_due = true;
    }

    /// Takes a status away, for the clients to hear of at the next cycle.
    pub fn clear_status(&mut self, status: Status) {
        if self.statuses.remove(&status).is_some() {
            self.announcement_due = true;
        }
    }

    /// Puts the unit on a square without walking there, going nowhere.
    pub fn place(&mut self, position: Position, height: f64) {
        self.position = position;
        self.height = height;
        self.announced_position = position;
        self.announced_height = height;
        self.statuses.remove(&Status::Move);
        self.stand_here();
        self.announcement_due = true;
    }

    /// Sends the unit to a square, and says whether there is a way there.
    ///
    /// When there is none, a unit already walking carries on to where it was going, as in Habbo, and
    /// one standing stays where it is.
    pub fn send_to(
        &mut self,
        search: &mut Search,
        grid: &impl Grid,
        rules: &Rules,
        goal: Position,
    ) -> bool {
        let may_stand_there =
            grid.tile(goal).is_some_and(|tile| tile.is_walkable()) || grid.may_override(goal);
        let path = if may_stand_there {
            search.route(grid, rules, self.position, goal)
        } else {
            Vec::new()
        };
        let mid_walk = self.statuses.contains_key(&Status::Move);

        if path.is_empty() {
            if !mid_walk || self.path.is_empty() {
                self.stand_here();
            }
            return false;
        }

        if !mid_walk {
            self.steps_walked = 0;
        }
        self.goal = goal;
        self.path = path.into();
        true
    }

    /// Stops the unit on the square it is on.
    pub fn stop(&mut self) {
        self.clear_status(Status::Move);
        self.stand_here();
    }

    /// Turns the unit towards a square: the body unless it is sitting, and the head as far as it
    /// goes, which is an eighth turn from the body. One lying down does not turn.
    pub fn look_at(&mut self, position: Position) {
        if self.statuses.contains_key(&Status::Lay) {
            return;
        }
        // Its own square is no direction. The reference implementation turns it north, which the
        // look packet's handler avoids by not asking.
        let Some(direction) = Direction::towards(self.position, position) else {
            return;
        };

        if !self.statuses.contains_key(&Status::Sit) {
            self.body = direction;
        }
        if direction.eighths_from(self.body) <= 1 {
            self.head = direction;
        }
        self.announcement_due = true;
    }

    /// One room cycle: the next step of its path, if it is walking. Says whether the clients have to
    /// be told, which is then done with [`announce`](Self::announce).
    pub fn tick(&mut self, grid: &impl Grid, rules: &Rules) -> bool {
        if self.is_walking()
            && let Some(next) = self.path.pop_front()
        {
            self.step(grid, rules, next);
            return true;
        }

        // The cycle after the last step, the unit has arrived.
        self.clear_status(Status::Move);
        std::mem::take(&mut self.announcement_due)
    }

    /// What to tell the clients, once.
    ///
    /// The record says where the unit was, and its `mv` status where it is stepping to, so taking a
    /// record moves on where the next one will start from. Every client in the room gets the same
    /// record; asking again gives a different one.
    pub fn announce(&mut self) -> StatusRecord {
        let mut statuses = String::from("/");
        for (status, value) in &self.statuses {
            statuses.push_str(status.key());
            statuses.push(' ');
            statuses.push_str(value);
            statuses.push('/');
        }

        let record = StatusRecord {
            id: self.id,
            position: self.announced_position,
            height: height::text(self.announced_height),
            head: self.head,
            body: self.body,
            statuses,
        };
        self.announced_position = self.position;
        self.announced_height = self.height;
        record
    }

    /// Takes a step, or ends the walk where something is in the way.
    fn step(&mut self, grid: &impl Grid, rules: &Rules, next: Position) {
        self.statuses.retain(|status, _| !status.ends_on_step());

        // Going fast, whether the unit may override a square is still asked of the one it skips, as
        // the reference implementation asks it.
        let may_override = grid.may_override(next);
        let mut next = next;
        if self.pace == Pace::Fast && self.path.len() > 1 {
            next = self.path.pop_front().unwrap_or(next);
        }

        let (Some(from), Some(to)) = (grid.tile(self.position), grid.tile(next)) else {
            self.path.clear();
            return;
        };
        // The path was found some cycles ago; the room may have changed since. Unlike the search,
        // this makes no exception for somebody standing by the door.
        let is_taken = grid.is_occupied(next) && !rules.allow_walkthrough;
        let may_enter = to.is_walkable() && !is_taken && rules.allow_rise(from, to);
        if !may_enter && !may_override {
            self.path.clear();
            return;
        }

        if let Some(direction) = Direction::towards(self.position, next) {
            self.body = direction;
            self.head = direction;
        }
        self.steps_walked = self.steps_walked.saturating_add(1);

        self.announced_position = self.position;
        self.announced_height = self.height;
        self.position = next;
        // On bare floor a unit stands on the floor the model gives, whatever may be stacked there.
        self.height = f64::from(to.model_height());
        self.statuses.insert(
            Status::Move,
            format!("{},{},{}", next.x, next.y, height::text(self.height)),
        );
    }

    /// Makes where the unit is where it is going.
    ///
    /// The path goes too. The reference implementation leaves it, and a unit then moved by something
    /// else, a roller for one, would set off along squares left over from an earlier walk.
    fn stand_here(&mut self) {
        self.goal = self.position;
        self.path.clear();
    }
}
