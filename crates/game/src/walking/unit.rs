//! Somebody in the room: a user, a pet or a bot.
//!
//! A unit is sent somewhere with [`Unit::send_to`], takes one step each room cycle with
//! [`Unit::tick`], and is told to the clients with [`Unit::announce`]. The rules are the reference
//! implementation's `RoomUnit`.
//!
//! A unit that comes to a stop on a seat or a bed sits or lies down on it at the next cycle. One
//! that something is done to while it stands there, such as a chair being pulled away, is told with
//! [`Unit::settle`].
//!
//! It may also be told to sit or lie down on the floor, wherever it is. It then stays that way until
//! it sets off again. In the reference implementation somebody who has once lain down like this can
//! neither turn nor lie down on a bed for as long as they are in the room.
//!
//! One that [rides](Bond::Rides) another is one higher than the ground, and the other
//! follows it.

use std::collections::{BTreeMap, VecDeque};

use super::grid::Grid;
use super::rules::Rules;
use super::search::Search;
use super::status::Status;
use super::surface::{Cover, Rest, Seat};
use crate::floor::{Direction, Position, TileState, height};

/// What the client is told of somebody who sits on the floor: how high they sit, and that they may
/// get up again, for which it then has a button.
const SITTING_ON_THE_FLOOR: &str = "0.55 1";
/// What it is told of somebody who lies there.
const LYING_ON_THE_FLOOR: &str = "0.5";
/// How far below what is under them somebody is who sits on it, once it has changed.
const SITTING_DEPTH: f64 = 0.5;

/// How much ground a unit covers in one cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pace {
    /// One square.
    #[default]
    Walk,
    /// Two squares, until no more than two are left.
    Fast,
}

/// How much higher somebody is who sits on a horse.
pub(crate) const IN_THE_SADDLE: f64 = 1.0;

/// What a unit has to do with another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Bond {
    /// Nothing.
    #[default]
    None,
    /// It is on the other. It neither sits nor lies down, nor walks fast.
    Rides,
    /// It has the other on it.
    Carries,
}

/// Somebody in the room.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each goes on and off by itself, whatever the others are"
)]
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
    /// Whether it faces whichever way it likes.
    may_turn: bool,
    announcement_due: bool,
    /// Whether it sits down anew at the next cycle, though it may be sitting already: it has just
    /// arrived, or its seat has changed height under it.
    sits_anew: bool,
    /// Whether it sits or lies where it is because it was told to, and not on something to sit or lie
    /// on. What it is on then has no say in it until it sets off again, not even if it was on its way when
    /// it was told and has come to a seat since.
    rests_by_choice: bool,
    steps_walked: u32,
    /// How many it has taken in all, so that one can be told from the next.
    strides: u32,
    /// A square it may cross though nobody else may.
    crossing: Option<Position>,
    hold: Option<Hold>,
    /// Squares that it will be turned away from.
    barred: [Option<Position>; 2],
    /// The one it has been turned away from.
    turned_away: Option<Position>,
    /// The pulse until which clients see it do something where it is.
    still_until: Option<u64>,
    bond: Bond,
    is_horse: bool,
    breeds: bool,
}

/// While something takes a unit along, the clients are told of that and not of where the unit is, or it
/// would jump to and fro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Hold {
    until: u64,
    /// What the unit was doing when it was last told about.
    pose: Pose,
}

/// How a unit rests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pose {
    Standing,
    Sitting,
    Lying,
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
            may_turn: true,
            announcement_due: false,
            sits_anew: false,
            rests_by_choice: false,
            steps_walked: 0,
            strides: 0,
            crossing: None,
            hold: None,
            barred: [None; 2],
            turned_away: None,
            still_until: None,
            bond: Bond::None,
            is_horse: false,
            breeds: false,
        }
    }

    /// The unit's number in this room.
    #[must_use]
    pub const fn id(&self) -> i32 {
        self.id
    }

    /// The same as a horse, which can go over fences.
    #[must_use]
    pub(crate) const fn of_horse(mut self) -> Self {
        self.is_horse = true;
        self
    }

    /// Whether it can go into a nest from now on that another is in.
    pub(crate) const fn let_breed(&mut self, breeds: bool) {
        self.breeds = breeds;
    }

    /// Whether it can go into a nest that another is in.
    pub(crate) const fn breeds(&self) -> bool {
        self.breeds
    }

    /// Says what it has to do with another.
    pub const fn set_bond(&mut self, bond: Bond) {
        self.bond = bond;
    }

    /// Whether it has somebody on it.
    #[must_use]
    pub fn is_ridden(&self) -> bool {
        self.bond == Bond::Carries
    }

    fn rides(&self) -> bool {
        self.bond == Bond::Rides
    }

    /// How much higher it is than what it is over.
    fn lift(&self) -> f64 {
        if self.rides() { IN_THE_SADDLE } else { 0.0 }
    }

    /// Whether it can go onto a fence, and if so, over its bar as well.
    pub(crate) fn goes_over(&self) -> Option<bool> {
        (self.rides() || self.is_horse).then_some(self.bond != Bond::None)
    }

    /// Has it jump over what is ahead of it, if it comes straight at it and goes on behind it. Says whether it does.
    pub(crate) fn jump_over(&mut self, is_bar: impl Fn(Position) -> bool) -> bool {
        let is_straight = self.body.rotation().is_multiple_of(2);
        let behind: VecDeque<Position> = self.path().filter(|&at| !is_bar(at)).collect();
        let jumps = is_straight && !behind.is_empty() && behind.len() < self.path.len();
        if jumps {
            self.path = behind;
        }
        jumps
    }

    /// Has it be under whoever is on it: it takes the step they take, or is just there. Says whether the clients have
    /// to be told.
    pub(crate) fn follow(&mut self, rider: &Self) -> bool {
        let height = rider.height - IN_THE_SADDLE;
        let has_moved = self.position != rider.position;
        let is_told = self.statuses.remove(&Status::Move).is_some()
            || has_moved
            || (self.height - height).abs() > 0.01;
        let steps = has_moved && rider.statuses.contains_key(&Status::Move);
        if steps {
            self.announced_position = self.position;
            self.announced_height = self.height;
            self.statuses
                .insert(Status::Move, step_to(rider.position, height));
        } else if is_told {
            self.announced_position = rider.position;
            self.announced_height = height;
        }
        if has_moved {
            self.face(rider.body);
        }
        self.position = rider.position;
        self.height = height;
        self.stand_here();
        std::mem::take(&mut self.announcement_due) || is_told
    }

    /// The square it is on. While it walks this is the square it is stepping onto.
    #[must_use]
    pub const fn position(&self) -> Position {
        self.position
    }

    /// Where the clients last heard it was.
    #[must_use]
    pub(crate) const fn announced_position(&self) -> Position {
        self.announced_position
    }

    /// How high it stands.
    #[must_use]
    pub const fn height(&self) -> f64 {
        self.height
    }

    /// How high what carries it is: itself, or the horse it is on.
    #[must_use]
    pub(crate) fn foot(&self) -> f64 {
        self.height - self.lift()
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

    /// Which step it took last, of all it has ever taken.
    #[must_use]
    pub(crate) const fn strides(&self) -> u32 {
        self.strides
    }

    /// The square it may cross though nobody else may, if there is one.
    #[must_use]
    pub const fn may_cross(&self) -> Option<Position> {
        self.crossing
    }

    /// Lets it cross a square that nobody else may, or no longer.
    pub const fn let_across(&mut self, square: Option<Position>) {
        self.crossing = square;
    }

    /// Says which squares it will be turned away from.
    pub(crate) const fn bar(&mut self, squares: [Option<Position>; 2]) {
        self.barred = squares;
    }

    /// The square it has been turned away from, told once.
    pub(crate) const fn take_turned_away(&mut self) -> Option<Position> {
        self.turned_away.take()
    }

    /// Whether it is free to go anywhere.
    #[must_use]
    pub const fn may_walk(&self) -> bool {
        self.may_walk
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

    /// Has the unit keep facing the way it does, or lets it look around again.
    pub const fn allow_turning(&mut self, allowed: bool) {
        self.may_turn = allowed;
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

    /// Has the unit hold up a sign, which the clients are [shown](Self::show_sign) once.
    pub(crate) fn hold_up(&mut self, sign: u8) {
        self.statuses.insert(Status::Sign, sign.to_string());
    }

    /// What to tell the clients of a unit that holds up a sign. It does not any more, which is no news to them.
    pub(crate) fn show_sign(&mut self) -> Option<StatusRecord> {
        self.status(Status::Sign)?;
        let is_due = self.announcement_due;
        let record = self.announce();
        self.announcement_due = is_due;
        self.statuses.remove(&Status::Sign);
        Some(record)
    }

    /// Takes a status away, for the clients to hear of at the next cycle.
    pub fn clear_status(&mut self, status: Status) {
        if self.statuses.remove(&status).is_some() {
            self.announcement_due = true;
        }
    }

    /// Takes away every status but these, for the clients to hear of at the next cycle.
    pub fn keep_statuses(&mut self, which: impl Fn(Status) -> bool) {
        let had = self.statuses.len();
        self.statuses.retain(|&status, _| which(status));
        self.announcement_due |= self.statuses.len() < had;
    }

    /// Has the unit do something on the spot, such as sleep in a nest or hang from a tree. What it is
    /// on has no say in it until it sets off again, or is [done](Self::get_done) with it.
    pub fn pose(&mut self, status: Status, value: impl Into<String>) {
        self.rests_by_choice = true;
        self.set_status(status, value);
    }

    /// Ends whatever the unit was doing on the spot. It is standing, or down again at the next cycle
    /// if it is on a seat or a bed.
    pub fn get_done(&mut self) {
        self.rests_by_choice = false;
        self.keep_statuses(|_| false);
    }

    /// Ends some of what the unit was doing on the spot, as [`get_done`](Self::get_done) does all.
    pub fn get_done_with(&mut self, which: &[Status]) {
        self.rests_by_choice = false;
        self.keep_statuses(|status| !which.contains(&status));
    }

    /// Has the unit go no further than the square it is stepping onto.
    pub fn halt(&mut self) {
        self.stand_here();
    }

    /// Has the unit not set off, if it has not yet. On its way it goes on to where it was going.
    pub(crate) fn stay(&mut self) {
        if self.status(Status::Move).is_none() || self.path.is_empty() {
            self.stand_here();
        }
    }

    /// Puts the unit on a square without walking there, going nowhere.
    pub fn place(&mut self, position: Position, height: f64) {
        let height = height + self.lift();
        self.position = position;
        self.height = height;
        self.announced_position = position;
        self.announced_height = height;
        self.statuses.remove(&Status::Move);
        self.stand_here();
        self.announcement_due = true;
    }

    /// What to tell the clients of a unit that is about to be [put](Self::place) on a square, for them to see it walk
    /// there.
    pub(crate) fn glide(&mut self, to: Position, height: f64, facing: Direction) -> StatusRecord {
        self.face(facing);
        let height = height + self.lift();
        self.statuses.insert(Status::Move, step_to(to, height));
        self.announce()
    }

    /// Puts the unit on a square it has leapt to. It gets up for that.
    pub fn leap(&mut self, position: Position, height: f64) {
        self.rests_by_choice = false;
        self.place(position, height);
    }

    /// Takes the unit along with what it is on. It stays the way it is, and is going nowhere.
    pub(crate) fn ride(&mut self, position: Position, height: f64) {
        self.position = position;
        self.height = height;
        self.announced_position = position;
        self.announced_height = height;
        self.stand_here();
        self.sits_anew |= self.statuses.contains_key(&Status::Sit);
    }

    /// Has the unit be on another square, for clients to see it get there. What it does there it goes on
    /// doing, but for walking. Whoever rides comes to be that much above the height.
    pub(crate) fn shift(
        &mut self,
        (position, height): (Position, f64),
        body: Direction,
        head: Direction,
    ) {
        let height = height + self.lift();
        self.statuses.remove(&Status::Move);
        self.position = position;
        self.height = height;
        self.is_seen_at(position, height);
        self.stand_here();
        self.body = body;
        self.head = head;
        self.announcement_due = false;
    }

    /// The unit goes down with what it is on, which clients see. If it was on its way somewhere it gets no further,
    /// but it does not count as having got there either: it only sits or lies down of its own accord once it has.
    pub(crate) fn fall(&mut self, height: f64) {
        self.statuses.remove(&Status::Move);
        self.path.clear();
        self.stand_at(height);
        self.announced_position = self.position;
        self.announcement_due = false;
    }

    /// Has the clients hear next that the unit is somewhere.
    pub(crate) const fn is_seen_at(&mut self, position: Position, height: f64) {
        self.announced_position = position;
        self.announced_height = height;
        self.announcement_due = true;
    }

    /// Has the clients hear again of the unit, wherever they believe it to be.
    pub(crate) const fn stop_keeping_still(&mut self) {
        self.still_until = None;
    }

    /// Has the clients hear again where the unit is, which they have seen it get to.
    pub(crate) const fn show_itself(&mut self) {
        self.still_until = None;
        self.announced_position = self.position;
        self.announced_height = self.height;
    }

    /// Whether it faces the way it does for what it sits or lies on.
    pub(crate) fn is_held_by_its_seat(&self) -> bool {
        self.statuses.contains_key(&Status::Lay)
            || (self.statuses.contains_key(&Status::Sit) && !self.rests_by_choice)
    }

    /// Has the step the unit is taking end higher or lower.
    pub(crate) fn step_higher(&mut self, height: f64) {
        self.height = height;
        if let Some(step) = self.statuses.get_mut(&Status::Move) {
            *step = step_to(self.position, height);
        }
    }

    /// Has the clients not hear where the unit is until some time, as long as it stays the way it is.
    pub(crate) fn hold_back(&mut self, until: u64) {
        // What they were told of it before is what still counts.
        let pose = self.hold.map_or_else(|| self.pose_now(), |hold| hold.pose);
        self.hold = Some(Hold { until, pose });
    }

    /// Whether the clients are not to hear where the unit is.
    fn is_held_back(&mut self, now: u64) -> bool {
        let is_held = self.hold.is_some_and(|hold| {
            hold.pose == self.pose_now() && !self.is_walking() && now < hold.until
        });
        if !is_held {
            self.hold = None;
        }
        is_held
    }

    fn pose_now(&self) -> Pose {
        if self.statuses.contains_key(&Status::Lay) {
            Pose::Lying
        } else if self.statuses.contains_key(&Status::Sit) {
            Pose::Sitting
        } else {
            Pose::Standing
        }
    }

    /// Has the clients hear at the next cycle where the unit is.
    pub(crate) const fn tell_again(&mut self) {
        self.announcement_due = true;
    }

    /// Has the clients hear nothing at the next cycle that they were to hear until now.
    pub(crate) const fn is_up_to_date(&mut self) {
        self.announcement_due = false;
    }

    /// Whether the clients are to hear of it at the next cycle, whatever happens until then.
    pub(crate) const fn is_to_be_told(&self) -> bool {
        self.announcement_due
    }

    /// Whether the unit has sat or lain down where there is nothing to do that on.
    pub(crate) fn rests_by_choice(&self) -> bool {
        self.status(Status::Sit) == Some(SITTING_ON_THE_FLOOR)
            || self.status(Status::Lay) == Some(LYING_ON_THE_FLOOR)
    }

    /// Has the unit sit down on the floor, facing along the room's walls. One that lies on something does both.
    pub fn sit_down(&mut self) {
        let lying = self.statuses.get(&Status::Lay).cloned();
        self.rest(Status::Sit, SITTING_ON_THE_FLOOR);
        self.statuses
            .extend(lying.map(|height| (Status::Lay, height)));
    }

    /// Has the unit lie down on the floor, facing along the room's walls. One that sits does both.
    pub fn lie_down(&mut self) {
        let sitting = self.statuses.get(&Status::Sit).cloned();
        self.rest(Status::Lay, LYING_ON_THE_FLOOR);
        self.statuses
            .extend(sitting.map(|height| (Status::Sit, height)));
    }

    /// Has the unit sit no more, without getting up from anything else.
    pub(crate) fn leave_the_seat(&mut self) {
        self.statuses.remove(&Status::Sit);
    }

    /// Has the unit get up. One that stands on a seat or a bed is back in it at the next cycle.
    pub fn get_up(&mut self) {
        self.statuses.remove(&Status::Sit);
        self.statuses.remove(&Status::Lay);
        self.rests_by_choice = false;
        self.face_the_walls();
        self.announcement_due = true;
    }

    fn rest(&mut self, how: Status, value: &str) {
        self.get_up();
        self.rests_by_choice = true;
        self.set_status(how, value);
    }

    /// Turns the body to the nearest of the four ways a room's walls run, leaving the head.
    pub(crate) fn face_the_walls(&mut self) {
        let rotation = self.body.rotation();
        self.body = Direction::from_rotation(i32::from(rotation & !1));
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
        let may_rest_there = matches!(grid.surface(goal).cover, Cover::Seat | Cover::Bed)
            && !grid.is_rest_taken(goal);
        let may_stand_there = grid.tile(goal).is_some_and(|tile| tile.is_walkable())
            || may_rest_there
            || grid.may_override(goal);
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
        self.rests_by_choice = false;
        true
    }

    /// Stops the unit on the square it is on.
    pub fn stop(&mut self) {
        self.clear_status(Status::Move);
        self.stand_here();
    }

    /// Has the unit face a way, head and all.
    pub const fn turn_to(&mut self, direction: Direction) {
        self.face(direction);
        self.announcement_due = true;
    }

    /// Whether it may be turned.
    pub(crate) const fn may_turn(&self) -> bool {
        self.may_turn
    }

    /// Turns the unit towards a square: the body unless it is sitting, and the head as far as it
    /// goes, which is an eighth turn from the body. One lying down does not turn.
    pub fn look_at(&mut self, position: Position) {
        if !self.may_turn || self.statuses.contains_key(&Status::Lay) {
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

    /// Turns only the head towards a square, as one does towards somebody who says something: an
    /// eighth turn from the body, for what lies within two of them. What lies further behind is out
    /// of its sight, and its own square is no direction. Says whether it could see the square.
    pub fn glance_at(&mut self, position: Position) -> bool {
        let Some(direction) = Direction::towards(self.position, position) else {
            return false;
        };
        let [left, right] =
            [-1, 1].map(|turn| Direction::from_rotation(i32::from(self.body.rotation()) + turn));
        self.head = match direction.eighths_from(self.body) {
            0 => self.body,
            1 | 2 if direction.eighths_from(left) < direction.eighths_from(right) => left,
            1 | 2 => right,
            _ => return false,
        };
        self.announcement_due = true;
        true
    }

    /// Turns the head back to where the body faces.
    pub const fn look_ahead(&mut self) {
        self.head = self.body;
        self.announcement_due = true;
    }

    /// One room cycle: the next step of its path, if it is walking, and otherwise sitting or lying
    /// down where it has come to a stop. Says whether the clients have to be told, which is then
    /// done with [`announce`](Self::announce).
    pub fn tick(&mut self, grid: &impl Grid, rules: &Rules) -> bool {
        if self.is_walking()
            && let Some(next) = self.path.pop_front()
        {
            self.step(grid, rules, next);
            return true;
        }

        // The cycle after the last step, the unit has arrived.
        let mut changed = self.statuses.remove(&Status::Move).is_some();
        if self.rides() {
            for rest in [Status::Sit, Status::Lay] {
                changed |= self.statuses.remove(&rest).is_some();
            }
        } else if !self.is_walking() && !self.rests_by_choice {
            match grid.seat(self.position) {
                Seat::Free(seat) if self.sits_anew || self.status(Status::Sit).is_none() => {
                    self.sits_anew = false;
                    self.sit(seat);
                    // Whatever else there is to tell is told with this, and once more next cycle.
                    return true;
                }
                Seat::None => changed |= self.statuses.remove(&Status::Sit).is_some(),
                Seat::Free(_) | Seat::OutOfReach => {}
            }
        }
        // Whoever sits on the floor by choice lies down in a bed that is under them all the same.
        let sits_by_choice = self.status(Status::Sit) == Some(SITTING_ON_THE_FLOOR)
            && self.status(Status::Lay) != Some(LYING_ON_THE_FLOOR);
        if !self.rides() && !self.is_walking() && (!self.rests_by_choice || sits_by_choice) {
            match grid.bed(self.position) {
                Some(bed) if self.status(Status::Lay).is_none() => {
                    self.lie(bed);
                    changed = true;
                }
                Some(_) => {}
                None => changed |= self.statuses.remove(&Status::Lay).is_some(),
            }
        }
        std::mem::take(&mut self.announcement_due) || changed
    }

    /// Puts the unit right after something has changed where it stands: it sits or lies down on what
    /// is there now, or stands on it at the height the square has come to.
    ///
    /// A unit on its way somewhere is put right as well, and walks on from there.
    pub fn settle(&mut self, seat: Option<Rest>, bed: Option<Rest>, standing: f64) {
        if self.rides() {
            self.stand_at(standing + self.lift());
        } else if let Some(seat) = seat {
            self.rests_by_choice = false;
            self.sit(seat);
            self.announced_height = self.height;
        } else if self.status(Status::Sit) == Some(SITTING_ON_THE_FLOOR) {
            self.stand_at(standing - SITTING_DEPTH);
        } else if self.status(Status::Lay) == Some(LYING_ON_THE_FLOOR) {
            self.rests_by_choice = false;
            self.clear_status(Status::Lay);
            self.stand_at(standing);
        } else if self.rests_by_choice {
            self.stand_at(standing);
        } else if self.status(Status::Sit).is_some() {
            self.clear_status(Status::Sit);
            self.stand_at(standing);
        } else if let Some(bed) = bed {
            self.lie(bed);
        } else {
            self.clear_status(Status::Lay);
            self.stand_at(standing);
        }
        self.announcement_due = true;
    }

    /// Has the unit sit down anew at the next cycle, for a seat that has changed height.
    pub const fn sit_anew(&mut self) {
        self.sits_anew = true;
        self.announcement_due = true;
    }

    /// Has what the unit is on be this high.
    pub fn stand_on(&mut self, height: f64) {
        self.stand_at(height + self.lift());
    }

    /// Lifts or lowers the unit where it stands.
    pub const fn stand_at(&mut self, height: f64) {
        self.height = height;
        self.announced_height = height;
        self.announcement_due = true;
    }

    fn sit(&mut self, seat: Rest) {
        self.statuses.insert(Status::Sit, height::text(seat.height));
        self.height = seat.z;
        self.face(seat.facing);
    }

    fn lie(&mut self, bed: Rest) {
        self.position = bed.position;
        self.announced_position = bed.position;
        self.stand_here();
        self.stand_at(bed.z);
        self.face(bed.facing);
        self.set_status(Status::Lay, height::text(bed.height));
    }

    const fn face(&mut self, direction: Direction) {
        self.body = direction;
        self.head = direction;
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

    /// What to tell the clients, if they are to hear where the unit is.
    pub(crate) fn report(&mut self, now: u64) -> Option<StatusRecord> {
        let is_still = self.is_still(now);
        (!self.is_held_back(now) && !is_still).then(|| self.announce())
    }

    /// Turns it where it is, body and all, without the clients being told by its next record.
    pub(crate) const fn aim(&mut self, direction: Direction) {
        self.face(direction);
    }

    /// Clients see it do something where it is, and are not told where that is before some pulse. It is over
    /// as soon as it takes a step.
    pub(crate) const fn keep_still(&mut self, until: u64) {
        self.still_until = Some(until);
    }

    /// Whether the clients see it do something where it is.
    pub(crate) fn is_still(&self, now: u64) -> bool {
        self.still_until.is_some_and(|until| now < until)
    }

    /// Whether the unit is somewhere else than the clients were last told.
    #[must_use]
    pub fn is_ahead_of_clients(&self) -> bool {
        self.announced_position != self.position
            || (self.announced_height - self.height).abs() > 0.01
    }

    /// What to tell the clients of a unit that is somewhere else than they were last told: where it
    /// is now, as if it had been there all along.
    pub fn catch_up(&mut self) -> StatusRecord {
        self.show_itself();
        self.announce()
    }

    /// Takes a step, or ends the walk where something is in the way.
    fn step(&mut self, grid: &impl Grid, rules: &Rules, next: Position) {
        self.still_until = None;
        let had = self.statuses.len();
        self.statuses.retain(|status, _| !status.ends_on_step());
        // Told now, and once more when the unit has come to a stop.
        self.announcement_due |= self.statuses.len() < had;

        // Going fast, whether the unit may override a square is still asked of the one it skips, as
        // the reference implementation asks it.
        let may_override = grid.may_override(next);
        let mut next = next;
        if self.pace == Pace::Fast && !self.rides() && self.path.len() > 1 {
            next = self.path.pop_front().unwrap_or(next);
        }

        let (Some(from), Some(to)) = (grid.tile(self.position), grid.tile(next)) else {
            self.path.clear();
            return;
        };
        // The path was found some cycles ago, and the room may have changed since. Unlike the
        // search, this makes no exception for somebody standing by the door.
        let is_taken = grid.is_occupied(next) && !rules.allow_walkthrough;
        let surface = grid.surface(next);
        let is_last = self.path.is_empty();
        if is_last {
            self.sits_anew = true;
            if is_taken && !may_override {
                return;
            }
        }

        // On bare floor nothing that has changed stops a unit until its last step: it walks through
        // whoever has come to stand in its way. On furniture it stops in front of them. That is what
        // the reference implementation does, whatever it meant to.
        let may_rest = match surface.cover {
            Cover::Bare | Cover::Bed => true,
            Cover::Seat => !grid.is_rest_taken(next),
            Cover::Other => false,
        };
        let may_enter = to.is_walkable() && !is_taken && rules.allow_rise(from, to);
        if !may_enter && !may_rest && !may_override {
            self.path.clear();
            return;
        }
        let is_rest = matches!(to.state(), TileState::Sit | TileState::Lay);
        let is_in_reach = surface
            .foot
            .is_some_and(|foot| foot - self.height <= rules.max_step_height);
        let is_bed = to.state() == TileState::Lay;
        if next == self.goal
            && ((is_rest && !may_override && !is_in_reach) || (is_bed && self.rides()))
        {
            return;
        }

        if self.barred.contains(&Some(next)) {
            self.turned_away = Some(next);
            self.statuses.remove(&Status::Move);
            self.stand_here();
            return;
        }

        if let Some(direction) = Direction::towards(self.position, next) {
            self.face(direction);
        }
        self.steps_walked = self.steps_walked.saturating_add(1);
        self.strides = self.strides.wrapping_add(1);

        self.announced_position = self.position;
        self.announced_height = self.height;
        self.position = next;
        self.height = surface.height + self.lift();
        self.statuses
            .insert(Status::Move, step_to(next, self.height));
        self.hold = None;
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

/// The value of the status of a unit that is stepping onto a square.
fn step_to(square: Position, height: f64) -> String {
    format!("{},{},{}", square.x, square.y, height::text(height))
}
