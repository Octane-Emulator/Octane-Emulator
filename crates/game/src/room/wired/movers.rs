//! The effects that move furniture.

use std::cmp::Reverse;

use super::event::{Cause, Event, Who};
use super::moves::{Manner, Move, is_as_high};
use super::stack::Scene;
use crate::floor::{Direction, Position, TileState};
use crate::furniture::placing::Obstacle;
use crate::furniture::wired::{
    Aspects, Course, Flock, FurniSource, Heading, Lift, Looks, Patrol, Snapshot, Turn,
};
use crate::furniture::{FloorItem, ItemId};
use crate::room::Room;
use crate::room::visitor::Client;
use crate::walking::Unit;

/// The four straight ways, in the order a chase looks at them.
pub(super) const STRAIGHT: [Direction; 4] = [
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::West,
];

/// How far away a chase sees somebody, and from how far away somebody is run from in a straight line.
pub(super) const SIGHT: u32 = 3;

/// How many ways a piece tries that cannot go on.
const TRIES: u32 = 7;

impl<C: Client> Room<C> {
    /// Something has run into somebody. Whoever waits for that has their turn once this is done.
    fn collide(&mut self, who: Who, id: ItemId) {
        self.happen(Event::new(Cause::Collided, Some(who)).with(id).by_wired());
    }

    /// The square of a piece a number of squares further on, if it is floor.
    pub(super) fn floor_ahead(
        &self,
        from: Position,
        way: Direction,
        beyond: u32,
    ) -> Option<Position> {
        let square = self.ground.layout.step(from, way, beyond)?;
        let tile = self.ground.layout.tile(square)?;
        (tile.state() != TileState::Invalid).then_some(square)
    }

    /// Puts furniture back the way it was. What did not have its looks recorded itself is dealt those of
    /// the others, one after the other by chance.
    pub(super) fn restore(
        &mut self,
        manner: &Manner,
        was: &Snapshot,
        targets: &[ItemId],
        who: Option<Who>,
    ) {
        if was.source == FurniSource::Picked {
            for looks in &was.looks {
                self.restore_one(manner, looks.id, looks, was, who);
            }
            return;
        }
        let mut dealt = was.looks.clone();
        self.chance.shuffle(&mut dealt);
        for (&id, looks) in targets.iter().zip(dealt.iter().cycle()) {
            self.restore_one(manner, id, looks, was, who);
        }
    }

    fn restore_one(
        &mut self,
        manner: &Manner,
        id: ItemId,
        looks: &Looks,
        was: &Snapshot,
        who: Option<Who>,
    ) {
        if was.aspects.state && self.is_in_another_state(id, &looks.state) {
            self.put_in_state(id, looks.state.clone(), who, false);
        }
        self.restore_place(manner, id, looks, was.aspects);
    }

    /// Whether something is in another state than was recorded, and can be put back in that.
    pub(super) fn is_in_another_state(&self, id: ItemId, state: &str) -> bool {
        let item = self.ground.arrangement.item(id);
        item.is_some_and(|item| {
            item.is_restorable() && state != Looks::NO_STATE && state != item.state
        })
    }

    /// Puts a piece back where it was, as far as that matters.
    pub(super) fn restore_place(
        &mut self,
        manner: &Manner,
        id: ItemId,
        looks: &Looks,
        aspects: Aspects,
    ) {
        let Some(piece) = self.piece(id) else {
            return;
        };
        let rotation = if aspects.rotation {
            match piece.item.definition.drawing.facings() {
                Some(facings) => facings.restored(piece.rotation, looks.rotation),
                None => Direction::from_rotation(looks.rotation.into()),
            }
        } else {
            piece.rotation
        };
        let turns = rotation != piece.rotation;
        if aspects.position {
            let (x, y) = looks.square;
            let to = Position::new(x, y);
            let z = if aspects.altitude { looks.z } else { piece.z };
            let is_elsewhere = to != piece.position || turns || !is_as_high(z, piece.z);
            if is_elsewhere && self.is_clear(manner, &piece, to, rotation) {
                let step = Move {
                    to,
                    rotation,
                    z: Some(z),
                    picked: None,
                    slides: !turns,
                    escort: None,
                };
                self.go(manner, id, step);
            }
        } else if aspects.altitude {
            if turns || !is_as_high(looks.z, piece.z) {
                let step = Move {
                    z: Some(looks.z),
                    ..Move::turn(piece.position, rotation)
                };
                self.go(manner, id, step);
            }
        } else if turns && self.fits(&piece, piece.position, rotation) {
            self.go(manner, id, Move::turn(piece.position, rotation));
        }
    }

    /// Moves furniture by a square and turns it, each piece once in a cycle at most.
    pub(super) fn nudge(
        &mut self,
        effect: ItemId,
        manner: &Manner,
        mut furniture: Vec<ItemId>,
        heading: Heading,
        turn: Turn,
    ) {
        let cycle = self.wired.clock.cycle();
        let restacks = heading == Heading(0) && turn == Turn(0);
        if restacks {
            self.chance.shuffle(&mut furniture);
        }
        for id in furniture {
            let has_moved = |memory: &mut super::memory::Memory| memory.has_moved(id, cycle);
            if self.wired.memory(effect).is_none_or(has_moved) {
                continue;
            }
            let Some(piece) = self.piece(id) else {
                continue;
            };
            let foreseen = self.wired.memory(effect);
            let foreseen = foreseen.and_then(|memory| memory.take_foreseen(id, cycle));
            let step = if restacks {
                self.on_top(&piece)
            } else {
                self.nudged(manner, &piece, (heading, foreseen), turn)
            };
            if step.is_some_and(|step| self.go(manner, id, step))
                && let Some(memory) = self.wired.memory(effect)
            {
                memory.move_piece(id, cycle);
            }
        }
    }

    /// Where a piece goes that is put on top of what else is on its square, if it is not there yet.
    fn on_top(&self, piece: &FloorItem) -> Option<Move> {
        let others = self.ground.arrangement.at(piece.position);
        let others: Vec<&FloorItem> = others
            .filter(|other| other.item.id != piece.item.id)
            .collect();
        if !others.iter().any(|other| other.z >= piece.z) {
            return None;
        }
        let top = others.iter().map(|other| other.top()).reduce(f64::max);
        Some(Move {
            z: top,
            ..Move::turn(piece.position, piece.rotation)
        })
    }

    /// Where a piece goes that is moved some way and turned. If it has been settled already which way that is, it is that.
    fn nudged(
        &mut self,
        manner: &Manner,
        piece: &FloorItem,
        (heading, foreseen): (Heading, Option<Direction>),
        turn: Turn,
    ) -> Option<Move> {
        let rotation = if turn.0 > 0 {
            let facings = piece.item.definition.drawing.facings();
            let ways = turn.from(piece.rotation, facings);
            *self.chance.pick(&ways)?
        } else {
            piece.rotation
        };
        let to = match heading.ways() {
            [] => piece.position,
            ways => {
                let any = foreseen.or_else(|| self.chance.pick(ways).copied());
                self.floor_ahead(piece.position, any?, 0)?
            }
        };
        let turns = rotation != piece.rotation;
        if to == piece.position && !turns {
            return None;
        }
        match self.obstacle(manner, piece, to, rotation) {
            Some(Obstacle::Somebody(_)) if to == piece.position => {}
            None => {}
            Some(_) => return None,
        }
        Some(Move {
            slides: !turns,
            ..Move::turn(to, rotation)
        })
    }

    /// Has furniture go after people: each piece goes a square towards whoever it sees nearest in a straight
    /// line, or strolls on if it sees nobody. It runs into whoever is right beside it.
    pub(super) fn chase(&mut self, effect: ItemId, manner: &Manner, furniture: Vec<ItemId>) {
        for id in furniture {
            let Some(piece) = self.piece(id) else {
                continue;
            };
            let target = self.nearest_in_sight(&piece);
            if let Some((_, who, 0)) = target {
                self.collide(who, id);
                continue;
            }
            let ways = self.ways_on(manner, &piece);
            let towards = target.map(|(way, _, _)| way);
            let last = self.wired.memory(effect).and_then(|memory| memory.way(id));
            let way = towards.filter(|way| ways.contains(way));
            let Some(way) = way.or_else(|| self.stroll(ways, last)) else {
                continue;
            };
            if let Some(memory) = self.wired.memory(effect) {
                memory.set_out(id, way);
            }
            if let Some(to) = self.floor_ahead(piece.position, way, 0) {
                self.go(manner, id, Move::slide(&piece, to));
            }
        }
    }

    /// Whoever a piece sees nearest, in which direction, and how many squares are between them.
    fn nearest_in_sight(&mut self, piece: &FloorItem) -> Option<(Direction, Who, u32)> {
        let from = piece.position;
        for between in 0..SIGHT {
            let mut seen = Vec::new();
            for way in STRAIGHT {
                let Some(square) = self.ground.layout.step(from, way, between) else {
                    continue;
                };
                if self.is_in_sight(piece, way, between) {
                    let people = self.visitors.iter();
                    let people = people.filter(|visitor| visitor.unit.position() == square);
                    seen.extend(people.map(|v| (way, Who::Visitor(v.visit), between)));
                }
            }
            if let Some(&nearest) = self.chance.pick(&seen) {
                return Some(nearest);
            }
        }
        None
    }

    /// Whether a piece sees a square with so many in between. One that covers a single square has to fit on
    /// each of those. A larger one looks past everything, but for whoever is on it.
    pub(super) fn is_in_sight(&self, piece: &FloorItem, way: Direction, between: u32) -> bool {
        let mut squares = piece.footprint();
        let is_small = squares.next().is_some() && squares.next().is_none();
        let ahead = |beyond| self.ground.layout.step(piece.position, way, beyond);
        if is_small {
            return (0..between).all(|beyond| {
                ahead(beyond).is_some_and(|square| self.fits(piece, square, piece.rotation))
            });
        }
        ahead(between).is_some_and(|seen| piece.footprint().all(|own| own != seen))
    }

    /// The ways a piece may go on that chases somebody.
    fn ways_on(&self, manner: &Manner, piece: &FloorItem) -> Vec<Direction> {
        let is_open = |way: &Direction| {
            let tile = self.ground.layout.tile_in_front(piece.position, *way);
            let Some(tile) = tile.filter(|tile| tile.state() != TileState::Blocked) else {
                return false;
            };
            let top = self.ground.arrangement.top(tile.position(), None);
            self.is_clear(manner, piece, tile.position(), piece.rotation)
                && top.is_none_or(|top| top.item.definition.allows_stacking)
                && tile.allows_stacking()
        };
        STRAIGHT.into_iter().filter(is_open).collect()
    }

    /// The way a piece goes that sees nobody, or cannot get to them. It does not turn back unless there is no
    /// other way.
    fn stroll(&mut self, mut ways: Vec<Direction>, last: Option<Direction>) -> Option<Direction> {
        let back = last.map(Direction::opposite);
        match *ways {
            [first, second] if back.is_some() => {
                Some(if back == Some(first) { second } else { first })
            }
            [] | [_] | [_, _] => self.chance.pick(&ways).copied(),
            _ => {
                ways.retain(|&way| Some(way) != back);
                self.chance.pick(&ways).copied()
            }
        }
    }

    /// Has furniture run from people: each piece goes a square away from whoever is nearest. Somebody right
    /// beside it runs into it.
    pub(super) fn flee(&mut self, manner: &Manner, furniture: Vec<ItemId>) {
        for id in furniture {
            let Some(piece) = self.piece(id) else {
                continue;
            };
            let from = piece.position;
            let Some((who, nearest)) = self.nearest_to(from, |_| true) else {
                continue;
            };
            if distance(nearest, from) <= 1 {
                self.collide(who, id);
                continue;
            }
            for way in self.ways_away(from, nearest) {
                if let Some(to) = self.floor_ahead(from, way, 0)
                    && self.is_clear(manner, &piece, to, piece.rotation)
                    && self.go(manner, id, Move::slide(&piece, to))
                {
                    break;
                }
            }
        }
    }

    /// The ways something on a square tries to run from whoever is nearest, one after the other.
    pub(super) fn ways_away(
        &mut self,
        from: Position,
        nearest: Position,
    ) -> impl Iterator<Item = Direction> + use<C> {
        let in_line =
            |at: Position| (at.x == from.x || at.y == from.y) && distance(at, from) <= SIGHT;
        let in_line = self.nearest_to(from, in_line).map(|(_, at)| at);
        let straight = in_line.and_then(|at| Direction::towards(at, from));
        let (away, back) = if from.y >= nearest.y {
            (Direction::South, Direction::North)
        } else {
            (Direction::North, Direction::South)
        };
        straight.into_iter().chain([Direction::East, away, back])
    }

    /// The person nearest to a square, of those who are somewhere that counts, and where they are.
    pub(super) fn nearest_to(
        &mut self,
        square: Position,
        counts: impl Fn(Position) -> bool,
    ) -> Option<(Who, Position)> {
        let people = self.visitors.iter();
        let people = people.map(|v| (Who::Visitor(v.visit), v.unit.position()));
        let people: Vec<_> = people.filter(|&(_, at)| counts(at)).collect();
        let least = people.iter().map(|&(_, at)| distance(at, square)).min()?;
        let nearest: Vec<_> = people
            .into_iter()
            .filter(|&(_, at)| distance(at, square) == least)
            .collect();
        self.chance.pick(&nearest).copied()
    }

    /// Has furniture go on the way it goes. Each piece first finds a way it can, and then all of them go.
    pub(super) fn patrol(
        &mut self,
        effect: ItemId,
        manner: &Manner,
        patrol: &Patrol,
        furniture: &[ItemId],
    ) {
        let mut courses = Vec::new();
        for &id in furniture {
            let Some(piece) = self.piece(id) else {
                continue;
            };
            let course = self
                .wired
                .memory(effect)
                .and_then(|memory| memory.course(id));
            let mut course = course.unwrap_or_else(|| {
                let set = patrol.courses.iter().find(|course| course.id == id);
                set.copied().unwrap_or(Course {
                    id,
                    way: patrol.start,
                    facing: piece.rotation,
                })
            });
            self.look_ahead(manner, &piece, patrol, &mut course);
            courses.push(course);
        }
        if let Some(memory) = self.wired.memory(effect) {
            memory.keep_courses(&courses);
        }
        for course in courses {
            self.go_on(manner, course);
        }
    }

    /// Turns a piece until it can go on, or has tried every way.
    fn look_ahead(
        &mut self,
        manner: &Manner,
        piece: &FloorItem,
        patrol: &Patrol,
        course: &mut Course,
    ) {
        let mut ahead = self.floor_ahead(piece.position, course.way, 0);
        for _ in 0..TRIES {
            if ahead.is_some_and(|to| self.may_go_on(manner, piece, to, patrol.hits_people)) {
                return;
            }
            course.way = patrol.detour.after(course.way).unwrap_or_else(|| {
                let any = self.chance.pick(&Direction::ALL);
                any.copied().unwrap_or(course.way)
            });
            // Where there is no floor it goes by what it last saw.
            ahead = self.floor_ahead(piece.position, course.way, 0).or(ahead);
        }
    }

    /// Whether a piece need not turn before a square. People may be in the way, if it is to run into them;
    /// bots and pets always are, and it stops there.
    fn may_go_on(
        &self,
        manner: &Manner,
        piece: &FloorItem,
        to: Position,
        hits_people: bool,
    ) -> bool {
        if !self.fits(piece, to, piece.rotation) {
            return false;
        }
        let is_person = |square| matches!(self.everybody_at(square).first(), Some(Who::Visitor(_)));
        match self.obstacle(manner, piece, to, piece.rotation) {
            Some(Obstacle::Somebody(square)) => hits_people || !is_person(square),
            _ => true,
        }
    }

    /// Has a piece go a square on the way it has found. One that has been turned is turned back first, which
    /// takes it a square further by itself.
    fn go_on(&mut self, manner: &Manner, course: Course) {
        let Some(piece) = self.piece(course.id) else {
            return;
        };
        let to = self.ground.layout.step(piece.position, course.way, 0);
        if piece.rotation != course.facing {
            let Some(to) = to.filter(|&to| self.fits(&piece, to, course.facing)) else {
                return;
            };
            self.go(manner, course.id, Move::turn(to, course.facing));
        }
        let (Some(to), Some(piece)) = (to, self.piece(course.id)) else {
            return;
        };
        match self.obstacle(manner, &piece, to, piece.rotation) {
            None => {
                self.go(manner, course.id, Move::slide(&piece, to));
            }
            Some(Obstacle::Somebody(_)) => {
                if let Some(&who) = self.everybody_at(to).first() {
                    self.collide(who, course.id);
                }
            }
            Some(Obstacle::NoRoom) => {}
        }
    }

    /// Moves furniture some squares along the walls. What goes nowhere is not touched.
    pub(super) fn shift(&mut self, manner: &Manner, furniture: Vec<ItemId>, columns: i8, rows: i8) {
        if (columns, rows) == (0, 0) {
            return;
        }
        for id in furniture {
            let Some(piece) = self.piece(id) else {
                continue;
            };
            let Position { x, y } = piece.position;
            let to = x
                .checked_add_signed(columns.into())
                .zip(y.checked_add_signed(rows.into()))
                .map(|(x, y)| Position::new(x, y));
            if let Some(to) = to.filter(|&to| self.ground.layout.holds(to)) {
                self.go(manner, id, Move::slide(&piece, to));
            }
        }
    }

    /// Moves furniture all together, so that the first piece comes to where somebody or something is, or as
    /// far from there as is set. If any of it would not get to a square, none of it goes. On the way the
    /// first piece that does not fit stops those that come after it.
    pub(super) fn move_together(&mut self, effect: ItemId, flock: &Flock, scene: &Scene) {
        let furniture = self.furniture_for(&flock.picks, scene);
        let mut pieces: Vec<FloorItem> = furniture
            .into_iter()
            .filter_map(|id| self.piece(id))
            .collect();
        let target = if flock.to_people {
            let people = self.people_for(flock.users, scene);
            let first = people.first().and_then(|&who| self.unit_of(who));
            first.map(Unit::position)
        } else {
            let others = self.furniture_from(flock.beside, std::iter::empty(), scene);
            let first = others.first().and_then(|&id| self.piece(id));
            first.map(|piece| piece.position)
        };
        let (Some(first), Some(target)) = (pieces.first(), target) else {
            return;
        };
        let columns = i32::from(target.x) + i32::from(flock.columns) - i32::from(first.position.x);
        let rows = i32::from(target.y) + i32::from(flock.rows) - i32::from(first.position.y);
        if (columns, rows) == (0, 0) {
            return;
        }
        let there = |from: Position| {
            let to = |from: u16, by: i32| u16::try_from(i32::from(from) + by).ok();
            let to = Position::new(to(from.x, columns)?, to(from.y, rows)?);
            self.ground.layout.holds(to).then_some(to)
        };
        if pieces.iter().any(|piece| there(piece.position).is_none()) {
            return;
        }

        pieces.sort_by_key(|piece| Reverse(along(piece, (columns.signum(), rows.signum()))));
        let moves: Vec<(ItemId, Move)> = pieces
            .iter()
            .filter_map(|piece| Some((piece.item.id, Move::slide(piece, there(piece.position)?))))
            .collect();
        let manner = self.manner_of(effect, scene);
        for (id, step) in moves {
            if !self.go(&manner, id, step) {
                break;
            }
        }
    }

    /// Moves furniture by two squares, those that go ahead first, so that they are not in the way of the
    /// others. What cannot go stays where it is. Clients are told of it in the order it was picked.
    ///
    /// The emulator says it is one square, but it is the one beyond that it asks for.
    pub(super) fn step_together(&mut self, manner: &Manner, furniture: &[ItemId], way: Direction) {
        let before = self.wired.news.sliding();
        let mut pieces: Vec<FloorItem> =
            furniture.iter().filter_map(|&id| self.piece(id)).collect();
        pieces.sort_by_key(|piece| Reverse(along(piece, way.offset())));
        for piece in pieces {
            let layout = &self.ground.layout;
            let ahead = layout.step(piece.position, way, 1);
            let takes_more = |to: &Position| {
                let tile = layout.tile(*to);
                tile.is_some_and(|tile| tile.allows_stacking())
            };
            if let Some(to) = ahead.filter(takes_more) {
                self.go(manner, piece.item.id, Move::slide(&piece, to));
            }
        }
        self.wired.news.put_in_order(before, furniture);
    }

    /// Raises or lowers furniture where it is. It is put down there, unless an extra says how it moves.
    pub(super) fn raise(&mut self, manner: &Manner, furniture: Vec<ItemId>, lift: Lift) {
        for id in furniture {
            if let Some(piece) = self.piece(id) {
                let step = Move {
                    z: Some(lift.from(piece.z)),
                    ..Move::turn(piece.position, piece.rotation)
                };
                self.go(manner, id, step);
            }
        }
    }

    /// The square on some side of another, with so many in between.
    pub(super) fn square_beside(&self, of: Position, side: i32, beyond: u32) -> Option<Position> {
        match side.checked_rem(8) {
            // There is no side with a number below nothing, and what is put there comes to be on the same square.
            Some(side) if side >= 0 => {
                let way = Direction::from_rotation(side);
                self.ground.layout.step(of, way, beyond)
            }
            _ => Some(of),
        }
    }

    /// Moves a piece next to one of some others, a little further away each time.
    pub(super) fn join(
        &mut self,
        effect: ItemId,
        manner: &Manner,
        id: ItemId,
        beside: &[ItemId],
        side: i32,
        gap: u8,
    ) {
        let Some(&target) = self.chance.pick(beside) else {
            return;
        };
        let (Some(piece), Some(beside)) = (self.piece(id), self.piece(target)) else {
            return;
        };
        let Some(memory) = self.wired.memory(effect) else {
            return;
        };
        let last = memory.gap(target);
        let far = last.map_or(0, |last| last.saturating_add(gap.into()));

        let square = |beyond: u32| self.square_beside(beside.position, side, beyond);
        let takes_more = |square: &Position| {
            let tile = self.ground.layout.tile(*square);
            tile.is_some_and(|tile| tile.allows_stacking())
        };
        let found = square(far).filter(takes_more).map(|to| (to, far));
        let Some((to, far)) = found.or_else(|| Some((square(0)?, 0))) else {
            return;
        };
        let has_gone = self.go(manner, id, Move::slide(&piece, to));
        if (has_gone || last.is_none())
            && let Some(memory) = self.wired.memory(effect)
        {
            memory.keep_gap(target, if has_gone { far } else { 0 });
        }
    }
}

/// How far ahead a piece is of others that go the same way.
fn along(piece: &FloorItem, (columns, rows): (i32, i32)) -> i32 {
    i32::from(piece.position.x) * columns + i32::from(piece.position.y) * rows
}

/// How many squares one has to go from one to the other, without going across corners.
pub(super) fn distance(one: Position, other: Position) -> u32 {
    u32::from(one.x.abs_diff(other.x)) + u32::from(one.y.abs_diff(other.y))
}
