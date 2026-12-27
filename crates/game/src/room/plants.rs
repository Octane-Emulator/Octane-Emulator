//! Plants that grow when somebody waters them, and die when nobody does.
//!
//! How far a plant is outlives the room, and is written down beside its state. Its times are in seconds since 1970, as
//! they go on while the room is closed.

use std::collections::HashMap;

use super::Room;
use super::ledger::Entry;
use super::letting::now;
use super::visitor::{Client, VisitId};
use super::wired::clock::PULSE;
use crate::furniture::details::Details;
use crate::furniture::{Growth, Item, ItemId, Shown, packet};

/// The effect of a watering can.
pub(super) const WATERING_CAN: i32 = 192;
/// For how many cycles somebody has one: half a minute.
pub(super) const WATERS_FOR: u32 = 60;
/// How far away somebody can water a plant: from the squares around it.
const REACH: f64 = 1.5;
/// How many seconds it is until it is seen again which plants have died.
const BETWEEN_LOOKS: i64 = 3;
/// How many pulses it is until a plant is shown to anybody again who clicks on it: a quarter of a second.
const BETWEEN_SHOWINGS: u64 = 250_u64.div_ceil(PULSE as u64);

/// What a hotel has settled about plants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlantRules {
    /// How many seconds after it has been watered a plant takes more.
    pub thirsty_after: i64,
    /// How many seconds after that it dies.
    pub dies_after: i64,
}

impl Default for PlantRules {
    fn default() -> Self {
        Self {
            thirsty_after: 30 * 60,
            dies_after: 24 * 60 * 60,
        }
    }
}

/// How far a plant is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plant {
    /// How often it has grown.
    pub grown: i32,
    /// When it was watered last, or put down. Zero is never.
    pub watered_at: i64,
    /// Whether it is dead. Nothing brings it back then.
    pub is_dead: bool,
}

impl Plant {
    const fn new(now: i64) -> Self {
        Self {
            grown: 0,
            watered_at: now,
            is_dead: false,
        }
    }

    /// How many seconds it is still content for, given how long it is for once it is watered.
    fn left(self, of: i64, now: i64) -> i64 {
        of.saturating_sub(now.saturating_sub(self.watered_at))
            .max(0)
    }

    fn growth(self, rules: PlantRules, now: i64) -> Growth {
        let seconds = |left: i64| i32::try_from(left).unwrap_or(i32::MAX);
        let is_dry = self.is_dead || self.watered_at <= 0;
        let since = if self.watered_at > 0 {
            self
        } else {
            Self::new(now)
        };
        Growth {
            thirsty_in: if is_dry {
                0
            } else {
                seconds(self.left(rules.thirsty_after, now))
            },
            dies_in: if self.is_dead {
                -1
            } else {
                seconds(since.left(rules.dies_after, now))
            },
        }
    }
}

/// The plants in a room.
#[derive(Debug, Default)]
pub(super) struct Bed {
    plants: HashMap<ItemId, Plant>,
    /// The second for which everybody would be told how long they have.
    told_at: i64,
    /// When it is seen next which have died.
    looks_at: i64,
    /// When each was last shown to whoever used it, in pulses.
    shown_at: HashMap<ItemId, u64>,
}

fn is_plant(item: &Item) -> bool {
    item.definition.kind.shown == Shown::Details(Details::Plant)
}

/// How often a plant grows, and the state it has once it is dead.
fn stages(item: &Item) -> (i32, i32) {
    let states = item.definition.states;
    let guess = (
        states.saturating_sub(2).max(0),
        states.saturating_sub(1).max(1),
    );
    item.definition.service.grows.unwrap_or(guess)
}

impl<C: Client> Room<C> {
    /// With what is known of the plants in it. Of others it is written down that they have just been put there.
    #[must_use]
    pub fn with_plants(mut self, known: &HashMap<ItemId, Plant>) -> Self {
        let floor = self.ground.arrangement.floor_items();
        let plants = floor.filter(|item| is_plant(&item.item));
        let plants: Vec<ItemId> = plants.map(|item| item.item.id).collect();
        for id in plants {
            if let Some(plant) = known.get(&id) {
                self.bed.plants.insert(id, *plant);
            } else {
                self.set_plant(id, Plant::new(now()));
            }
            self.draw_plant(id);
        }
        self
    }

    fn set_plant(&mut self, id: ItemId, plant: Plant) {
        self.bed.plants.insert(id, plant);
        self.ledger.enter(Entry::Grown(id, Some(plant)));
    }

    /// Has a plant look as far as it is.
    fn draw_plant(&mut self, id: ItemId) {
        let arrangement = &mut self.ground.arrangement;
        let (Some(item), Some(plant)) = (arrangement.item(id), self.bed.plants.get(&id)) else {
            return;
        };
        let (_, dead) = stages(item);
        let look = if plant.is_dead { dead } else { plant.grown };
        let growth = plant.growth(self.settings.plants, now());
        arrangement.set_state(id, look.to_string());
        arrangement.set_growth(id, Some(growth));
    }

    /// A plant is not what it was, for everybody to see.
    fn change_plant(&mut self, id: ItemId, plant: Plant) {
        self.set_plant(id, plant);
        self.draw_plant(id);
        self.show_anew(id);
        self.save(id);
    }

    /// A plant has been put down, and is as it was once.
    pub(super) fn plant(&mut self, id: ItemId) {
        if self.ground.arrangement.item(id).is_some_and(is_plant) {
            self.set_plant(id, Plant::new(now()));
            self.draw_plant(id);
            self.show_anew(id);
        }
    }

    /// Something is about to be taken out. Nothing is known of it any more if it is a plant.
    pub(super) fn uproot(&mut self, id: ItemId) {
        self.bed.shown_at.remove(&id);
        if self.bed.plants.remove(&id).is_some() {
            self.ground.arrangement.set_growth(id, None);
            self.ledger.enter(Entry::Grown(id, None));
        }
    }

    /// Whether something is a plant that is dead.
    pub(super) fn is_withered(&self, id: ItemId) -> bool {
        self.bed.plants.get(&id).is_some_and(|plant| plant.is_dead)
    }

    /// Somebody clicks on a plant. They are told how long it has, and water it if they have what that takes.
    pub(super) fn water(&mut self, visit: VisitId, id: ItemId) {
        let pulse = self.wired.now();
        let shown_at = self.bed.shown_at.get(&id);
        let Some(plant) = self.bed.plants.get(&id).copied() else {
            return;
        };
        if shown_at.is_none_or(|&at| pulse.saturating_sub(at) >= BETWEEN_SHOWINGS) {
            self.bed.shown_at.insert(id, pulse);
            self.draw_plant(id);
            if let Some(item) = self.ground.arrangement.floor_item(id) {
                self.tell_one(visit, packet::floor_item_changed(item));
            }
        }
        let Some(item) = self.ground.arrangement.floor_item(id) else {
            return;
        };
        let can_reach = self.visitor(visit).is_some_and(|visitor| {
            visitor.bearing.effect() == WATERING_CAN
                && visitor.unit.position().distance(item.position) <= REACH
        });
        let (most, _) = stages(&item.item);
        let now = now();
        let is_content =
            plant.watered_at > 0 && plant.left(self.settings.plants.thirsty_after, now) > 0;
        if can_reach && !plant.is_dead && !is_content {
            let plant = Plant {
                grown: plant.grown.saturating_add(1).min(most),
                watered_at: now,
                ..plant
            };
            self.change_plant(id, plant);
        }
    }

    /// Has every plant die that nobody has watered for too long.
    pub(super) fn tend_plants(&mut self) {
        if self.bed.plants.is_empty() {
            return;
        }
        let now = now();
        if now != self.bed.told_at {
            self.bed.told_at = now;
            for (&id, plant) in &self.bed.plants {
                let growth = plant.growth(self.settings.plants, now);
                self.ground.arrangement.set_growth(id, Some(growth));
            }
        }
        if now < self.bed.looks_at {
            return;
        }
        self.bed.looks_at = now.saturating_add(BETWEEN_LOOKS);
        let dies_after = self.settings.plants.dies_after;
        let plants = self.bed.plants.iter();
        let mut dying: Vec<(ItemId, Plant)> = plants
            .filter(|(_, plant)| !plant.is_dead && plant.watered_at > 0)
            .filter(|(_, plant)| plant.left(dies_after, now) == 0)
            .map(|(&id, &plant)| (id, plant))
            .collect();
        dying.sort_unstable_by_key(|&(id, _)| id);
        for (id, plant) in dying {
            let plant = Plant {
                is_dead: true,
                ..plant
            };
            self.change_plant(id, plant);
        }
    }
}
