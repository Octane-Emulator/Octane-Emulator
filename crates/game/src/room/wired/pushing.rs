//! Moving people.
//!
//! An effect says where somebody is to be. They slide there in half a second unless an extra beside it says
//! how long it takes, or that nothing slides at all. Until that is over clients are not told where they are,
//! for they would have them jump there, and what they have come to be on has not been walked onto yet.

use super::clock::pulses;
use super::event::Who;
use super::moves::{Manner, Through};
use super::news::{Bent, Ride};
use super::teleport::SEAT_DEPTH;
use super::{Job, packet as wired_packet};
use crate::floor::{Direction, Position, TileState};
use crate::furniture::wired::{Bend, Extra, Push, Resume, Shape};
use crate::furniture::{FloorItem, Helper, ItemId};
use crate::room::visitor::Client;
use crate::room::{Room, packet};
use crate::walking::{Status, Unit};

/// How many thousandths of a second longer than they slide clients are not told where people are, unless
/// they are told that it is over.
const GRACE: u32 = 250;

/// Where somebody is to be put.
#[derive(Debug, Clone, Copy)]
struct Shift {
    /// The square clients see them come from.
    from: Position,
    to: Position,
    z: f64,
    body: Direction,
    head: Direction,
    /// Whether clients are told of it together with everything else that comes of the same thing.
    is_joined: bool,
}

/// Somebody who comes to be somewhere else, but has not got there yet.
#[derive(Debug, Clone, Copy)]
pub(super) struct Arrival {
    pub(super) who: Who,
    from: Position,
    to: Position,
    /// What they were on.
    left: Option<ItemId>,
}

/// Somebody who walks on after they have been moved.
#[derive(Debug, Clone, Copy)]
pub(super) struct Departing {
    pub(super) who: Who,
    /// Where they are if nothing else has happened to them.
    at: Position,
    to: Position,
    /// Whether they get up for it, and go there even if they are on their way elsewhere by now.
    insists: bool,
}

/// Whether a piece would be on a square if it had never been turned. That is how the emulator looks at who
/// has walked onto what when it has moved them.
fn covers(piece: &FloorItem, square: Position) -> bool {
    let definition = &piece.item.definition;
    let is_within = |at: u16, corner: u16, size: u16| {
        at.checked_sub(corner)
            .is_some_and(|offset| offset < size.max(1))
    };
    is_within(square.x, piece.position.x, definition.width)
        && is_within(square.y, piece.position.y, definition.length)
}

impl<C: Client> Room<C> {
    /// Pushes somebody by a square and turns them. If there is no going there they are only turned. Somebody
    /// who walks is pushed off the square they are stepping onto, and then goes on to where they were going.
    pub(super) fn push_somebody(&mut self, manner: &Manner, who: Who, push: Push) {
        let who = self.whoever_rides(who);
        let Some(unit) = self.unit_of(who) else {
            return;
        };
        let (is_walking, goal) = (unit.is_walking(), unit.goal());
        let (body, head) = facing_after(push, unit);
        let from = if is_walking {
            unit.announced_position()
        } else {
            unit.position()
        };
        let there = self.beside(unit.position(), push);
        let goes = there.filter(|&(to, z)| {
            let shift = Shift {
                from,
                to,
                z,
                body,
                head,
                is_joined: true,
            };
            self.shift_somebody(manner, who, shift)
        });
        match goes {
            Some((at, _)) if is_walking && goal != at => {
                self.have_walk_on(
                    manner,
                    Departing {
                        who,
                        at,
                        to: goal,
                        insists: true,
                    },
                );
            }
            None if push.spin.is_some() => self.turn_somebody(who, body, true),
            Some(_) | None => {}
        }
    }

    /// Pushes somebody by several squares, one after the other, until something is in the way. Whoever walks
    /// is only turned, and so is whoever cannot be pushed at all.
    pub(super) fn push_far(&mut self, manner: &Manner, who: Who, push: Push, squares: u8) {
        let who = self.whoever_rides(who);
        let Some(unit) = self.unit_of(who) else {
            return;
        };
        let (body, head) = facing_after(push, unit);
        let mut has_gone = false;
        if !unit.is_walking() {
            for _ in 0..squares {
                let from = self.unit_of(who).map(Unit::position);
                let there = from.and_then(|from| Some((from, self.beside(from, push)?)));
                let Some((from, (to, z))) = there else {
                    break;
                };
                let shift = Shift {
                    from,
                    to,
                    z,
                    body,
                    head,
                    is_joined: false,
                };
                if !self.shift_somebody(manner, who, shift) {
                    break;
                }
                has_gone = true;
            }
        }
        if !has_gone && push.spin.is_some() {
            self.turn_somebody(who, body, false);
        }
    }

    /// Puts somebody on a piece of furniture. If they were walking they may go on from there.
    pub(super) fn put_somebody_on(
        &mut self,
        manner: &Manner,
        who: Who,
        piece: ItemId,
        resume: Resume,
    ) {
        let who = self.whoever_rides(who);
        let (Some(unit), Some(piece)) = (self.unit_of(who), self.piece(piece)) else {
            return;
        };
        let (from, goal, to) = (unit.position(), unit.goal(), piece.position);
        let was_walking = unit.is_walking();
        let shift = Shift {
            from,
            to,
            z: piece.top(),
            body: unit.body(),
            head: unit.head(),
            is_joined: false,
        };
        if !self.shift_somebody(manner, who, shift) {
            return;
        }
        let goes_on = match resume {
            Resume::Always => true,
            Resume::IfNearer => to.distance(goal) < from.distance(goal),
            Resume::Never => false,
        };
        if was_walking && goes_on {
            self.have_walk_on(
                manner,
                Departing {
                    who,
                    at: to,
                    to: goal,
                    insists: false,
                },
            );
        }
    }

    /// Puts somebody on a square, as high as people are there, and says whether they could be. Clients are told
    /// at once.
    pub(super) fn put_somebody_at(&mut self, manner: &Manner, who: Who, to: Position) -> bool {
        self.put_somebody_facing(manner, who, to, None)
    }

    /// The same with the way they come to face there, if it is to be another.
    pub(super) fn put_somebody_facing(
        &mut self,
        manner: &Manner,
        who: Who,
        to: Position,
        way: Option<Direction>,
    ) -> bool {
        let who = self.whoever_rides(who);
        let (Some(unit), Some(tile)) = (self.unit_of(who), self.ground.layout.tile(to)) else {
            return false;
        };
        let from = unit.position();
        let (body, head) = (
            way.unwrap_or_else(|| unit.body()),
            way.unwrap_or_else(|| unit.head()),
        );
        let arrangement = &self.ground.arrangement;
        let helper = arrangement.at(to).find(|piece| {
            let helper = piece.item.definition.kind.helper;
            matches!(helper, Some(Helper::Walk | Helper::StackAndWalk))
        });
        let entered = self.entered_at(to);
        let entered = entered.and_then(|id| arrangement.floor_item(id));
        let z = match (helper, entered) {
            (Some(helper), _) => helper.z,
            (None, Some(seat)) if seat.item.definition.is_for_rest() => seat.z,
            (None, Some(piece)) => piece.top(),
            (None, None) => f64::from(tile.model_height()),
        };
        let shift = Shift {
            from,
            to,
            z,
            body,
            head,
            is_joined: false,
        };
        self.shift_somebody(manner, who, shift)
    }

    /// Turns somebody where they are, and tells clients at once.
    pub(super) fn turn_at_once(&mut self, who: Who, way: Direction) {
        self.turn_somebody(who, way, false);
    }

    /// Whoever is on a horse, if that is meant. A horse goes along with them, and nowhere by itself.
    fn whoever_rides(&self, who: Who) -> Who {
        let Who::Pet(pet) = who else { return who };
        let rider = self.companion(pet).and_then(|companion| companion.rider);
        rider.map_or(who, Who::Visitor)
    }

    /// The square beside another somebody is pushed to, and how high they come to stand there.
    fn beside(&self, from: Position, push: Push) -> Option<(Position, f64)> {
        let to = self.ground.layout.step(from, push.way?, 0)?;
        let tile = self.ground.layout.tile(to)?;
        let depth = if tile.state() == TileState::Sit {
            SEAT_DEPTH
        } else {
            0.0
        };
        Some((to, tile.stack_height() - depth))
    }

    /// Whether somebody can be put on a square.
    fn may_be_put(&self, manner: &Manner, who: Who, to: Position) -> bool {
        let Some(tile) = self.ground.layout.tile(to) else {
            return false;
        };
        let through = manner.through.as_ref();
        let is_open = || {
            tile.is_walkable()
                || (tile.state() != TileState::Blocked && self.is_place_to_rest(to))
                || through.is_some_and(|through| self.can_be_in(to, through))
        };
        let is_taken = || {
            let mut there = self.everybody_at(to).into_iter();
            there.any(|other| {
                other != who && !through.is_some_and(|through| through.lets_pass(other))
            })
        };
        tile.state() != TileState::Invalid && is_open() && !is_taken()
    }

    /// Whether nobody is on a square, and what there is on it, if anything, is to sit or lie on.
    fn is_place_to_rest(&self, at: Position) -> bool {
        let arrangement = &self.ground.arrangement;
        !self.is_anyone_at(at) && (arrangement.seat_on_top(at).is_some() || arrangement.is_bed(at))
    }

    fn is_anyone_at(&self, at: Position) -> bool {
        self.visitors
            .iter()
            .any(|visitor| visitor.unit.position() == at)
    }

    /// Whether what is on a square is in nobody's way who goes through some of it.
    fn can_be_in(&self, at: Position, through: &Through) -> bool {
        let passage = &through.furniture;
        let mut is_through_any = false;
        for piece in self.ground.arrangement.at(at) {
            if passage.stops(piece.item.id) {
                return false;
            }
            if passage.lets_through(piece.item.id) {
                is_through_any = true;
            } else if !piece.item.holds_people() {
                return false;
            }
        }
        is_through_any
    }

    /// Has somebody be on another square. Says whether they could be put there.
    fn shift_somebody(&mut self, manner: &Manner, who: Who, shift: Shift) -> bool {
        if !self.may_be_put(manner, who, shift.to) {
            return false;
        }
        let left = self.ground.arrangement.top(shift.from, None);
        let arrival = Arrival {
            who,
            from: shift.from,
            to: shift.to,
            left: left.map(|item| item.item.id),
        };
        // Clients do not hear that they are awake again.
        if let Who::Visitor(visit) = who
            && let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit)
        {
            visitor.idleness.stir();
        }
        if manner.is_still {
            self.put_somebody(arrival, shift);
        } else {
            self.slide_somebody(manner, arrival, shift);
        }
        true
    }

    /// Has clients see somebody slide to another square.
    fn slide_somebody(&mut self, manner: &Manner, arrival: Arrival, shift: Shift) {
        let who = arrival.who;
        let pace = u32::from(manner.pace);
        let seen_for = pace.max(Extra::USUAL_PACE.into()) + GRACE;
        let until = self.wired.seen() + pulses(seen_for);
        let Some(unit) = self.unit_of_mut(who) else {
            return;
        };
        let (was_at, was_high) = (unit.position(), unit.height());
        unit.shift((shift.to, shift.z), shift.body, shift.head);
        unit.keep_still(until);
        let rests = unit.is_down();
        let (id, height) = (unit.id(), unit.height());
        self.ground.occupied.remove(was_at);
        self.ground.occupied.insert(shift.to);
        if let Who::Bot(bot) = who
            && let Some(resident) = self.residents.iter_mut().find(|r| r.bot.id == bot)
        {
            resident.home = shift.to;
        }

        let jump = manner.jump();
        if jump != 0 {
            let bend = Bend {
                shape: Shape::Jump,
                amount: jump,
                beyond: 0,
            };
            self.tell_of_bends(&[(Bent::Somebody(id), bend)]);
        }
        let ride = Ride {
            unit: id,
            from: (shift.from, was_high),
            to: (shift.to, height),
            body: shift.body,
            head: shift.head,
            walks: false,
            pace: manner.pace,
        };
        let horse = self.slide_horse(who, shift, until);
        let horse = horse.map(|(unit, from)| Ride {
            unit,
            from,
            to: (shift.to, shift.z),
            ..ride
        });
        let rides: Vec<Ride> = std::iter::once(ride).chain(horse).collect();
        if shift.is_joined {
            for ride in rides {
                self.wired.news.ride(ride);
            }
            self.tell_at_once(false);
        } else {
            self.tell(wired_packet::movements(&[], &rides, &[]));
        }

        let there = self.wired.clock.after(pulses(pace));
        self.wired.plan(there, Job::Arrive(arrival));
        self.wired.plan(there + 1, Job::ComeToRest(who, shift.to));
        if rests {
            let later = there + pulses(GRACE) + 1;
            self.wired.plan(later, Job::ShowResting(who, shift.to));
        }
    }

    /// Has the horse somebody is on go where they do. Says who it is in the room, and where it was.
    fn slide_horse(
        &mut self,
        who: Who,
        shift: Shift,
        until: u64,
    ) -> Option<(i32, (Position, f64))> {
        let Who::Visitor(visit) = who else {
            return None;
        };
        let mut horses = self.companions.iter_mut();
        let horse = &mut horses
            .find(|companion| companion.rider == Some(visit))?
            .unit;
        let was = (horse.position(), horse.height());
        horse.shift((shift.to, shift.z), shift.body, shift.head);
        horse.keep_still(until);
        self.ground.occupied.remove(was.0);
        self.ground.occupied.insert(shift.to);
        Some((horse.id(), was))
    }

    /// Has somebody be on another square at once.
    fn put_somebody(&mut self, arrival: Arrival, shift: Shift) {
        let who = arrival.who;
        let Some(unit) = self.unit_of_mut(who) else {
            return;
        };
        let was_at = unit.position();
        let seen_at = (shift.from, unit.height());
        unit.shift((shift.to, shift.z), shift.body, shift.head);
        unit.is_seen_at(seen_at.0, seen_at.1);
        self.ground.occupied.remove(was_at);
        self.ground.occupied.insert(shift.to);
        if let Who::Visitor(visit) = who {
            self.wired.deafen(visit);
        }
        self.settle_one(who);
        self.arrive(arrival);
        if let Some(unit) = self.unit_of_mut(who) {
            unit.stop_keeping_still();
        }
        self.tell_where(who);
        self.bring_horses_at_once();
    }

    /// Somebody has got where they slid to. If they may not be there clients see them where they were again.
    pub(super) fn get_there(&mut self, arrival: Arrival) {
        if !self.arrive(arrival) {
            self.tell_where(arrival.who);
            self.bring_horses_at_once();
        }
    }

    /// Somebody has come to where they were moved to: they have walked off what they were on, and onto what is
    /// there. A gate that does not let them pass has them be where they were. Says whether they stay.
    fn arrive(&mut self, arrival: Arrival) -> bool {
        let Arrival {
            who,
            from,
            to,
            left,
        } = arrival;
        if self.unit_of(who).map(Unit::position) != Some(to) {
            return true;
        }
        let entered = self.entered_at(to);
        let arrangement = &self.ground.arrangement;
        let is_on = |id: ItemId, square| {
            let piece = arrangement.floor_item(id);
            piece.is_some_and(|piece| covers(piece, square))
        };
        let first = left.filter(|&left| {
            arrangement.item(left).is_some() && !(entered == Some(left) && is_on(left, to))
        });
        let others = self.others_at(from, left).into_iter();
        let others = others.filter(|&id| !(entered == Some(id) && is_on(id, to)));
        let off: Vec<ItemId> = first.into_iter().chain(others).collect();
        let kind = |id| {
            arrangement
                .floor_item(id)
                .map(|piece| piece.item.definition.kind)
        };
        // Some have it noticed that somebody goes on walking on them.
        let is_noticed =
            |is_new: bool, id| is_new || kind(id).is_some_and(|kind| kind.noticed.begins_again);
        let next = entered.map(|id| (id, left != Some(id) || !is_on(id, from)));
        let gate = next.filter(|&(_, is_new)| is_new).map(|(id, _)| id);
        let next = next.filter(|&(id, is_new)| {
            kind(id).is_none_or(|kind| kind.helper.is_none()) && is_noticed(is_new, id)
        });
        let others = self.others_at(to, entered).into_iter();
        let others = others.map(|id| (id, !is_on(id, from)));
        let others = others.filter(|&(id, is_new)| is_noticed(is_new, id));
        let on: Vec<(ItemId, bool)> = next.into_iter().chain(others).collect();

        for item in off {
            self.notice_footing(who, Some(item), None);
            self.change_footing(who, from, Some(item), None);
        }
        if gate.is_some_and(|id| !self.lets_pass(id, who)) {
            self.send_back(who, (from, to));
            return false;
        }
        for (item, is_new) in on {
            self.come_onto(who, None, Some(item), |room| {
                if is_new {
                    room.change_footing(who, from, None, Some(item));
                }
            });
        }
        true
    }

    /// Whether something lets somebody be on it. What is no gate does.
    fn lets_pass(&self, id: ItemId, who: Who) -> bool {
        let piece = self.ground.arrangement.floor_item(id);
        piece.is_none_or(|piece| self.caller(who).passes(piece))
    }

    /// Has somebody be on the square again that they were moved from.
    fn send_back(&mut self, who: Who, (from, to): (Position, Position)) {
        let height = self.ground.layout.tile(from);
        let height = height.map_or(0.0, |tile| tile.stack_height());
        let Some(unit) = self.unit_of_mut(who).filter(|unit| unit.position() == to) else {
            return;
        };
        unit.place(from, height);
        unit.stop_keeping_still();
        self.ground.occupied.remove(to);
        self.ground.occupied.insert(from);
        if let Who::Bot(bot) = who
            && let Some(resident) = self.residents.iter_mut().find(|r| r.bot.id == bot)
        {
            resident.home = from;
        }
    }

    /// What somebody is on who has been moved to a square: the highest thing people can be on, or whatever
    /// is on top if there is none.
    fn entered_at(&self, at: Position) -> Option<ItemId> {
        let arrangement = &self.ground.arrangement;
        let on_top = arrangement.top(at, None).map(|piece| piece.item.id);
        if !self.is_anyone_at(at) && arrangement.seat_on_top(at).is_some() {
            return on_top;
        }
        let held = arrangement
            .at(at)
            .filter(|piece| covers(piece, at) && piece.item.holds_people());
        let highest = held.reduce(|best, piece| if piece.z >= best.z { piece } else { best });
        highest.map(|piece| piece.item.id).or(on_top)
    }

    /// Everything on a square but one piece, from the top down.
    fn others_at(&self, at: Position, but: Option<ItemId>) -> Vec<ItemId> {
        let there = self.ground.arrangement.at(at);
        let mut there: Vec<&FloorItem> = there
            .filter(|piece| Some(piece.item.id) != but && covers(piece, at))
            .collect();
        there.sort_by(|one, other| {
            let by_height = other.top().total_cmp(&one.top());
            by_height.then(other.item.id.cmp(&one.item.id))
        });
        there.into_iter().map(|piece| piece.item.id).collect()
    }

    /// Somebody has slid to a square, and clients hear that they are there.
    pub(super) fn arrive_by_wired(&mut self, who: Who, at: Position) {
        let is_there = |unit: &&mut Unit| unit.position() == at && !unit.is_walking();
        if let Some(unit) = self.unit_of_mut(who).filter(is_there) {
            unit.show_itself();
            self.tell_where(who);
        }
    }

    /// Clients hear once more how somebody sits or lies who has slid to a square.
    pub(super) fn show_resting(&mut self, who: Who, at: Position) {
        if self.unit_of(who).map(Unit::position) == Some(at) {
            self.tell_where(who);
        }
    }

    /// Tells everybody where somebody is, unless they are not to hear it yet.
    pub(super) fn tell_where(&mut self, who: Who) {
        let now = self.wired.seen();
        let record = self.unit_of_mut(who).and_then(|unit| unit.report(now));
        if let Some(record) = record {
            self.tell(packet::user_status(&[record]));
        }
    }

    /// Turns somebody where they are. If clients are told together with everything else, whoever lies or sits
    /// on something goes on facing the way it does, whatever clients see.
    fn turn_somebody(&mut self, who: Who, way: Direction, is_joined: bool) {
        let Some(unit) = self.unit_of_mut(who) else {
            return;
        };
        let id = unit.id();
        if !is_joined {
            unit.aim(way);
            self.tell(wired_packet::turned(id, way));
            return;
        }
        if !unit.is_held_by_its_seat() {
            unit.aim(way);
        }
        self.wired.news.turn(id, way);
        self.tell_at_once(false);
    }

    /// Has somebody walk on once they have got where they are being moved.
    fn have_walk_on(&mut self, manner: &Manner, departing: Departing) {
        if manner.is_still && !departing.insists {
            self.walk_on(departing);
            return;
        }
        let wait = if manner.is_still {
            0
        } else {
            pulses(manner.pace.into())
        };
        let due = self.wired.clock.after(wait);
        self.wired.plan(due, Job::WalkOn(departing));
    }

    /// Somebody walks on, if they still are where they were moved to.
    pub(super) fn walk_on(&mut self, departing: Departing) {
        let is_ready = self.unit_of(departing.who).is_some_and(|unit| {
            let is_free = departing.insists || !(unit.is_walking() || unit.is_down());
            unit.position() == departing.at && is_free
        });
        if is_ready {
            self.have_walk(departing.who, departing.to);
        }
    }

    /// Has somebody set off for a square, whether they like it or not.
    pub(super) fn have_walk(&mut self, who: Who, to: Position) {
        self.note_figures();
        let unit = match who {
            Who::Visitor(visit) => {
                let visitor = self.visitors.iter_mut().find(|v| v.visit == visit);
                visitor.map(|visitor| &mut visitor.unit)
            }
            Who::Bot(bot) => {
                let resident = self.residents.iter_mut().find(|r| r.bot.id == bot);
                resident.map(|resident| &mut resident.unit)
            }
            Who::Pet(pet) => {
                let companion = self.companions.iter_mut().find(|c| c.pet.id == pet);
                companion.map(|companion| &mut companion.unit)
            }
        };
        if let Some(unit) = unit {
            self.ground.drive(unit, to);
        }
    }
}

/// The way somebody's body and head face once they have been pushed.
fn facing_after(push: Push, unit: &Unit) -> (Direction, Direction) {
    push.spin.map_or((unit.body(), unit.head()), |spin| {
        let way = spin.from(unit.body());
        (way, way)
    })
}

impl Unit {
    /// Whether it sits or lies.
    fn is_down(&self) -> bool {
        self.status(Status::Sit).is_some() || self.status(Status::Lay).is_some()
    }
}
