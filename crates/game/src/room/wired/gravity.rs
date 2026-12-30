//! Furniture that falls.
//!
//! Wired says of a piece that it does. Then it goes down whenever nothing holds it up, to whatever is under it,
//! and whoever is on it goes down with it. It is looked at a moment after anything about the furniture of the
//! room has changed, and again when it has landed, for what lay on it may fall in its turn.

use std::collections::{BTreeMap, BTreeSet};

use super::Job;
use super::clock::pulse_at;
use super::moves::Slide;
use super::news::{Bent, Ride};
use super::packet::{self, Motion};
use super::riders::Rider;
use crate::floor::TileState;
use crate::furniture::wired::{Bend, Shape};
use crate::furniture::{FloorItem, ItemId};
use crate::room::Room;
use crate::room::visitor::Client;

/// How things fall in a hotel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GravityRules {
    /// How many pieces in a room can.
    pub most: usize,
    /// How many thousandths of a second go by until it is seen to what falls.
    pub settles_after: u64,
    /// How many go by at least until it is looked at again.
    pub looks_again_after: u64,
}

impl Default for GravityRules {
    fn default() -> Self {
        Self {
            most: 1_000,
            settles_after: 75,
            looks_again_after: 50,
        }
    }
}

/// How far down it has to be for a piece to fall.
const LEAST_FALL: f64 = 0.000_1;

/// How clients see something fall.
const FALL: Bend = Bend {
    shape: Shape::Drop,
    amount: 100,
    beyond: 0,
};

/// What falls in a room.
#[derive(Debug, Default)]
pub(super) struct Gravity {
    /// The furniture that does if nothing holds it up.
    on: BTreeSet<ItemId>,
    /// What is on its way somewhere, and when it gets there, in thousandths of a second.
    moving: BTreeMap<ItemId, u64>,
    /// When it is looked at again, if that is planned already. It is done in the pulse that falls in.
    planned: Option<u64>,
}

impl Gravity {
    /// Whether a piece falls.
    pub(super) fn holds(&self, id: ItemId) -> bool {
        self.on.contains(&id)
    }

    /// A piece is gone, or does not fall any more.
    pub(super) fn let_go(&mut self, id: ItemId) {
        self.on.remove(&id);
        self.moving.remove(&id);
    }
}

/// How many thousandths of a second it takes to fall so far.
fn time_to_fall(distance: f64) -> u16 {
    let time = (180.0 + (140.0 * distance.max(0.0).sqrt() + 0.5).floor()).clamp(220.0, 900.0);
    format!("{time:.0}").parse().unwrap_or(900)
}

impl<C: Client> Room<C> {
    /// Has a piece fall from now on, or not any more, and says whether it can.
    pub(super) fn set_gravity(&mut self, id: ItemId, falls: bool) -> bool {
        let rules = self.settings.wired.gravity;
        let gravity = &mut self.wired.gravity;
        if !falls {
            gravity.let_go(id);
            return true;
        }
        if !gravity.on.contains(&id) && gravity.on.len() >= rules.most {
            return false;
        }
        gravity.on.insert(id);
        self.plan_fall();
        true
    }

    /// Something about the furniture has changed.
    pub(in crate::room) fn unsettle(&mut self) {
        self.plan_fall();
    }

    /// A piece slides somewhere. It does not fall until it is there.
    pub(super) fn is_on_its_way(&mut self, id: ItemId, pace: u16) {
        if self.wired.gravity.holds(id) {
            let until = self.wired.clock.time() + u64::from(pace.max(1));
            let moving = self.wired.gravity.moving.entry(id).or_default();
            *moving = until.max(*moving);
            self.unsettle();
        }
    }

    fn plan_fall(&mut self) {
        let wait = self.settings.wired.gravity.settles_after;
        let gravity = &self.wired.gravity;
        if !gravity.on.is_empty() && gravity.planned.is_none() {
            self.look_again_at(self.wired.clock.time() + wait);
        }
    }

    fn look_again_at(&mut self, time: u64) {
        self.wired.gravity.planned = Some(time);
        self.wired.plan(pulse_at(time), Job::Fall);
    }

    /// Has everything go down that nothing holds up. How far each goes is as it was before any did.
    pub(super) fn have_fall(&mut self) {
        // It stays planned until the end, for what falls changes the room as well.
        let planned = self.wired.gravity.planned;
        let now = planned.unwrap_or_else(|| self.wired.clock.time());
        let mut falls: Vec<(FloorItem, f64)> = Vec::new();
        let falling = self.wired.gravity.on.iter();
        let falling = falling.filter_map(|&id| self.ground.arrangement.floor_item(id));
        for piece in falling {
            if let Some(z) = self.lands_at(piece) {
                falls.push((piece.clone(), z));
            }
        }
        falls.sort_by(|(one, _), (other, _)| {
            one.z
                .total_cmp(&other.z)
                .then(one.item.id.cmp(&other.item.id))
        });

        let (mut motions, mut bends) = (Vec::new(), Vec::new());
        let mut wait = 0;
        for (piece, z) in falls {
            let id = piece.item.id;
            let until = self.wired.gravity.moving.remove(&id);
            if let Some(until) = until.filter(|&until| until > now) {
                self.wired.gravity.moving.insert(id, until);
                wait = wait.max(until - now);
                continue;
            }
            let pace = time_to_fall(piece.z - z);
            let riders = self.right_above(&piece);
            let Some(moved) = self.lower(&piece, z) else {
                wait = wait.max(1);
                continue;
            };
            let takes = u64::from(pace);
            self.wired.gravity.moving.insert(id, now + takes);
            wait = wait.max(takes);
            motions.push(Motion::Slides(Slide::of(&piece, &moved, pace)));
            bends.push((Bent::Piece(id), FALL));
            for rider in &riders {
                let ride = self.drop_along(rider, piece.z - moved.z, pace);
                motions.extend(ride.map(Motion::Goes));
            }
        }
        if !motions.is_empty() {
            self.tell_of_bends(&bends);
            self.tell(packet::motions(&motions));
        }
        self.wired.gravity.planned = None;
        if wait > 0 {
            self.look_again_at(now + wait.max(self.settings.wired.gravity.looks_again_after));
        }
    }

    /// How high a piece comes to lie that nothing holds up, if it goes down at all.
    fn lands_at(&self, piece: &FloorItem) -> Option<f64> {
        let mut lands: Option<f64> = None;
        for square in piece.footprint() {
            let tile = self.ground.layout.tile(square)?;
            if tile.state() == TileState::Invalid {
                return None;
            }
            let others = self.ground.arrangement.at(square);
            let under = others.filter(|other| {
                other.item.id != piece.item.id && other.top() <= piece.z + LEAST_FALL
            });
            let floor = f64::from(tile.model_height());
            let held = under.map(FloorItem::top).fold(floor, f64::max);
            lands = Some(lands.map_or(held, |lands| lands.max(held)));
        }
        lands.filter(|lands| piece.z - lands > LEAST_FALL)
    }

    /// Takes somebody down with what they are on, and gives back how clients see that. They already sit or lie
    /// in it where it is now.
    fn drop_along(&mut self, rider: &Rider, by: f64, pace: u16) -> Option<Ride> {
        self.rollers.carry(rider.who);
        let unit = self.unit_of_mut(rider.who)?;
        let (at, from) = rider.from;
        let z = from - by;
        unit.fall(z);
        Some(Ride {
            unit: unit.id(),
            from: (at, from),
            to: (at, z),
            body: unit.body(),
            head: unit.head(),
            walks: false,
            pace,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::time_to_fall;

    #[test]
    fn falling_further_takes_longer_but_not_for_ever() {
        assert_eq!(time_to_fall(0.01), 220);
        assert_eq!(time_to_fall(1.0), 320);
        assert_eq!(time_to_fall(40.0), 900);
    }
}
