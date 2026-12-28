//! Fences, which only horses go over: with somebody on it a horse jumps.
//!
//! Whoever comes up to one straight has it jump cleanly, from before the bar to behind it. Whoever gets onto the bar in
//! another way knocks it, which the fence shows.

use super::Room;
use super::clock::Countdown;
use super::pet::{Companion, PetId};
use super::visitor::{Client, VisitId};
use crate::floor::Position;
use crate::furniture::{ItemId, packet};
use crate::walking::Status;

/// How long a horse jumps, unless it is over the fence before that, and how long the fence shows it.
const JUMPS_FOR: u32 = 4;
/// What a fence shows of a clean jump, and in how many ways it can be knocked.
const CLEAN: usize = 4;
const KNOCKS: usize = 3;
/// What it shows otherwise.
const UNTOUCHED: &str = "0";

/// What fences and the horses at them are busy with.
#[derive(Debug, Default)]
pub(super) struct Fences {
    /// The horses that are about to jump, and over what.
    ready: Vec<(PetId, ItemId)>,
    /// Those that are jumping, and for how long yet.
    jumping: Vec<(PetId, Countdown)>,
    /// The fences that show it.
    shown: Vec<(ItemId, Countdown)>,
}

/// Whether one of these is a horse that is jumping with somebody. They cannot walk anywhere then.
pub(super) fn is_jumping(horses: &[Companion], visit: VisitId) -> bool {
    let mut horses = horses.iter();
    horses.any(|horse| horse.rider == Some(visit) && horse.unit.status(Status::Jump).is_some())
}

impl<C: Client> Room<C> {
    /// Somebody has got from one square to another on their horse, which may have been onto a fence, over it or off it.
    pub(super) fn ride_over(&mut self, visit: VisitId, from: Position, to: Position) {
        let horse = self.companions.iter().find(|c| c.rider == Some(visit));
        let Some(horse) = horse.map(|horse| horse.pet.id) else {
            return;
        };
        let arrangement = &self.ground.arrangement;
        let (was, is) = (arrangement.fence(from), arrangement.fence(to));
        let left = was.filter(|was| is.is_none_or(|is| is.item != was.item));
        if left.is_some() {
            self.end_jump(horse);
        }
        let Some(fence) = is else {
            return;
        };
        if was.is_none_or(|was| was.item != fence.item) {
            let rider = self.visitors.iter_mut().find(|v| v.visit == visit);
            let is_over = |at| {
                let on_it = self.ground.arrangement.fence(at);
                on_it.is_some_and(|other| other.item == fence.item && other.is_bar)
            };
            if rider.is_some_and(|rider| rider.unit.jump_over(is_over)) {
                self.fences.ready.push((horse, fence.item));
            }
        } else if let Some((_, left)) = self.fences.jumping.iter_mut().find(|j| j.0 == horse) {
            if !fence.is_bar {
                *left = Countdown::of(1);
            }
        } else if fence.is_bar {
            let knock = self.chance.below(KNOCKS) + 1;
            self.jump(horse, fence.item, knock);
        }
    }

    fn jump(&mut self, horse: PetId, fence: ItemId, shown: usize) {
        if let Some(horse) = self.companions.iter_mut().find(|c| c.pet.id == horse) {
            horse.unit.set_status(Status::Jump, "0");
        }
        self.fences.jumping.retain(|&(other, _)| other != horse);
        self.fences.jumping.push((horse, Countdown::of(JUMPS_FOR)));
        self.show_fence(fence, shown);
    }

    fn show_fence(&mut self, fence: ItemId, shown: usize) {
        if self.fences.shown.iter().any(|&(other, _)| other == fence) {
            self.fences.shown.retain(|&(other, _)| other != fence);
            self.tell(packet::item_state(fence, UNTOUCHED));
        }
        self.fences.shown.push((fence, Countdown::of(JUMPS_FOR)));
        self.tell(packet::item_state(fence, &shown.to_string()));
    }

    /// A horse has its feet on the ground again.
    pub(super) fn end_jump(&mut self, horse: PetId) {
        self.fences.ready.retain(|&(other, _)| other != horse);
        let before = self.fences.jumping.len();
        self.fences.jumping.retain(|&(other, _)| other != horse);
        if self.fences.jumping.len() < before
            && let Some(horse) = self.companions.iter_mut().find(|c| c.pet.id == horse)
        {
            horse.unit.clear_status(Status::Jump);
        }
    }

    /// A fence is gone, and shows nothing any more.
    pub(super) fn take_fence_down(&mut self, fence: ItemId) {
        self.fences.ready.retain(|&(_, other)| other != fence);
        self.fences.shown.retain(|&(other, _)| other != fence);
    }

    /// Lets some cycles go by for fences.
    pub(super) fn run_fences(&mut self, cycles: u32) {
        let mut landed = Vec::new();
        self.fences.jumping.retain_mut(|(horse, left)| {
            let is_over = left.pass(cycles);
            landed.extend(is_over.then_some(*horse));
            true
        });
        for horse in landed {
            self.end_jump(horse);
        }
        let mut quiet = Vec::new();
        self.fences.shown.retain_mut(|(fence, left)| {
            let is_over = left.pass(cycles);
            quiet.extend(is_over.then_some(*fence));
            !is_over
        });
        for fence in quiet {
            self.tell(packet::item_state(fence, UNTOUCHED));
        }
        for (horse, fence) in std::mem::take(&mut self.fences.ready) {
            self.jump(horse, fence, CLEAN);
            let horse = self.companions.iter().find(|c| c.pet.id == horse);
            if let Some(rider) = horse.and_then(|horse| horse.rider) {
                self.feat_of(rider, "HorseConsecutiveJumpsCount", 1);
                self.feat_of(rider, "HorseJumping", 1);
            }
        }
        self.clear_bars();
    }

    /// Has whoever has come to a stop on the bar of a fence get off it, on or back again.
    fn clear_bars(&mut self) {
        let mut knocked = Vec::new();
        for visitor in &mut self.visitors {
            let unit = &mut visitor.unit;
            let (at, facing) = (unit.position(), unit.body());
            let is_still = unit.path().next().is_none() && unit.status(Status::Move).is_none();
            let Some(fence) = self.ground.arrangement.fence(at) else {
                continue;
            };
            let item = self.ground.arrangement.floor_item(fence.item);
            let is_straight =
                item.is_some_and(|i| [i.rotation, i.rotation.opposite()].contains(&facing));
            if !is_still || !fence.is_bar || !is_straight {
                continue;
            }
            let mut sides = [facing, facing.opposite()].into_iter();
            let to = sides.find_map(|side| {
                let to = self.ground.layout.step(at, side, 0)?;
                let is_open = self.ground.may_stand_or_lie(to);
                (is_open && !self.ground.occupied.contains(to)).then_some(to)
            });
            if let Some(to) = to {
                self.ground.drive(unit, to);
                knocked.push(fence.item);
            }
        }
        for fence in knocked {
            if self.fences.shown.iter().all(|&(other, _)| other != fence) {
                let knock = self.chance.below(KNOCKS) + 1;
                self.show_fence(fence, knock);
            }
        }
    }
}
