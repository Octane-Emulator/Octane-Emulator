//! What may be put where in a room, and how high it comes to stand.
//!
//! The rules are the reference implementation's. Whoever asks changes nothing by asking: a place is
//! worked out first, and only something that has one is put there. The reference implementation turns
//! a piece before it knows whether it may stay, and leaves it turned where it may not.

use super::arrangement::Arrangement;
use super::item::{FloorItem, Item, ItemId, footprint};
use super::kind::{Banzai, Freeze, Helper, Nature};
use crate::floor::{Direction, Layout, Position, Tile, TileState, height};
use crate::walking::Occupied;

/// How high anything in a room may stand.
pub(crate) const CEILING: f64 = 80.0;

/// The water that goes on top of other things.
const STACKABLE_WATER: &str = "stackable_water";

/// How much furniture a room holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// In all.
    pub total: usize,
    /// On the floor.
    pub floor: usize,
    /// On the walls.
    pub walls: usize,
    /// Notes on the walls, which count for nothing else.
    pub notes: usize,
    /// Whether what people can be on top of may be put down where somebody stands.
    pub under_people: bool,
    /// Whether what two people lock together has to belong to one of them.
    pub locks_need_owner: bool,
    /// Whether rollers may go on top of things and under them, and lift what they take along.
    pub rollers_are_free: bool,
}

impl Default for Limits {
    /// The reference implementation's own.
    fn default() -> Self {
        Self {
            total: 8000,
            floor: 4000,
            walls: 4000,
            notes: 200,
            under_people: false,
            locks_need_owner: false,
            rollers_are_free: false,
        }
    }
}

/// Why something was not put where it was meant to go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Whoever asked may not change anything in this room.
    NoRights,
    /// It does not fit there: there is no floor, somebody is in the way, or what is there takes
    /// nothing on top of it.
    NoSpace,
    /// The room holds as much as it can.
    RoomFull,
    /// The room has a dimmer already.
    SecondDimmer,
    /// The room has a jukebox already.
    SecondJukebox,
    /// There are as many notes on the walls as there can be.
    NotesFull,
    /// Whoever has a box that lets programs at a room can only put it in a room of their own.
    NotTheirRoom,
    /// There is one of those already.
    SecondWebBox,
}

impl Refusal {
    /// The text the client shows for it, by the name it has in the client's texts.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::NoRights => "${room.error.cant_set_not_owner}",
            Self::NoSpace => "${room.error.cant_set_item}",
            Self::RoomFull => "${room.error.max_furniture}",
            Self::SecondDimmer => "${room.error.max_dimmers}",
            Self::SecondJukebox => "${room.errors.max_soundfurni}",
            Self::NotesFull => "${room.error.max_stickies}",
            Self::NotTheirRoom => "${wiredfurni.web_api.error.own_room_only}",
            Self::SecondWebBox => "${wiredfurni.web_api.error.one_per_room}",
        }
    }
}

/// What keeps a piece from being moved somewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Obstacle {
    /// There is no floor, or what is there takes nothing on top of it.
    NoRoom,
    /// Somebody stands on this square.
    Somebody(Position),
}

/// Some of the furniture in a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pieces {
    /// All of it.
    All,
    /// These pieces.
    These(Vec<ItemId>),
}

impl Default for Pieces {
    /// None of it.
    fn default() -> Self {
        Self::These(Vec::new())
    }
}

impl Pieces {
    fn has(&self, id: ItemId) -> bool {
        match self {
            Self::All => true,
            Self::These(pieces) => pieces.contains(&id),
        }
    }

    /// Whether there is any but one piece among it.
    pub(crate) fn has_others(&self, than: ItemId) -> bool {
        match self {
            Self::All => true,
            Self::These(pieces) => pieces.iter().any(|&id| id != than),
        }
    }
}

/// What a piece goes through that is moved, and what stops it. A piece is nothing to itself.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Passage {
    /// What it goes through as if it were not there. It still comes to stand on top of it.
    pub through: Pieces,
    /// What it cannot be on a square with, even if it is what it would go through.
    pub stopped_by: Pieces,
}

impl Passage {
    /// Whether it cannot be on a square with a piece.
    pub(crate) fn stops(&self, id: ItemId) -> bool {
        self.stopped_by.has(id)
    }

    /// Whether it goes through a piece.
    pub(crate) fn lets_through(&self, id: ItemId) -> bool {
        self.through.has(id) && !self.stops(id)
    }
}

/// A room somebody wants to put something in.
#[derive(Debug, Clone, Copy)]
pub struct Site<'a> {
    /// Its floor.
    pub layout: &'a Layout,
    /// What is in it.
    pub arrangement: &'a Arrangement,
    /// Where everybody stands but whoever asks. They are in nobody's way themselves.
    pub others: &'a Occupied,
    /// How much it holds.
    pub limits: Limits,
    /// What a piece goes through that is moved, and what stops it, if that is any other than usual.
    pub passage: Option<&'a Passage>,
}

impl Site<'_> {
    /// What keeps a piece from being moved to a square by itself, or turned. Unlike [`shift`](Self::shift)
    /// it minds people where the piece stands already too, and does not mind how high it would come to stand.
    pub(crate) fn obstacle(
        &self,
        moving: &FloorItem,
        position: Position,
        rotation: Direction,
    ) -> Option<Obstacle> {
        let item = &moving.item;
        let squares: Vec<Position> = footprint(&item.definition, position, rotation).collect();
        if !squares.iter().all(|&square| self.layout.holds(square)) {
            return Some(Obstacle::NoRoom);
        }
        if item.definition.kind.helper.is_some() {
            return None;
        }
        let mut tiles = Vec::with_capacity(squares.len());
        for tile in squares.into_iter().filter_map(|at| self.layout.tile(at)) {
            if tile.state() == TileState::Invalid {
                return Some(Obstacle::NoRoom);
            }
            if self.check_free(item, tile).is_err() {
                return Some(Obstacle::Somebody(tile.position()));
            }
            tiles.push(tile);
        }

        if self.is_stopped(item, &tiles) || !self.is_bare_for(item, &tiles) {
            return Some(Obstacle::NoRoom);
        }

        // Raised or lowered it lands on nothing new, and what stands on it is not in its way.
        let is_only_raised =
            self.passage.is_none() && position == moving.position && rotation == moving.rotation;
        let takes_nothing = |tile: &&Tile| {
            let at = tile.position();
            let top = if is_only_raised {
                self.arrangement.top_below(at, moving.z)
            } else {
                self.top_in_the_way(at, item)
            };
            top.is_some_and(|top| !top.item.definition.allows_stacking) && !tile.allows_stacking()
        };
        tiles.iter().any(takes_nothing).then_some(Obstacle::NoRoom)
    }

    /// Something as it is once it has been moved to a square, or turned, and put at some height there.
    /// People are not in its way. Whoever has picked how far above the floor they build has it stand there, once
    /// it is found to be able to go where they asked.
    ///
    /// # Errors
    ///
    /// [`Refusal`] when it may not be moved there.
    pub(crate) fn raise(
        &self,
        moving: &FloorItem,
        position: Position,
        rotation: Direction,
        (z, picked): (f64, Option<f64>),
    ) -> Result<FloorItem, Refusal> {
        let is_in_the_way = self.obstacle(moving, position, rotation) == Some(Obstacle::NoRoom);
        let tiles = self.tiles(&moving.item, position, rotation)?;
        let floor = tiles.first().map_or(0, |tile| tile.model_height());
        if is_in_the_way || z > CEILING || z < f64::from(floor) {
            return Err(Refusal::NoSpace);
        }
        let z = match moving.item.definition.kind.helper {
            Some(Helper::StackAndWalk) => self.builders_height(&moving.item, position, &tiles),
            _ => picked.map_or(z, |picked| f64::from(floor) + picked),
        };
        Ok(put_down(moving, position, rotation, z.min(CEILING), floor))
    }

    /// How high something new comes to stand on a square.
    ///
    /// # Errors
    ///
    /// [`Refusal`] when it may not be put there.
    pub fn place(
        &self,
        item: &Item,
        position: Position,
        rotation: Direction,
    ) -> Result<f64, Refusal> {
        if self.arrangement.floor_items().len() >= self.limits.floor {
            return Err(Refusal::RoomFull);
        }
        let tiles = self.tiles(item, position, rotation)?;

        if item.definition.kind.helper.is_none() {
            if !self.is_bare_for(item, &tiles) {
                return Err(Refusal::NoSpace);
            }
            for tile in &tiles {
                self.check_free(item, tile)?;
                let top = self.arrangement.top(tile.position(), None);
                if top.is_some_and(|top| !top.item.definition.allows_stacking)
                    && !tile.allows_stacking()
                {
                    return Err(Refusal::NoSpace);
                }
            }
        }
        Ok(tiles
            .iter()
            .map(|tile| tile.stack_height())
            .fold(0.0, f64::max))
    }

    /// Something as it comes to stand when it is moved to a square, or turned.
    ///
    /// # Errors
    ///
    /// [`Refusal`] when it may not be moved there.
    pub fn shift(
        &self,
        moving: &FloorItem,
        position: Position,
        rotation: Direction,
    ) -> Result<FloorItem, Refusal> {
        let item = &moving.item;
        let tiles = self.tiles(item, position, rotation)?;
        let helper = self.arrangement.helper(position, Some(item.id));
        let is_helper = item.definition.kind.helper.is_some();

        if helper.is_none() && !is_helper {
            for tile in &tiles {
                // Turned where it stands, only the squares it newly covers have to be free. With a passage
                // nobody looks at those, for they have been looked at before.
                let was_there = position == moving.position
                    && (self.passage.is_some()
                        || moving.footprint().any(|square| square == tile.position()));
                if !was_there {
                    self.check_room_on(item, tile)?;
                }
            }
            if self.is_stopped(item, &tiles) || !self.is_bare_for(item, &tiles) {
                return Err(Refusal::NoSpace);
            }
        }

        // The highest thing where it goes, if that is not the piece itself. Of two that reach equally
        // high the other one counts, so that the piece comes to stand on it. The reference
        // implementation leaves that to the order of a hash set, and at times puts one inside the
        // other.
        let on_site = || {
            tiles
                .iter()
                .flat_map(|tile| self.arrangement.at(tile.position()))
                .filter(|there| !self.is_passed(item, there))
        };
        let own_top = on_site()
            .find(|there| there.item.id == item.id)
            .map(FloorItem::top);
        let other = on_site()
            .filter(|there| there.item.id != item.id)
            .reduce(|best, there| {
                if best.top() > there.top() {
                    best
                } else {
                    there
                }
            })
            .filter(|other| own_top.is_none_or(|own| other.top() >= own));
        if rotation != moving.rotation
            && let Some(other) = other
        {
            let takes_nothing = helper.is_none() && !other.item.definition.allows_stacking;
            if takes_nothing || other.top() + item.height() > CEILING {
                return Err(Refusal::NoSpace);
            }
        }

        let floor = tiles.first().map_or(0, |tile| tile.model_height());
        let z = if let Some(helper) = helper {
            helper.z
        } else if item.definition.kind.helper == Some(Helper::StackAndWalk) {
            self.builders_height(item, position, &tiles)
        } else if own_top.is_some() && other.is_none() {
            // Nothing is above it where it goes, so it stays as high as it is.
            moving.z
        } else if let (true, Some(other)) = (is_helper, other) {
            other.z + other.item.definition.height
        } else {
            tiles
                .iter()
                .filter_map(|tile| self.landing(item, tile))
                .reduce(f64::max)
                .ok_or(Refusal::NoSpace)?
        };
        if z > CEILING || z < f64::from(floor) {
            return Err(Refusal::NoSpace);
        }

        Ok(put_down(moving, position, rotation, z, floor))
    }

    /// Whether a piece goes through another.
    fn is_passed(&self, moving: &Item, other: &FloorItem) -> bool {
        let id = other.item.id;
        self.passage
            .is_some_and(|passage| id != moving.id && passage.lets_through(id))
    }

    /// Whether these squares have nothing on them, if that is what this takes. A roller goes on the floor itself, and
    /// water on that or in other water. A tile of a game goes on the floor as well, and to somebody who would move it
    /// it is in its own way: nobody turns one where it lies.
    fn is_bare_for(&self, item: &Item, tiles: &[&Tile]) -> bool {
        let kind = &item.definition.kind;
        let is_water = kind.nature == Nature::Water && !kind.has_heights;
        let bears_water = |other: &Item| {
            other.definition.kind.nature == Nature::Water && !other.definition.kind.has_heights
        };
        let is_tile = matches!(
            kind.nature,
            Nature::Banzai(Banzai::Tile) | Nature::Freeze(Freeze::Tile)
        );
        let needs_bare = if is_water {
            !item.definition.name.eq_ignore_ascii_case(STACKABLE_WATER)
        } else {
            is_tile || kind.nature == Nature::Roller && !self.limits.rollers_are_free
        };
        let minds_itself = is_tile && self.passage.is_none();
        !needs_bare
            || tiles.iter().all(|tile| {
                let mut there = self.arrangement.at(tile.position());
                there.all(|other| {
                    other.item.id == item.id && !minds_itself
                        || self.is_passed(item, other)
                        || is_water && bears_water(&other.item)
                })
            })
    }

    /// Whether there is something on any of these squares that a piece cannot be on a square with.
    fn is_stopped(&self, moving: &Item, tiles: &[&Tile]) -> bool {
        self.passage.is_some_and(|passage| {
            tiles.iter().any(|tile| {
                let mut there = self.arrangement.at(tile.position());
                there.any(|other| {
                    other.item.id != moving.id && passage.stopped_by.has(other.item.id)
                })
            })
        })
    }

    /// The highest thing on a square of all that a piece does not go through.
    fn top_in_the_way(&self, position: Position, moving: &Item) -> Option<&FloorItem> {
        let is_other = |there: &FloorItem| there.item.id != moving.id;
        self.arrangement.top_of(position, |there| {
            is_other(there) && !self.is_passed(moving, there)
        })
    }

    /// How high a piece comes to stand on a square, or nothing where what is there takes nothing on top of
    /// it.
    ///
    /// What it goes through it still comes to stand on, and on a seat like that as on anything else.
    fn landing(&self, moving: &Item, tile: &Tile) -> Option<f64> {
        if self.passage.is_none() {
            return self.arrangement.stack_height(tile, Some(moving.id));
        }
        let position = tile.position();
        let helped = self
            .arrangement
            .at(position)
            .filter(|there| there.item.definition.kind.helper.is_some())
            .filter(|there| there.item.id != moving.id && !self.is_passed(moving, there))
            .map(|helper| helper.z)
            .reduce(f64::max);
        if helped.is_some() {
            return helped;
        }
        let top = self.arrangement.top(position, Some(moving.id));
        Some(top.map_or_else(
            || f64::from(tile.model_height()),
            |top| {
                if top.item.definition.allows_sitting && !self.is_passed(moving, top) {
                    top.z
                } else {
                    top.top()
                }
            },
        ))
    }

    /// How high a tile stands that a builder has laid on a square, and that people walk on as well.
    fn builders_height(&self, item: &Item, position: Position, tiles: &[&Tile]) -> f64 {
        let helper = self.arrangement.helper(position, Some(item.id));
        let set = helper.map_or_else(|| helper_height(&item.state), |helper| helper.z);
        tiles
            .iter()
            .map(|tile| f64::from(tile.model_height()))
            .fold(set, f64::max)
    }

    /// The squares something would cover, the one under its corner first, if they are all floor.
    fn tiles(
        &self,
        item: &Item,
        position: Position,
        rotation: Direction,
    ) -> Result<Vec<&Tile>, Refusal> {
        footprint(&item.definition, position, rotation)
            .map(|square| {
                self.layout
                    .tile(square)
                    .filter(|tile| tile.state() != TileState::Invalid)
                    .ok_or(Refusal::NoSpace)
            })
            .collect()
    }

    /// Whether nobody is in the way on a square.
    fn check_free(&self, item: &Item, tile: &Tile) -> Result<(), Refusal> {
        let goes_under = self.limits.under_people && item.holds_people();
        if !goes_under && self.others.contains(tile.position()) {
            return Err(Refusal::NoSpace);
        }
        Ok(())
    }

    /// Whether something can be moved onto a square: it is free, and takes something on top.
    fn check_room_on(&self, item: &Item, tile: &Tile) -> Result<(), Refusal> {
        self.check_free(item, tile)?;
        let top = if self.passage.is_some() {
            self.top_in_the_way(tile.position(), item)
        } else {
            let top = self.arrangement.top(tile.position(), None);
            top.filter(|top| top.item.id != item.id)
        };
        let takes_nothing =
            top.is_some_and(|top| !tile.allows_stacking() || !top.item.definition.allows_stacking);
        if takes_nothing {
            return Err(Refusal::NoSpace);
        }
        Ok(())
    }
}

/// Something as it is on another square. Two of the builder's tiles always lie on the floor, and have that
/// height for their state.
fn put_down(
    moving: &FloorItem,
    position: Position,
    rotation: Direction,
    z: f64,
    floor: u8,
) -> FloorItem {
    let mut moved = FloorItem {
        position,
        rotation,
        z,
        ..moving.clone()
    };
    if matches!(
        moving.item.definition.kind.helper,
        Some(Helper::Stack | Helper::Walk)
    ) {
        moved.z = f64::from(floor);
        moved.item.state = height::text(moved.z * 100.0);
    }
    moved
}

/// The height a builder's tile keeps in its state, in hundredths. One that keeps none is on the
/// floor.
fn helper_height(state: &str) -> f64 {
    let state = state.split(';').next().unwrap_or_default();
    state
        .parse::<f64>()
        .ok()
        .filter(|height| height.is_finite())
        .map_or(0.0, |hundredths| hundredths / 100.0)
}
