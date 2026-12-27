//! Furniture that comes to people.
//!
//! Each piece comes to where somebody is, on top of what is there. If they are walking it goes along with
//! them, step by step, until they stop. If an extra says how it moves, clients are told whom it keeps up with.

use polaris_protocol::{Packet, WriteError};

use super::event::Who;
use super::moves::{Escort, Manner, Move};
use super::stack::Scene;
use crate::floor::{Position, TileState};
use crate::furniture::wired::Extra;
use crate::furniture::{FloorItem, ItemId};
use crate::room::Room;
use crate::room::visitor::Client;
use crate::walking::{Status, Unit};

/// For how many pulses a piece follows somebody without having gone along with a step of theirs.
const FOLLOWS_FOR: u64 = 200;

/// A piece of furniture that goes along with somebody who walks.
#[derive(Debug)]
pub(super) struct Follower {
    pub(super) who: Who,
    pub(super) item: ItemId,
    /// The effect that has it do so.
    pub(super) effect: ItemId,
    /// What had that effect go off.
    scene: Scene,
    /// How high it was, which it goes back to where it cannot be on top of what is there.
    z: f64,
    /// The last pulse it follows them in, if they do not take another step.
    until: u64,
    /// The last step it went along with.
    step: Option<u32>,
}

impl<C: Client> Room<C> {
    /// Moves furniture to people, dealt out among them. No piece knows beforehand whose it is.
    pub(super) fn bring(
        &mut self,
        effect: ItemId,
        scene: &Scene,
        mut items: Vec<ItemId>,
        people: &[Who],
    ) {
        if people.is_empty() {
            return;
        }
        let manner = self.manner_of(effect, scene);
        self.chance.shuffle(&mut items);
        let mut round = Vec::new();
        let mut dealt: Vec<(Who, Vec<ItemId>)> = Vec::new();
        for item in items {
            if round.is_empty() {
                round = people.to_vec();
                self.chance.shuffle(&mut round);
            }
            let Some(who) = round.pop() else {
                return;
            };
            match dealt.iter_mut().find(|(other, _)| *other == who) {
                Some((_, theirs)) => theirs.push(item),
                None => dealt.push((who, vec![item])),
            }
        }
        for (who, items) in dealt {
            self.bring_to(effect, scene, &manner, who, &items);
        }
    }

    fn bring_to(
        &mut self,
        effect: ItemId,
        scene: &Scene,
        manner: &Manner,
        who: Who,
        items: &[ItemId],
    ) {
        let Some(unit) = self.unit_of(who) else {
            return;
        };
        let (at, step, id) = (unit.position(), unit.strides(), unit.id());
        let (is_walking, is_stepping) = (unit.is_walking(), unit.status(Status::Move).is_some());
        let mut pieces: Vec<FloorItem> =
            items.iter().filter_map(|&item| self.piece(item)).collect();
        pieces.sort_by(|one, other| {
            let by_height = one.z.total_cmp(&other.z);
            by_height.then(one.item.id.cmp(&other.item.id))
        });
        if is_walking {
            for piece in &pieces {
                self.have_follow(effect, scene, who, piece);
            }
        }
        if !is_stepping {
            if !is_walking {
                for piece in &pieces {
                    self.bring_one(manner, piece.item.id, (at, piece.z), None);
                }
            }
            return;
        }

        let elapsed = self.wired.since_the_step();
        let keeps_up = Escort {
            pace: Some(Extra::USUAL_PACE),
            elapsed,
            with: Some(id),
        };
        for piece in &pieces {
            let item = piece.item.id;
            if self.wired.has_followed(who, item, step) {
                continue;
            }
            if self.bring_one(manner, item, (at, piece.z), Some(keeps_up)) {
                self.wired.follow_step(who, item, step);
            }
        }
        // What has not gone along with the step catches up with it.
        let left = Extra::USUAL_PACE
            .saturating_sub(elapsed)
            .max(Escort::LEAST_PACE);
        let catches_up = Escort {
            pace: (!manner.is_still).then(|| manner.pace.min(left)),
            elapsed: 0,
            with: Some(id),
        };
        for piece in &pieces {
            if !self.wired.has_followed(who, piece.item.id, step) {
                self.bring_one(manner, piece.item.id, (at, piece.z), Some(catches_up));
            }
        }
    }

    /// Moves a piece to a square, on top of whatever else is there, or as high as it was if it cannot be
    /// there. Says whether it went.
    fn bring_one(
        &mut self,
        manner: &Manner,
        item: ItemId,
        (to, was): (Position, f64),
        escort: Option<Escort>,
    ) -> bool {
        let Some(piece) = self.piece(item) else {
            return false;
        };
        let there = |z| Move {
            z: Some(z),
            escort,
            ..Move::slide(&piece, to)
        };
        let on_top = self.height_over(&piece, to);
        self.go(manner, item, there(on_top)) || self.go(manner, item, there(was))
    }

    /// How high a piece would be on top of everything else on the squares it would cover. If all of them
    /// have something on them that takes nothing, that is below any floor.
    fn height_over(&self, piece: &FloorItem, to: Position) -> f64 {
        let arrangement = &self.ground.arrangement;
        let there = FloorItem {
            position: to,
            ..piece.clone()
        };
        there
            .footprint()
            .filter_map(|square| self.ground.layout.tile(square))
            .map(|tile| {
                let height = arrangement.stack_height(tile, Some(piece.item.id));
                height.unwrap_or(-1.0)
            })
            .fold(-1.0, f64::max)
    }

    /// Has a piece go along with somebody from now on. If the same effect has had it do so already it goes on
    /// from where it began.
    fn have_follow(&mut self, effect: ItemId, scene: &Scene, who: Who, piece: &FloorItem) {
        let until = self.wired.now() + FOLLOWS_FOR;
        let item = piece.item.id;
        let followers = &mut self.wired.followers;
        let known = followers
            .iter_mut()
            .find(|f| (f.who, f.item) == (who, item));
        if let Some(known) = known {
            if known.effect == effect {
                known.scene = scene.clone();
                known.until = until;
                return;
            }
            followers.retain(|f| (f.who, f.item) != (who, item));
        }
        followers.push(Follower {
            who,
            item,
            effect,
            scene: scene.clone(),
            z: piece.z,
            until,
            step: None,
        });
    }

    /// Some people have taken a step, or have stopped. What follows them goes along, and clients are told of
    /// the steps between what comes of that on its way and the furniture itself.
    pub(in crate::room) fn have_all_follow(
        &mut self,
        people: &[Who],
        steps: Option<Result<Packet, WriteError>>,
    ) {
        if self.wired.followers.is_empty() {
            if let Some(packet) = steps {
                self.tell(packet);
            }
            return;
        }
        self.see_to(|room| {
            for &who in people {
                room.follow(who);
            }
            if let Some(packet) = steps {
                room.tell(packet);
            }
        });
    }

    fn follow(&mut self, who: Who) {
        let mut followers: Vec<Follower> = self
            .wired
            .followers
            .extract_if(.., |follower| follower.who == who)
            .collect();
        let step = self
            .unit_of(who)
            .filter(|unit| unit.status(Status::Move).is_some())
            .map(|unit| (unit.strides(), unit.position(), unit.id()));
        let Some((step, stands_at, id)) = step.filter(|_| !followers.is_empty()) else {
            return;
        };
        let is_next = |follower: &Follower| follower.step.is_some_and(|last| last != step);
        if followers.iter().any(is_next) {
            self.put_followers_down(&mut followers);
        }
        followers.sort_by(|one, other| one.z.total_cmp(&other.z).then(one.item.cmp(&other.item)));

        let now = self.wired.now();
        let escort = Escort {
            pace: Some(Extra::USUAL_PACE),
            elapsed: self.wired.since_the_step(),
            with: Some(id),
        };
        for mut follower in followers {
            // One piece may have carried them off by the time the next one comes to them.
            let to = self.unit_of(who).map_or(stands_at, Unit::position);
            let is_there = self.wired.setup(follower.effect).is_some();
            let piece = self.piece(follower.item).filter(|_| is_there);
            let Some(piece) = piece.filter(|_| now <= follower.until) else {
                continue;
            };
            if follower.step != Some(step) {
                let manner = self.manner_of(follower.effect, &follower.scene);
                let item = follower.item;
                let comes = self.bring_one(&manner, item, (to, follower.z), Some(escort));
                if !comes && self.is_off_the_floor(&piece, to) {
                    continue;
                }
                follower.step = Some(step);
                follower.until = now + FOLLOWS_FOR;
            }
            self.wired.followers.push(follower);
        }
    }

    /// Puts everything that follows somebody down on the floor where it is, the highest first, so that none
    /// of it is in the way of the rest at the next step.
    fn put_followers_down(&mut self, followers: &mut [Follower]) {
        followers.sort_by(|one, other| other.z.total_cmp(&one.z).then(one.item.cmp(&other.item)));
        for follower in followers {
            let Some(piece) = self.piece(follower.item) else {
                continue;
            };
            let Some(tile) = self.ground.layout.tile(piece.position) else {
                continue;
            };
            let down = Move {
                z: Some(tile.model_height().into()),
                escort: Some(Escort {
                    pace: Some(Extra::USUAL_PACE),
                    elapsed: 0,
                    with: None,
                }),
                ..Move::slide(&piece, piece.position)
            };
            let is_there = self.wired.setup(follower.effect).is_some();
            let manner = self.manner_of(follower.effect, &follower.scene);
            if is_there && self.go(&manner, follower.item, down) {
                continue;
            }
            let usual = Manner::usual();
            let down = Move {
                slides: false,
                escort: None,
                ..down
            };
            if !self.go(&usual, follower.item, down) {
                self.go(&usual, follower.item, Move { z: None, ..down });
            }
        }
    }

    /// Whether a piece would be partly where there is no floor.
    fn is_off_the_floor(&self, piece: &FloorItem, to: Position) -> bool {
        let there = FloorItem {
            position: to,
            ..piece.clone()
        };
        there.footprint().any(|square| {
            let tile = self.ground.layout.tile(square);
            tile.is_none_or(|tile| tile.state() == TileState::Invalid)
        })
    }
}

impl super::Wired {
    /// How many thousandths of a second people who walk have been on their way for since their last step.
    /// That is counted in cycles: none in the one they took it in, and all of them after that.
    fn since_the_step(&self) -> u16 {
        if self.stepped_in == self.clock.cycle() {
            0
        } else {
            Extra::USUAL_PACE
        }
    }

    /// Whether a piece has gone along with some step of somebody.
    fn has_followed(&self, who: Who, item: ItemId, step: u32) -> bool {
        let mut followers = self.followers.iter();
        followers.any(|f| (f.who, f.item, f.step) == (who, item, Some(step)))
    }

    /// A piece has gone along with a step of somebody, if it follows them.
    fn follow_step(&mut self, who: Who, item: ItemId, step: u32) {
        let until = self.now() + FOLLOWS_FOR;
        let mut followers = self.followers.iter_mut();
        if let Some(follower) = followers.find(|f| (f.who, f.item) == (who, item)) {
            follower.step = Some(step);
            follower.until = until;
        }
    }
}
