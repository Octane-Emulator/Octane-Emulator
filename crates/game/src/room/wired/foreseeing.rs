//! Looking whether everything a stack is about to move can go where it is to, before any of it goes.
//!
//! Each effect says where its furniture would go, one after the other, and each piece has to fit there as the room is now. A
//! piece that several of them move goes on from where the one before would have left it, but it is not seen that others would
//! have made room for it. Which way chance takes something is settled then, so that it does go where it fits, unless the
//! effect waits: chance decides anew by then.

use std::collections::BTreeMap;

use super::event::Who;
use super::movers::{SIGHT, STRAIGHT, distance};
use super::moves::Manner;
use super::stack::{self, Laid, Scene, Stack};
use crate::floor::{Direction, Position};
use crate::furniture::wired::{Deed, Heading, Picks};
use crate::furniture::{FloorItem, ItemId};
use crate::room::Room;
use crate::room::visitor::Client;

/// Where furniture would be by now that some effects have moved.
type Whereabouts = BTreeMap<ItemId, Position>;

impl<C: Client> Room<C> {
    /// Whether all that the effects of a stack are to move can go where it is to. Those that move nothing by themselves have
    /// nothing to do with it.
    pub(super) fn is_all_movable(&mut self, stack: &Stack, scene: &Scene) -> bool {
        let is_somebody_there = self.is_somebody_there(&scene.event);
        let mut there = Whereabouts::new();
        stack.effects.iter().all(|(id, setup): &Laid| {
            if !is_somebody_there && self.needs_somebody(*id) {
                return true;
            }
            match stack::effect(setup).map(|effect| &effect.deed) {
                Some(Deed::Move { picks, heading, .. }) => {
                    self.can_nudge(*id, picks, *heading, scene, &mut there)
                }
                Some(Deed::Chase(picks)) => self.can_chase(picks, scene, &mut there),
                Some(Deed::Flee(picks)) => self.can_flee(picks, scene, &mut there),
                Some(Deed::Join { picks, side, .. }) => {
                    self.can_join(picks, *side, scene, &mut there)
                }
                _ => true,
            }
        })
    }

    /// The pieces an effect is about, each where it would be by now.
    fn pieces_there(&self, picks: &Picks, scene: &Scene, there: &Whereabouts) -> Vec<FloorItem> {
        let furniture = self.furniture_for(picks, scene).into_iter();
        let pieces = furniture.filter_map(|id| self.piece(id));
        let moved = pieces.map(|piece| FloorItem {
            position: there.get(&piece.item.id).copied().unwrap_or(piece.position),
            ..piece
        });
        moved.collect()
    }

    /// Whether a piece fits on a square, if that is any floor. People may not be there.
    fn could_go(&self, piece: &FloorItem, way: Direction) -> Option<Position> {
        let to = self.floor_ahead(piece.position, way, 0)?;
        self.could_be(piece, to).then_some(to)
    }

    fn could_be(&self, piece: &FloorItem, to: Position) -> bool {
        let real = self.piece(piece.item.id);
        real.is_some_and(|real| {
            let obstacle = self.obstacle(&Manner::usual(), &real, to, real.rotation);
            obstacle.is_none()
        })
    }

    fn can_nudge(
        &mut self,
        effect: ItemId,
        picks: &Picks,
        heading: Heading,
        scene: &Scene,
        there: &mut Whereabouts,
    ) -> bool {
        let mut settled = BTreeMap::new();
        let mut can = true;
        for piece in self.pieces_there(picks, scene, there) {
            let Some(&way) = self.chance.pick(heading.ways()) else {
                continue;
            };
            let Some(to) = self.could_go(&piece, way) else {
                can = false;
                break;
            };
            settled.insert(piece.item.id, way);
            there.insert(piece.item.id, to);
        }
        let cycle = self.wired.clock.cycle();
        if let Some(memory) = self.wired.memory(effect) {
            memory.foresee(settled, cycle);
        }
        can
    }

    /// Whoever a piece goes after has to leave it a square to go to. One that sees nobody may go anywhere.
    fn can_chase(&self, picks: &Picks, scene: &Scene, there: &mut Whereabouts) -> bool {
        self.pieces_there(picks, scene, there).iter().all(|piece| {
            let is_person_at = |square| {
                let mut people = self.everybody_at(square).into_iter();
                people.any(|who| matches!(who, Who::Visitor(_)))
            };
            let sees = |way: Direction, between: u32| {
                let square = self.ground.layout.step(piece.position, way, between);
                square.is_some_and(|square| {
                    self.is_in_sight(piece, way, between) && is_person_at(square)
                })
            };
            let ways = (0..SIGHT).flat_map(|between| STRAIGHT.map(|way| (way, between)));
            let mut ways = ways.filter(|&(way, between)| sees(way, between));
            let ahead = ways.next();
            let ahead = ahead.and_then(|(way, _)| self.floor_ahead(piece.position, way, 0));
            let Some(to) = ahead else {
                return true;
            };
            let can = self.could_be(piece, to);
            there.insert(piece.item.id, to);
            can
        })
    }

    fn can_flee(&mut self, picks: &Picks, scene: &Scene, there: &mut Whereabouts) -> bool {
        for piece in self.pieces_there(picks, scene, there) {
            let from = piece.position;
            let nearest = self.nearest_to(from, |_| true).map(|(_, at)| at);
            let Some(nearest) = nearest.filter(|&at| distance(at, from) > 1) else {
                continue;
            };
            let mut ways = self.ways_away(from, nearest);
            let Some(to) = ways.find_map(|way| self.could_go(&piece, way)) else {
                return false;
            };
            there.insert(piece.item.id, to);
        }
        true
    }

    /// The first piece that something could be put beside counts, though it is up to chance which it is then.
    fn can_join(&self, picks: &Picks, side: i32, scene: &Scene, there: &mut Whereabouts) -> bool {
        let Some(joining) = scene.event.item.and_then(|id| self.piece(id)) else {
            return true;
        };
        let beside = self.pieces_there(picks, scene, there);
        let square = beside.first();
        let square = square.and_then(|piece| self.square_beside(piece.position, side, 0));
        let Some(to) = square else {
            return true;
        };
        there.insert(joining.item.id, to);
        self.could_be(&joining, to)
    }
}
