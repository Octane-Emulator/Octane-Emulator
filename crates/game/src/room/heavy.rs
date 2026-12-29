//! Heavy furniture: boxes that people push about, and cannons that blow people out of the room.

use super::Room;
use super::clock::Countdown;
use super::ledger::Entry;
use super::packet as room_packet;
use super::visitor::{Client, Departure, VisitId};
use crate::Rights;
use crate::floor::{Direction, Position, TileState};
use crate::furniture::{ItemId, packet};

/// How long a fuse burns, how long until a cannon can be lit again, and how far it shoots.
const FUSE_BURNS: u32 = 750;
const COOLS_FOR: u32 = 2000;
const REACH: u32 = 3;

/// A cannon that has been lit.
#[derive(Debug)]
pub(super) struct Shot {
    cannon: ItemId,
    /// Who has lit it. They stay where they are until it goes off.
    by: VisitId,
    /// How long until it does, unless it has.
    goes_off: Option<Countdown>,
    /// How long until it can be lit again.
    cools: Countdown,
}

impl<C: Client> Room<C> {
    /// Somebody pushes a box away from them, and walks after it. If they are not right beside it, they walk there.
    pub(super) fn push(&mut self, visit: VisitId, id: ItemId) {
        let Some(was) = self.ground.arrangement.floor_item(id).cloned() else {
            return;
        };
        let Some(from) = self.visitor(visit).map(|v| v.unit.position()) else {
            return;
        };
        let sides = [
            Direction::South,
            Direction::North,
            Direction::East,
            Direction::West,
        ];
        let away = |&side: &Direction| self.ground.layout.step(from, side, 0) == Some(was.position);
        let Some(away) = sides.into_iter().find(away) else {
            if let Some(goal) = self.ground.square_straight_beside(was.position, from) {
                self.send(visit, goal);
            }
            return;
        };
        self.notice_change(visit, id);
        let Some(to) = self.ground.layout.step(was.position, away, 0) else {
            return;
        };
        let Some(tile) = self.ground.layout.tile(to) else {
            return;
        };
        let is_taken = self.visitors.iter().any(|v| v.unit.position() == to);
        let top = self.ground.arrangement.top(to, None);
        let bears = top.is_none_or(|top| top.item.definition.allows_stacking);
        if tile.state() == TileState::Invalid || is_taken || !bears {
            return;
        }

        // Clients are told that it is as high already as it will be.
        let mut moved = was.clone();
        moved.z = tile.stack_height();
        self.tell(packet::floor_item_changed(&moved));
        moved.position = to;
        let mut squares: Vec<Position> = was.footprint().chain(moved.footprint()).collect();
        squares.sort_unstable();
        squares.dedup();
        self.ground.arrangement.put(moved.clone());
        self.tell(room_packet::rolled(
            id,
            (was.position, moved.z),
            (to, moved.z),
            None,
        ));
        self.tell_heights(&squares);
        self.ledger.enter(Entry::Changed((&moved).into()));
        self.rollers.rest(id);
        self.send(visit, was.position);
    }

    /// Somebody lights a cannon, if they are at its fuse and it has cooled down.
    pub(super) fn light_cannon(&mut self, visit: VisitId, id: ItemId) {
        // Boxes hear of whoever tries to, wherever they are.
        self.notice_use(visit, id);
        let Some(cannon) = self.ground.arrangement.floor_item(id) else {
            return;
        };
        let layout = &self.ground.layout;
        let (at, facing) = (cannon.position, cannon.rotation.rotation());
        let beside = |side: u8| layout.step(at, Direction::from_rotation(side.into()), 0);
        let is_lengthwise = facing >= 4;
        let fuse = if is_lengthwise {
            Some(at)
        } else {
            beside(facing % 2 + 2)
        };
        let barrels = if is_lengthwise {
            [facing - 1, facing + 5]
        } else {
            [facing, facing + 4]
        };
        let from = self.visitor(visit).filter(|v| v.unit.may_walk());
        let from = from.map(|v| v.unit.position());
        let (Some(fuse), Some(from)) = (fuse, from) else {
            return;
        };
        let is_beside = fuse != from
            && fuse.x.abs_diff(from.x) <= 1
            && fuse.y.abs_diff(from.y) <= 1
            && !barrels.into_iter().any(|side| beside(side) == Some(from));
        if !is_beside || self.shots.iter().any(|shot| shot.cannon == id) {
            return;
        }
        let state = if cannon.item.state == "1" { "0" } else { "1" };

        if let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) {
            visitor.unit.allow_walking(false);
            visitor.unit.halt();
            visitor.look(fuse);
        }
        self.ground.arrangement.set_state(id, state.to_owned());
        self.show_state(id);
        self.shots.push(Shot {
            cannon: id,
            by: visit,
            goes_off: Some(Countdown::of(super::chore::cycles(FUSE_BURNS))),
            cools: Countdown::of(super::chore::cycles(COOLS_FOR)),
        });
    }

    /// Lets time go by for cannons that have been lit.
    pub(super) fn run_shots(&mut self, cycles: u32) {
        let mut fired = Vec::new();
        self.shots.retain_mut(|shot| {
            if shot.goes_off.as_mut().is_some_and(|left| left.pass(cycles)) {
                shot.goes_off = None;
                fired.push((shot.by, shot.cannon));
            }
            !shot.cools.pass(cycles)
        });
        for (by, cannon) in fired {
            if let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == by) {
                visitor.unit.allow_walking(true);
            }
            self.fire(cannon);
        }
    }

    /// A cannon goes off. Whoever is in front of it is blown away, unless nobody may make them leave.
    fn fire(&mut self, id: ItemId) {
        let Some(cannon) = self.ground.arrangement.floor_item(id) else {
            return;
        };
        let (at, facing) = (cannon.position, cannon.rotation.rotation());
        let ahead = Direction::from_rotation(i32::from(facing) + 6);
        let squares = (0..REACH).filter_map(|far| self.ground.layout.step(at, ahead, far));
        let squares: Vec<Position> = squares.collect();
        self.show_out(Departure::Blown, |visitor| {
            squares.contains(&visitor.unit.position())
                && visitor.rights != Rights::Owner
                && !visitor.wired.is_unkickable
        });
    }
}
