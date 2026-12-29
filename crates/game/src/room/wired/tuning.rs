//! What boxes adjust about the room: the height of furniture, its rollers, dice and the jukebox.

use std::collections::BTreeSet;

use super::moves::{Manner, Move, is_as_high};
use super::stack::Scene;
use crate::furniture::wired::Tuning;
use crate::furniture::{FloorItem, ItemId};
use crate::room::Room;
use crate::room::ledger::Entry;
use crate::room::visitor::Client;

impl<C: Client> Room<C> {
    /// Does what an effect does with the height of furniture, rollers, dice and music.
    pub(super) fn tune(&mut self, scene: &Scene, id: ItemId, tuning: &Tuning) {
        match tuning {
            Tuning::Height {
                picks,
                thousandths,
                is_back,
            } => {
                let manner = self.manner_of(id, scene);
                let furniture = self.furniture_for(picks, scene);
                if *is_back {
                    self.bring_down(&manner, &furniture);
                } else {
                    self.put_at_height(&manner, &furniture, f64::from(*thousandths) / 1_000.0);
                }
            }
            Tuning::Rollers(pace) => self.set_roller_pace((*pace).into()),
            Tuning::Dice(picks) => {
                for dice in self.furniture_for(picks, scene) {
                    self.roll_by_wired(dice);
                }
            }
            Tuning::Music { plays: false, .. } => self.stop_music_by_wired(),
            Tuning::Music { place, .. } => self.play_by_wired(*place),
        }
    }

    /// Puts furniture at a height.
    fn put_at_height(&mut self, manner: &Manner, furniture: &[ItemId], height: f64) {
        for &item in furniture {
            if let Some(piece) = self.piece(item) {
                self.raise_to(manner, &piece, height);
            }
        }
    }

    /// Has furniture come to stand where it would if it was put down anew, all of it at once: the lowest comes first, and
    /// what is still to come keeps nothing up.
    fn bring_down(&mut self, manner: &Manner, furniture: &[ItemId]) {
        let pieces = furniture.iter().filter_map(|&item| self.piece(item));
        let mut pieces: Vec<FloorItem> = pieces.collect();
        pieces.sort_by(|one, other| one.z.total_cmp(&other.z));
        let mut in_the_air: BTreeSet<ItemId> = pieces.iter().map(|piece| piece.item.id).collect();
        for piece in pieces {
            let id = piece.item.id;
            // It may have gone along with what it stood on.
            let Some(piece) = self.piece(id) else {
                continue;
            };
            let arrangement = &self.ground.arrangement;
            let height = arrangement.resting_height(&piece, &in_the_air, &self.ground.layout);
            if let Some(height) = height {
                self.raise_to(manner, &piece, height);
            }
            in_the_air.remove(&id);
        }
    }

    /// Puts a piece at a height where it is. One that is there already is left alone.
    fn raise_to(&mut self, manner: &Manner, piece: &FloorItem, z: f64) {
        if is_as_high(z, piece.z) {
            return;
        }
        let step = Move {
            z: Some(z),
            ..Move::turn(piece.position, piece.rotation)
        };
        self.go(manner, piece.item.id, step);
    }

    /// Has rollers rest for so many cycles between their turns from now on, also when the room is opened again.
    fn set_roller_pace(&mut self, pace: i32) {
        if self.settings.rollers.speed != pace {
            self.settings.rollers.speed = pace;
            self.ledger.enter(Entry::RollerSpeed(pace));
        }
    }
}
