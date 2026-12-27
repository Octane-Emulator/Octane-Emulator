//! Furniture that goes by what is beside it, on it or under it: water that runs together, what floats, and totems.

use super::Room;
use super::visitor::{Client, VisitId};
use crate::floor::{Layout, Position, TileState};
use crate::furniture::{Arrangement, FloorItem, Item, ItemId, Nature, Totem, next_head, set_on};

/// The squares around a pool of two by two, from the one behind its corner on, row by row, as steps from its corner.
/// Whether each is at a corner of the pool.
const SHORE: [(i32, i32, bool); 12] = [
    (-1, -1, true),
    (0, -1, false),
    (1, -1, false),
    (2, -1, true),
    (-1, 0, false),
    (2, 0, false),
    (-1, 1, false),
    (2, 1, false),
    (-1, 2, true),
    (0, 2, false),
    (1, 2, false),
    (2, 2, true),
];

/// The state of what floats when there is no water under it.
pub(super) const DRY: &str = "0";

const SHALLOW: &str = "bw_water_1";
const DEEP: &str = "bw_water_2";

pub(super) fn is_pool(item: &Item) -> bool {
    item.definition.kind.nature == Nature::Water && !item.definition.kind.has_heights
}

pub(super) fn floats(item: &Item) -> bool {
    item.definition.kind.nature == Nature::Water && item.definition.kind.has_heights
}

/// Whether two pools are one where they touch: both are of a kind, or a shallow one meets another at its corner.
fn runs_into(pool: &Item, other: &Item, is_corner: bool) -> bool {
    let is = |item: &Item, name: &str| item.definition.name.eq_ignore_ascii_case(name);
    let is_other = is(other, SHALLOW) || is(other, DEEP);
    pool.definition.id == other.definition.id || is_corner && is(pool, SHALLOW) && is_other
}

/// The state of a pool: for each square around it a bit, which is set where it has no edge.
fn shore(arrangement: &Arrangement, layout: &Layout, pool: &FloorItem) -> String {
    let bits = SHORE
        .iter()
        .fold(0_u32, |bits, &(columns, rows, is_corner)| {
            let step = |from: u16, by: i32| u16::try_from(i32::from(from).saturating_add(by)).ok();
            let square = step(pool.position.x, columns).zip(step(pool.position.y, rows));
            let square = square.map(|(x, y)| Position::new(x, y));
            let tile = square.and_then(|square| layout.tile(square));
            let is_void = tile.is_none_or(|tile| tile.state() == TileState::Invalid);
            let is_wet = square.is_some_and(|square| {
                let mut there = arrangement.at(square).filter(|other| other.z >= pool.z);
                there.any(|other| {
                    is_pool(&other.item) && runs_into(&pool.item, &other.item, is_corner)
                })
            });
            (bits << 1) | u32::from(is_wet || is_void && !is_corner)
        });
    bits.to_string()
}

/// The state of something that floats if there is water wherever it is.
fn afloat(arrangement: &Arrangement, item: &FloorItem) -> String {
    let is_wet = |square| arrangement.at(square).any(|other| is_pool(&other.item));
    u32::from(item.footprint().all(is_wet)).to_string()
}

/// Everything that is in another state than it should be for the water in the room, and which that is.
fn tide(arrangement: &Arrangement, layout: &Layout) -> Vec<(ItemId, String)> {
    let states = arrangement.floor_items().filter_map(|item| {
        let state = if is_pool(&item.item) {
            shore(arrangement, layout, item)
        } else if floats(&item.item) {
            afloat(arrangement, item)
        } else {
            return None;
        };
        (state != item.item.state).then_some((item.item.id, state))
    });
    states.collect()
}

impl<C: Client> Room<C> {
    /// The water of a room that opens has the edges it should have.
    pub(super) fn settle_water(&mut self) {
        for (id, state) in tide(&self.ground.arrangement, &self.ground.layout) {
            self.ground.arrangement.set_state(id, state);
            self.save(id);
        }
    }

    /// Something has come, gone or been moved. If it has to do with water, the water runs together anew.
    pub(super) fn stir(&mut self, moved: &Item) {
        if moved.definition.kind.nature != Nature::Water {
            return;
        }
        for (id, state) in tide(&self.ground.arrangement, &self.ground.layout) {
            let item = self.ground.arrangement.item(id);
            let is_afloat = item.is_some_and(floats);
            self.ground.arrangement.set_state(id, state);
            self.save(id);
            if is_afloat {
                self.show_state(id);
            } else {
                self.show_anew(id);
            }
        }
    }

    /// A piece of a totem has been moved from a square. A head takes the colour of the legs it is on now, and one that
    /// was on legs loses theirs.
    pub(super) fn stack_totem(&mut self, moved: &FloorItem, from: Position) {
        match moved.item.definition.kind.nature {
            Nature::Totem(Totem::Head) => self.set_head(moved.item.id, None),
            Nature::Totem(Totem::Legs) => self.colour_heads(from, moved.z),
            _ => {}
        }
    }

    /// Somebody turns the head of a totem.
    pub(super) fn turn_head(&mut self, visit: VisitId, id: ItemId) {
        if self.check_rights(visit).is_ok()
            && let Some(head) = self.ground.arrangement.item(id)
        {
            let next = next_head(&head.state);
            self.set_head(id, Some(&next));
        }
    }

    /// Every head on a square that is above legs at this height is coloured as what it is on.
    pub(super) fn colour_heads(&mut self, at: Position, height: f64) {
        let there = self.ground.arrangement.at(at);
        let heads = there.filter(|item| {
            item.item.definition.kind.nature == Nature::Totem(Totem::Head) && item.z > height
        });
        let heads: Vec<ItemId> = heads.map(|head| head.item.id).collect();
        for head in heads {
            self.set_head(head, None);
        }
    }

    fn set_head(&mut self, id: ItemId, next: Option<&str>) {
        let Some(head) = self.ground.arrangement.floor_item(id) else {
            return;
        };
        let legs = self.totem_below(head, Totem::Legs);
        let legs = legs.map(|legs| legs.item.state.as_str());
        let state = set_on(next.unwrap_or(&head.item.state), legs);
        self.ground.arrangement.set_state(id, state);
        self.save(id);
        self.show_anew(id);
    }

    /// A piece of a totem on the same square as another, and below that.
    pub(super) fn totem_below(&self, piece: &FloorItem, which: Totem) -> Option<&FloorItem> {
        let mut there = self.ground.arrangement.at(piece.position);
        there.find(|item| {
            item.item.definition.kind.nature == Nature::Totem(which) && item.z < piece.z
        })
    }
}
