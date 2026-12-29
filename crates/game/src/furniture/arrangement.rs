//! Everything that stands in a room and hangs on its walls.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use super::crest::Crest;
use super::definition::Definition;
use super::highscore::HighScores;
use super::item::{FloorItem, Item, ItemId, Stage, WallItem};
use super::kind::{Helper, Nature, Rule};
use crate::floor::{Direction, Layout, Position, Tile, TileState};
use crate::walking::{Cover, Rest, Seat, Surface};

/// A fence for horses, as one finds it on one of its squares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fence {
    pub(crate) item: ItemId,
    /// Whether its bar is over this square.
    pub(crate) is_bar: bool,
}

/// How much room there has to be under something for people to walk there.
const HEADROOM: f64 = 1.5;

/// Everything that stands in a room and hangs on its walls.
///
/// # What is on top
///
/// Most questions about a square come down to which piece on it is the highest. Where two reach
/// equally high, the one with the higher number counts. The reference implementation takes whichever
/// comes last out of a hash set, and so may answer differently each time the room is opened.
#[derive(Debug, Clone, Default)]
pub struct Arrangement {
    floor: BTreeMap<ItemId, FloorItem>,
    walls: BTreeMap<ItemId, WallItem>,
    /// What covers each square, in the order of its numbers.
    squares: HashMap<Position, Vec<ItemId>>,
    /// What is on loan, by the numbers the clients have for it.
    loans: HashMap<i32, ItemId>,
    /// Whether people may walk under everything in the room that is high enough.
    allows_underpass: bool,
    /// How often something has been put on the floor, or taken from it.
    changes: u64,
}

impl Arrangement {
    /// A room with these things in it.
    #[must_use]
    pub fn new(
        floor: impl IntoIterator<Item = FloorItem>,
        walls: impl IntoIterator<Item = WallItem>,
        allows_underpass: bool,
    ) -> Self {
        let mut arrangement = Self {
            allows_underpass,
            ..Self::default()
        };
        for item in floor {
            arrangement.put(item);
        }
        for wall in walls {
            arrangement.hang(wall);
        }
        arrangement
    }

    /// Whether people may walk under everything that is high enough from now on. A square is only
    /// worked out again once something on it changes, as in the reference implementation.
    pub const fn allow_underpass(&mut self, allowed: bool) {
        self.allows_underpass = allowed;
    }

    /// A number that is another once something has been put on the floor since, or taken from it.
    #[must_use]
    pub const fn changes(&self) -> u64 {
        self.changes
    }

    /// What stands on the floor, in the order of its numbers.
    pub fn floor_items(&self) -> impl ExactSizeIterator<Item = &FloorItem> + Clone {
        self.floor.values()
    }

    /// What hangs on the walls, in the order of its numbers.
    pub fn wall_items(&self) -> impl ExactSizeIterator<Item = &WallItem> + Clone {
        self.walls.values()
    }

    /// Something that stands on the floor.
    #[must_use]
    pub fn floor_item(&self, id: ItemId) -> Option<&FloorItem> {
        self.floor.get(&id)
    }

    /// Something that hangs on a wall.
    #[must_use]
    pub fn wall_item(&self, id: ItemId) -> Option<&WallItem> {
        self.walls.get(&id)
    }

    /// What is meant by a number: something on loan by what the clients call it, and anything else by what the hotel
    /// does. It comes with both. A number for something on loan that is not here is nothing's.
    #[must_use]
    pub fn known(&self, id: ItemId) -> ItemId {
        if self.loans.is_empty() && id.get() < ItemId::FIRST_ON_LOAN {
            id
        } else if id.get() >= ItemId::FIRST_ON_LOAN {
            let known = self.loans.get(&id.get());
            known.copied().unwrap_or(const { ItemId::new(0) })
        } else {
            self.item(id).map_or(id, |item| item.id)
        }
    }

    /// How much of it is on loan from the builders' club, as the place the next of that has.
    #[must_use]
    pub fn loans(&self) -> u16 {
        u16::try_from(self.loans.len()).unwrap_or(0)
    }

    fn note_loan(&mut self, id: ItemId) {
        if id.is_on_loan() {
            self.loans.insert(id.shown(), id);
        }
    }

    fn forget_loan(&mut self, id: ItemId) {
        if id.is_on_loan() && self.loans.get(&id.shown()) == Some(&id) {
            self.loans.remove(&id.shown());
        }
    }

    /// Something in the room, wherever it is.
    #[must_use]
    pub fn item(&self, id: ItemId) -> Option<&Item> {
        let on_floor = self.floor.get(&id).map(|item| &item.item);
        on_floor.or_else(|| self.walls.get(&id).map(|item| &item.item))
    }

    /// Puts something on the floor. If it stood somewhere else, it does no longer.
    ///
    /// Nobody is busy with it yet, whatever its state says.
    pub fn put(&mut self, mut item: FloorItem) {
        self.changes = self.changes.wrapping_add(1);
        self.take(item.item.id);
        if item.item.definition.kind.forgets_its_state() {
            "0".clone_into(&mut item.item.state);
        }
        for position in item.footprint() {
            let square = self.squares.entry(position).or_default();
            let place = square.partition_point(|&other| other < item.item.id);
            square.insert(place, item.item.id);
        }
        self.note_loan(item.item.id);
        self.floor.insert(item.item.id, item);
    }

    /// Some furniture is not what it was. Gives back whether any of it is on the floor.
    pub(crate) fn redefine(&mut self, changed: &HashMap<i32, Arc<Definition>>) -> bool {
        for wall in self.walls.values_mut() {
            if let Some(to) = changed.get(&wall.item.definition.id) {
                wall.item.redefine(to);
            }
        }
        let is_changed = |item: &&FloorItem| changed.contains_key(&item.item.definition.id);
        let there: Vec<ItemId> = self
            .floor_items()
            .filter(is_changed)
            .map(|it| it.item.id)
            .collect();
        for &id in &there {
            // It may cover other squares.
            let Some(mut item) = self.take(id) else {
                continue;
            };
            if let Some(to) = changed.get(&item.item.definition.id) {
                item.item.redefine(to);
            }
            self.put(item);
        }
        !there.is_empty()
    }

    /// Takes something off the floor.
    pub fn take(&mut self, id: ItemId) -> Option<FloorItem> {
        self.changes = self.changes.wrapping_add(1);
        let item = self.floor.remove(&id)?;
        self.forget_loan(item.item.id);
        for position in item.footprint() {
            if let Some(square) = self.squares.get_mut(&position) {
                square.retain(|&other| other != id);
                if square.is_empty() {
                    self.squares.remove(&position);
                }
            }
        }
        Some(item)
    }

    /// Hangs something on a wall, or somewhere else on it.
    pub fn hang(&mut self, item: WallItem) {
        self.note_loan(item.item.id);
        self.walls.insert(item.item.id, item);
    }

    /// Takes something off a wall.
    pub fn unhang(&mut self, id: ItemId) -> Option<WallItem> {
        let item = self.walls.remove(&id)?;
        self.forget_loan(item.item.id);
        Some(item)
    }

    /// Has something be somebody else's.
    pub(crate) fn hand_over(&mut self, id: ItemId, owner: &super::Owner) {
        if let Some(item) = self.floor.get_mut(&id) {
            item.item.owner.clone_from(owner);
        } else if let Some(item) = self.walls.get_mut(&id) {
            item.item.owner.clone_from(owner);
        }
    }

    /// Changes the state of something.
    pub(crate) fn set_state(&mut self, id: ItemId, state: String) {
        if let Some(item) = self.floor.get_mut(&id) {
            item.item.state = state;
        } else if let Some(item) = self.walls.get_mut(&id) {
            item.item.state = state;
        }
    }

    /// Puts something else in the window of a piece.
    pub(crate) fn set_window(&mut self, id: ItemId, window: Arc<super::window::Window>) {
        if let Some(item) = self.all_mut().find(|item| item.id == id) {
            item.window = Some(window);
        }
    }

    /// What is on a board for the best scores, if this is one.
    pub(crate) fn scores_mut(&mut self, id: ItemId) -> Option<&mut HighScores> {
        let scores = self.floor.get_mut(&id)?.item.scores.as_mut()?;
        Some(Arc::make_mut(scores))
    }

    /// Has a screen show the poster of a video, or of none.
    pub(crate) fn set_video(&mut self, id: ItemId, video: Option<String>) {
        if let Some(item) = self.all_mut().find(|item| item.id == id) {
            item.video = video;
        }
    }

    /// Has a plant say how long it still has.
    pub(crate) fn set_growth(&mut self, id: ItemId, growth: Option<super::item::Growth>) {
        if let Some(item) = self.floor.get_mut(&id) {
            item.item.growth = growth;
        }
    }

    /// Gives something a colour.
    pub(crate) fn set_colour(&mut self, id: ItemId, colour: [u8; 3]) {
        if let Some(item) = self.all_mut().find(|item| item.id == id) {
            item.colour = Some(colour);
        }
    }

    /// Has something on the floor be a copy of another piece, which is like the one it was.
    pub(crate) fn become_another(&mut self, id: ItemId, piece: Arc<Definition>) {
        if let Some(item) = self.floor.get_mut(&id) {
            item.item.definition = piece;
        }
    }

    fn all_mut(&mut self) -> impl Iterator<Item = &mut Item> {
        let floor = self.floor.values_mut().map(|item| &mut item.item);
        floor.chain(self.walls.values_mut().map(|item| &mut item.item))
    }

    /// Lets so many seconds go by for everything that is rented.
    pub(crate) fn count_down(&mut self, seconds: u32) {
        let seconds = i32::try_from(seconds).unwrap_or(i32::MAX);
        for item in self.all_mut().filter(|item| item.rented_for > 0) {
            item.rented_for = item.rented_for.saturating_sub(seconds).max(0);
        }
    }

    /// Whatever is not rented any more, and whose it was.
    pub(crate) fn run_out(&self) -> Vec<(ItemId, i32)> {
        let floor = self.floor.values().map(|item| &item.item);
        let all = floor.chain(self.walls.values().map(|item| &item.item));
        let over = all.filter(|item| item.rented_for == 0);
        over.map(|item| (item.id, item.owner.id)).collect()
    }

    /// Something is rented for so many seconds from now on, or below zero is its owner's for good.
    pub(crate) fn rent(&mut self, id: ItemId, seconds: i32) {
        if let Some(item) = self.all_mut().find(|item| item.id == id) {
            item.rented_for = seconds;
        }
    }

    /// Has a teleporter lead to another, or nowhere.
    pub(crate) fn link(&mut self, id: ItemId, to: Option<ItemId>) {
        if let Some(item) = self.floor.get_mut(&id) {
            item.item.leads_to = to;
        }
    }

    /// The furniture of a group comes to look like this. Says what on the floor does.
    pub(crate) fn dress(&mut self, crest: &Arc<Crest>) -> Vec<ItemId> {
        let is_of_it = |item: &Item| item.crest.as_ref().is_some_and(|c| c.guild == crest.guild);
        for wall in self.walls.values_mut().filter(|wall| is_of_it(&wall.item)) {
            wall.item.crest = Some(Arc::clone(crest));
        }
        let floor = self.floor.values_mut();
        floor
            .filter(|item| is_of_it(&item.item))
            .map(|item| {
                item.item.crest = Some(Arc::clone(crest));
                item.item.id
            })
            .collect()
    }

    /// Has the box of a gift burst open, the door of a teleporter open, or neither.
    pub(crate) fn set_stage(&mut self, id: ItemId, stage: Stage) {
        if let Some(item) = self.floor.get_mut(&id) {
            item.item.stage = stage;
        }
    }

    /// Whether something in the room keeps everybody from rolling dice.
    pub(crate) fn stops_dice(&self) -> bool {
        self.floor_items().any(|item| {
            item.item.definition.kind.nature == Nature::DiceStop && item.item.state == "1"
        })
    }

    /// Whether something in the room is on that decides this.
    pub(crate) fn rules(&self, rule: Rule) -> bool {
        self.floor_items().any(|item| {
            item.item.definition.kind.nature == Nature::Ruling(rule) && item.item.state == "1"
        })
    }

    /// Whether something in the room keeps the pets from strolling about.
    pub(crate) fn keeps_pets(&self) -> bool {
        self.floor_items().any(|item| {
            item.item.definition.kind.nature == Nature::PetStop && item.item.state == "1"
        })
    }

    /// The squares something covers.
    pub fn covered(&self) -> impl Iterator<Item = Position> {
        self.squares.keys().copied()
    }

    /// What is on a square, in the order of its numbers.
    pub fn at(&self, position: Position) -> impl Iterator<Item = &FloorItem> {
        self.squares
            .get(&position)
            .into_iter()
            .flatten()
            .filter_map(|id| self.floor.get(id))
    }

    /// What reaches highest on a square, leaving one piece out of account.
    #[must_use]
    pub fn top(&self, position: Position, except: Option<ItemId>) -> Option<&FloorItem> {
        self.top_of(position, |item| Some(item.item.id) != except)
    }

    /// What reaches highest on a square of all that counts.
    pub(super) fn top_of(
        &self,
        position: Position,
        counts: impl Fn(&FloorItem) -> bool,
    ) -> Option<&FloorItem> {
        highest(self.at(position).filter(|item| counts(item)))
    }

    /// What reaches highest of all that begins below some height.
    pub(super) fn top_below(&self, position: Position, z: f64) -> Option<&FloorItem> {
        self.top_of(position, |item| item.z < z)
    }

    /// Everything that stands on a piece, and on what stands on that, from the bottom up.
    pub(crate) fn pile_on(&self, base: &FloorItem) -> Vec<FloorItem> {
        let mut others: Vec<&FloorItem> = self
            .floor_items()
            .filter(|item| {
                item.item.id != base.item.id
                    && item.z >= base.z
                    && item.item.definition.kind.helper.is_none()
            })
            .collect();
        let mut pile = vec![base];
        loop {
            let (on_it, rest): (Vec<_>, Vec<_>) = others
                .into_iter()
                .partition(|item| pile.iter().any(|lower| stands_on(item, lower)));
            others = rest;
            if on_it.is_empty() {
                break;
            }
            pile.extend(on_it);
        }
        let mut pile: Vec<FloorItem> = pile.into_iter().skip(1).cloned().collect();
        pile.sort_by(|one, other| one.z.total_cmp(&other.z));
        pile
    }

    /// Whether something stands on one of some pieces, or on what does.
    fn is_borne_by(&self, item: &FloorItem, pieces: &BTreeSet<ItemId>) -> bool {
        let is_helper = |item: &FloorItem| item.item.definition.kind.helper.is_some();
        if is_helper(item) {
            return false;
        }
        let mut seen = BTreeSet::from([item.item.id]);
        let mut bearers = vec![item];
        while let Some(upper) = bearers.pop() {
            for lower in upper.footprint().flat_map(|square| self.at(square)) {
                let id = lower.item.id;
                if lower.z > upper.z || !stands_on(upper, lower) || !seen.insert(id) {
                    continue;
                }
                if pieces.contains(&id) {
                    return true;
                }
                if !is_helper(lower) {
                    bearers.push(lower);
                }
            }
        }
        false
    }

    /// The tile a builder has laid on a square to set the height of things, if there is one.
    pub(super) fn helper(&self, position: Position, except: Option<ItemId>) -> Option<&FloorItem> {
        self.at(position)
            .find(|item| item.item.definition.kind.helper.is_some() && Some(item.item.id) != except)
    }

    /// How high something put on a square would stand, leaving one piece out of account, or nothing
    /// where what is there takes nothing on top of it.
    #[must_use]
    pub fn stack_height(&self, tile: &Tile, except: Option<ItemId>) -> Option<f64> {
        self.stack_height_of(tile, |item| Some(item.item.id) != except)
    }

    /// How high a piece would stand if it was put down anew where it is, leaving out of account some that are in the air,
    /// itself among them, and whatever stands on those. Where what is there takes nothing on top of it, it comes to stand
    /// on the highest thing below it that does, or on the floor.
    pub(crate) fn resting_height(
        &self,
        piece: &FloorItem,
        in_the_air: &BTreeSet<ItemId>,
        layout: &Layout,
    ) -> Option<f64> {
        let stays = |other: &FloorItem| {
            !in_the_air.contains(&other.item.id) && !self.is_borne_by(other, in_the_air)
        };
        let may_bear =
            |other: &FloorItem| other.z < piece.z && other.item.definition.allows_stacking;
        let mut highest = f64::NEG_INFINITY;
        for square in piece.footprint() {
            let tile = layout.tile(square)?;
            let height = self.stack_height_of(tile, stays);
            let height =
                height.or_else(|| self.stack_height_of(tile, |it| may_bear(it) && stays(it)))?;
            highest = highest.max(height);
        }
        highest.is_finite().then_some(highest)
    }

    /// How high something put on a square would stand, going by all that counts.
    fn stack_height_of(&self, tile: &Tile, counts: impl Fn(&FloorItem) -> bool) -> Option<f64> {
        let position = tile.position();
        let helped = self
            .at(position)
            .filter(|item| item.item.definition.kind.helper.is_some())
            .filter(|item| counts(item))
            .map(|item| item.z)
            .reduce(f64::max);
        if helped.is_some() {
            return helped;
        }

        let Some(top) = self.top_of(position, &counts) else {
            return Some(f64::from(tile.model_height()));
        };
        if !top.item.definition.allows_stacking {
            return None;
        }
        // What stands on something one can walk under does not raise the floor below it.
        if self.may_pass_under(top) && !top.item.holds_people() {
            let (floor, _) = self.walking_surface(tile, counts);
            if top.z - floor >= HEADROOM {
                return Some(floor);
            }
        }
        Some(if top.item.definition.allows_sitting {
            top.z
        } else {
            top.top()
        })
    }

    /// Works out what a square has become with what is on it now.
    pub fn settle(&self, tile: &mut Tile) {
        match self.stack_height(tile, None) {
            Some(height) => tile.set_stack_height(height),
            None => tile.refuse_stacking(),
        }
        if tile.state() != TileState::Invalid {
            tile.set_state(self.state(tile));
        }
    }

    /// Works out what every square has become that has something on it, and the door.
    pub fn settle_all(&self, layout: &mut Layout) {
        for position in self.covered().chain([layout.door()]) {
            if let Some(tile) = layout.tile_mut(position) {
                self.settle(tile);
            }
        }
    }

    fn state(&self, tile: &Tile) -> TileState {
        let position = tile.position();
        if self.fence(position).is_some() {
            return TileState::Blocked;
        }
        if self
            .at(position)
            .any(|item| item.item.definition.allows_lying)
        {
            return TileState::Lay;
        }
        let Some(top) = self.top(position, None) else {
            return TileState::Open;
        };
        let carries_people = self.at(position).any(|item| {
            let helper = item.item.definition.kind.helper;
            helper.is_some_and(Helper::carries_people)
        });
        if carries_people {
            return TileState::Open;
        }
        if top.item.definition.allows_sitting {
            return TileState::Sit;
        }
        if top.item.is_walkable() {
            return TileState::Open;
        }
        let is_passable =
            self.may_pass_under(top) && top.z - self.walking_surface(tile, |_| true).0 >= HEADROOM;
        if is_passable {
            TileState::Open
        } else {
            TileState::Blocked
        }
    }

    /// The fence on a square, if there is one.
    pub(crate) fn fence(&self, position: Position) -> Option<Fence> {
        let mut items = self.at(position);
        let fence = items.find(|item| item.item.definition.kind.nature == Nature::Fence)?;
        let corner = fence.position;
        Some(Fence {
            item: fence.item.id,
            is_bar: match fence.rotation {
                Direction::East => position.x == corner.x + 1,
                Direction::South => position.y == corner.y + 1,
                _ => false,
            },
        })
    }

    /// Whether people may walk under something that is high enough.
    fn may_pass_under(&self, item: &FloorItem) -> bool {
        self.allows_underpass || item.item.allows_underpass
    }

    /// The highest thing on a square of all that counts that people can be on, and how high its top is; the floor,
    /// where there is none above it.
    fn walking_surface(
        &self,
        tile: &Tile,
        counts: impl Fn(&FloorItem) -> bool,
    ) -> (f64, Option<&FloorItem>) {
        self.at(tile.position())
            .filter(|item| counts(item) && item.item.holds_people())
            .fold(
                (f64::from(tile.model_height()), None),
                |(height, below), item| {
                    if item.top() > height {
                        (item.top(), Some(item))
                    } else {
                        (height, below)
                    }
                },
            )
    }

    /// What a square offers somebody who steps on it.
    #[must_use]
    pub fn surface(&self, tile: &Tile) -> Surface {
        let position = tile.position();
        let floor = f64::from(tile.model_height());
        let Some(top) = self.top(position, None) else {
            return Surface::bare(floor);
        };

        let stands_highest = self
            .at(position)
            .reduce(|best, item| if item.z > best.z { item } else { best });
        let cover = if stands_highest.is_some_and(|item| item.item.definition.allows_lying) {
            Cover::Bed
        } else if top.item.definition.allows_sitting {
            Cover::Seat
        } else {
            Cover::Other
        };

        let mut under_foot = Some(top);
        if self.may_pass_under(top) && !top.item.holds_people() {
            let (height, item) = self.walking_surface(tile, |_| true);
            if top.z - height >= HEADROOM {
                under_foot = item;
            }
        }
        let height = under_foot.map_or(floor, |item| {
            if item.item.definition.allows_sitting || item.item.definition.allows_lying {
                item.z
            } else {
                item.top()
            }
        });
        let carried = self.at(position).find(|item| {
            let helper = item.item.definition.kind.helper;
            helper.is_some_and(Helper::carries_people)
        });

        Surface {
            cover,
            foot: under_foot.map(|item| item.z),
            height: carried.map_or(height, |item| item.z),
        }
    }

    /// What there is to sit on for somebody standing on a square.
    #[must_use]
    pub fn seat(&self, tile: &Tile) -> Seat {
        let seats = self
            .at(tile.position())
            .filter(|item| item.item.definition.allows_sitting);
        match highest(seats) {
            None => Seat::None,
            Some(seat) if tile.state() == TileState::Sit => Seat::Free(rest(seat, tile.position())),
            Some(_) => Seat::OutOfReach,
        }
    }

    /// The seat on top of everything on a square, if there is one.
    pub(crate) fn seat_on_top(&self, position: Position) -> Option<Rest> {
        self.top(position, None)
            .filter(|top| top.item.definition.allows_sitting)
            .map(|seat| rest(seat, position))
    }

    /// Where somebody who comes to a bed on some square lies down in it, if the bed is on top.
    ///
    /// That is at its head, in the lane the square is in. If `is_taken` says somebody else is there,
    /// it is the nearest lane where nobody is, and nothing if there is none.
    #[must_use]
    pub fn free_pillow(
        &self,
        position: Position,
        is_taken: impl Fn(Position) -> bool,
    ) -> Option<Option<Rest>> {
        let bed = self.bed_at(position)?;
        let wanted = pillow(bed, position);
        let is_free = |pillow: Position| self.is_bed(pillow) && !is_taken(pillow);
        if is_free(wanted) {
            return Some(Some(lying(bed, wanted)));
        }

        let nearest = (0..bed.item.definition.width.max(1))
            .map(|lane| lane_of(bed, lane))
            .filter(|&pillow| pillow != wanted && is_free(pillow))
            .min_by_key(|pillow| pillow.x.abs_diff(wanted.x) + pillow.y.abs_diff(wanted.y));
        Some(nearest.map(|pillow| lying(bed, pillow)))
    }

    /// Where somebody standing on a square lies down, if there is a bed on top of what is there. If
    /// every lane is taken they share the one they are in.
    #[must_use]
    pub fn bed(&self, position: Position, is_taken: impl Fn(Position) -> bool) -> Option<Rest> {
        let free = self.free_pillow(position, is_taken)?;
        free.or_else(|| {
            self.bed_at(position)
                .map(|bed| lying(bed, pillow(bed, position)))
        })
    }

    fn bed_at(&self, position: Position) -> Option<&FloorItem> {
        self.top(position, None)
            .filter(|top| top.item.definition.allows_lying)
    }

    /// Whether one could lie on a square: what stands highest there is a bed, or nothing is there.
    pub(crate) fn is_bed(&self, position: Position) -> bool {
        self.at(position)
            .reduce(|best, item| if item.z > best.z { item } else { best })
            .is_none_or(|item| item.item.definition.allows_lying)
    }
}

/// Whichever reaches highest, and the last of those that reach equally high.
fn highest<'a>(items: impl Iterator<Item = &'a FloorItem>) -> Option<&'a FloorItem> {
    items.reduce(|best, item| if best.top() > item.top() { best } else { item })
}

/// Whether a piece stands right on top of another.
fn stands_on(upper: &FloorItem, lower: &FloorItem) -> bool {
    // How far apart the two may be.
    const GAP: f64 = 0.01;
    (upper.z - lower.top()).abs() <= GAP
        && upper
            .footprint()
            .any(|square| lower.footprint().any(|other| other == square))
}

/// Whether a bed's lanes lie side by side from left to right.
const fn lies_lengthwise(bed: &FloorItem) -> bool {
    matches!(bed.rotation.rotation(), 0 | 4)
}

/// The head of the lane of a bed that a square is in.
const fn pillow(bed: &FloorItem, position: Position) -> Position {
    if lies_lengthwise(bed) {
        Position::new(position.x, bed.position.y)
    } else {
        Position::new(bed.position.x, position.y)
    }
}

/// The head of one of a bed's lanes.
const fn lane_of(bed: &FloorItem, lane: u16) -> Position {
    if lies_lengthwise(bed) {
        Position::new(bed.position.x.saturating_add(lane), bed.position.y)
    } else {
        Position::new(bed.position.x, bed.position.y.saturating_add(lane))
    }
}

fn rest(seat: &FloorItem, position: Position) -> Rest {
    Rest {
        position,
        z: seat.z,
        height: seat.item.height(),
        facing: seat.rotation,
    }
}

/// Lying in a bed, one faces one of only two ways: the client draws the other two the same.
fn lying(bed: &FloorItem, pillow: Position) -> Rest {
    Rest {
        facing: Direction::from_rotation(i32::from(bed.rotation.rotation() % 4)),
        ..rest(bed, pillow)
    }
}
