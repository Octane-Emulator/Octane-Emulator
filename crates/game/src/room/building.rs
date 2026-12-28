//! What helps people build: a height of their own to put furniture at, having it walked under, tiles that
//! say how high things are placed, and a place that is exact to the hair.

use super::command::Placement;
use super::visitor::{Client, VisitId};
use super::{Room, Sway, packet as room_packet};
use crate::floor::{Direction, Position};
use crate::furniture::placing::{CEILING, Refusal};
use crate::furniture::{FloorItem, ItemId, packet};
use crate::room::ledger::Entry;

/// How far a nudge takes a tile, in hundredths of what is one high.
const NUDGE: i32 = 1;

/// What somebody builds with, until they leave the room.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Tools {
    /// How far above the floor what they put down comes to stand, if they have picked that.
    pub(super) height: Option<f64>,
    /// Whether what they put down may be walked under.
    pub(super) allows_underpass: bool,
}

/// What somebody builds with from now on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tool {
    /// What they put down comes to stand this far above the floor, or on top of what is there.
    Height(Option<f64>),
    /// Whether what they put down may be walked under.
    Underpass(bool),
}

/// How high somebody has a tile that says how high things are placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// At so many hundredths. Whether people walk on more than one of them at once goes with it, or stays as
    /// it is.
    At(i32, Option<bool>),
    /// On top of what is under it.
    OnTop(Option<bool>),
    /// A little higher.
    Up,
    /// A little lower.
    Down,
}

/// Exactly where somebody puts something that is on the floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExactSpot {
    /// The square its corner is on.
    pub square: Position,
    /// Which way it faces.
    pub rotation: Direction,
    /// How high it stands.
    pub z: f64,
    /// Whether they may say so. Whoever may set wired may always.
    pub may_choose_height: bool,
}

/// How high a tile is, in hundredths, and what goes with it.
fn state_of(height: f64, is_multiple: bool) -> String {
    let height = hundredths(height);
    if is_multiple {
        format!("{height};1")
    } else {
        height.to_string()
    }
}

/// A height in whole hundredths.
fn hundredths(height: f64) -> i32 {
    // The emulator rounds a half up.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "no height is above the ceiling of a room"
    )]
    let whole = (height * 100.0 + 0.5).floor() as i32;
    whole
}

impl<C: Client> Room<C> {
    /// Somebody builds with something else.
    pub(super) fn take_tool(&mut self, visit: VisitId, tool: Tool) {
        if let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) {
            match tool {
                Tool::Height(height) => visitor.tools.height = height,
                Tool::Underpass(allows) => visitor.tools.allows_underpass = allows,
            }
        }
    }

    /// What somebody builds with.
    pub(super) fn tools_of(&self, visit: VisitId) -> Tools {
        self.visitor(visit)
            .map(|visitor| visitor.tools)
            .unwrap_or_default()
    }

    /// How high something comes to stand that somebody puts down on a square.
    pub(super) fn built_at(&self, visit: VisitId, at: &Placement, z: f64) -> f64 {
        let Placement::Floor(position, _) = at else {
            return z;
        };
        let floor = self.ground.layout.tile(*position);
        match (self.tools_of(visit).height, floor) {
            (Some(height), Some(tile)) => (f64::from(tile.model_height()) + height).min(CEILING),
            _ => z,
        }
    }

    /// Somebody sets how high things are placed on a tile.
    pub(super) fn set_level(&mut self, visit: VisitId, id: ItemId, level: Level) {
        if self.check_rights(visit).is_err() {
            return;
        }
        let Some(mut tile) = self.ground.arrangement.floor_item(id).cloned() else {
            return;
        };
        let Some(helper) = tile.item.definition.kind.helper else {
            return;
        };
        let was_multiple = has_many(&tile);
        let floor = self.ground.layout.tile(tile.position);
        let floor = floor.map_or(0.0, |square| f64::from(square.model_height()));
        let (height, is_multiple) = match level {
            Level::At(height, is_multiple) => {
                let asked = f64::from(height).max(floor * 100.0).min(CEILING * 100.0);
                (asked / 100.0, is_multiple)
            }
            Level::OnTop(is_multiple) => (self.top_under(&tile), is_multiple),
            Level::Up | Level::Down => {
                let by = f64::from(if level == Level::Up { NUDGE } else { -NUDGE });
                let asked = (tile.z + by / 100.0).max(floor).min(CEILING);
                (f64::from(hundredths(asked)) / 100.0, None)
            }
        };
        tile.z = height;
        tile.item.state = state_of(height, is_multiple.unwrap_or(was_multiple));

        let squares: Vec<Position> = tile.footprint().collect();
        self.ground.arrangement.put(tile.clone());
        self.ground.settle_tiles(&squares);
        if helper.carries_people() {
            self.settle_people(&squares);
        }
        self.tell(packet::floor_item_changed(&tile));
        self.tell_heights(&squares);
        self.tell(room_packet::level(id, hundredths(height)));
        self.ledger.enter(Entry::Changed((&tile).into()));
    }

    /// The highest something could stand on the squares of a tile if that were not there.
    fn top_under(&self, tile: &FloorItem) -> f64 {
        let squares = tile
            .footprint()
            .filter_map(|square| self.ground.layout.tile(square));
        let heights = squares.map(|square| {
            let arrangement = &self.ground.arrangement;
            arrangement
                .stack_height(square, Some(tile.item.id))
                .unwrap_or(-1.0)
        });
        heights.fold(0.0, f64::max)
    }

    /// Somebody puts something that is on the floor exactly somewhere.
    pub(super) fn put_at(&mut self, visit: VisitId, id: ItemId, spot: ExactSpot) {
        let Some(moving) = self.ground.arrangement.floor_item(id).cloned() else {
            return;
        };
        if !self.ground.layout.holds(spot.square) {
            return;
        }
        let facings = moving.item.definition.drawing.facings();
        let rotation = facings.map_or(spot.rotation, |facings| facings.placed(spot.rotation));
        let may_set_wired = self
            .visitor(visit)
            .is_some_and(|v| v.wired.may_set != Sway::Nothing);
        let may_choose = spot.may_choose_height || may_set_wired;
        let stays = spot.square == moving.position && rotation == moving.rotation;
        let is_as_high = spot.z.total_cmp(&moving.z).is_eq();

        let done = self.check_floor(visit, spot.square).and_then(|()| {
            if !may_choose && stays {
                self.tell_one(visit, packet::floor_item_changed(&moving));
                return Ok(());
            }
            let z = may_choose.then_some(spot.z);
            if stays && !is_as_high {
                self.raise_in_place(&moving, spot.z, self.tools_of(visit))
            } else {
                self.slide_to(visit, &moving, (spot.square, rotation), z)
            }
        });
        if let Err(why) = done {
            self.refuse(visit, why);
            self.tell_one(visit, packet::floor_item_changed(&moving));
        }
    }

    /// Has something slide somewhere that somebody has put it.
    fn slide_to(
        &mut self,
        visit: VisitId,
        moving: &FloorItem,
        (position, rotation): (Position, Direction),
        z: Option<f64>,
    ) -> Result<(), Refusal> {
        let tools = self.tools_of(visit);
        let others = self.others(visit);
        let site = self.site(&others);
        let mut moved = match z {
            Some(z) => {
                if site.obstacle(moving, position, rotation).is_some() {
                    return Err(Refusal::NoSpace);
                }
                site.raise(moving, position, rotation, (z, tools.height))?
            }
            None => site.shift(moving, position, rotation)?,
        };
        moved.item.allows_underpass |= tools.allows_underpass;

        let mut squares: Vec<Position> = moving.footprint().chain(moved.footprint()).collect();
        squares.sort_unstable();
        squares.dedup();
        self.ground.arrangement.put(moved.clone());
        self.stir(&moved.item);
        self.stack_totem(&moved, moving.position);
        if let Some(there) = self.ground.arrangement.floor_item(moved.item.id) {
            moved = there.clone();
        }
        self.ledger.enter(Entry::Changed((&moved).into()));
        self.notice_moved_away(moving, moved.position);
        // What that has set off may have moved it on, or changed it.
        if let Some(there) = self.ground.arrangement.floor_item(moved.item.id) {
            moved = there.clone();
        }
        self.close_passage(moved.item.id);
        self.tell_heights(&squares);
        self.settle_people(&squares);
        self.moved_from_under(moving, &moved);
        self.show_slide(moving, &moved);
        self.rollers.rest(moved.item.id);
        Ok(())
    }
}

/// Whether people walk on more than one of these tiles at once.
pub(crate) fn has_many(tile: &FloorItem) -> bool {
    let state = tile.item.state.split_once(';');
    tile.item.definition.kind.helper.is_some() && state.is_some_and(|(_, many)| many == "1")
}
