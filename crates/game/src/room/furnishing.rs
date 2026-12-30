//! Putting furniture in a room, moving it about, using it and taking it out again.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use octane_protocol::{Packet, WriteError};
use tracing::error;

use super::adorning::Objection;
use super::command::{Placement, Purpose};
use super::curios::LOADED;
use super::goal::Goal;
use super::intent::Act;
use super::ledger::Entry;
use super::letting::VACANT;
use super::neighbours::{DRY, floats};
use super::pet::{PetEntry, is_filled};
use super::promising::renewed;
use super::rights::Rights;
use super::visitor::{Client, VisitId};
use super::wired::{Cause, DARK, Event, Who, is_box};
use super::{Room, packet as room_packet};
use crate::floor::{Direction, Position, Tile, TileState};
use crate::furniture::details::{Details, Values};
use crate::furniture::placing::{Refusal, Site};
use crate::furniture::wired::Action;
use crate::furniture::{
    Conduct, Definition, FloorItem, Football, Item, ItemId, Nature, Owner, Shown, Stage,
    Teleporter, Totem, WallItem, WallPlace, packet,
};
use crate::walking::{Occupied, Status};

/// What every poster is called. Its state is which one it is, and using it would make it another.
const POSTER: &str = "poster";

/// A dice that is taken out of a room has none of its sides up.
fn put_at_rest(item: &mut Item) {
    let kind = item.definition.kind;
    if kind.conduct == Conduct::Roll
        || matches!(kind.nature, Nature::Cannon | Nature::Jukebox)
        || kind.shown == Shown::Details(Details::Plant)
    {
        "0".clone_into(&mut item.state);
    }
    if kind.nature == Nature::Space {
        VACANT.clone_into(&mut item.state);
    }
    if let Some(board) = &mut item.scores {
        Arc::make_mut(board).go_blank();
    }
}

/// The way something comes to face that somebody puts down facing some way.
pub(super) fn put_down(item: &Item, rotation: Direction) -> Direction {
    let facings = item.definition.drawing.facings();
    facings.map_or(rotation, |facings| facings.placed(rotation))
}

/// As what somebody takes something out of a room.
enum Taker {
    /// It is theirs.
    Owner,
    /// It becomes theirs.
    NewOwner(Owner),
    /// It is somebody else's, and goes back to them.
    Other,
}

impl<C: Client> Room<C> {
    /// Puts something new in the room, or gives it back.
    pub(super) fn place(&mut self, visit: VisitId, item: &Item, at: Placement) {
        let placed = match (self.visitor(visit), at) {
            (None, _) => Err(None),
            (Some(_), Placement::Floor(position, _))
                if self.ground.layout.tile(position).is_none() =>
            {
                self.object(visit, Objection::NoSuchSquare(item.id, position));
                Err(None)
            }
            (Some(_), Placement::Floor(position, rotation)) => self
                .place_on_floor(visit, item, position, rotation)
                .map_err(Some),
            (Some(_), Placement::Wall(place)) => {
                self.place_on_wall(visit, item, place).map_err(Some)
            }
        };
        if let Err(why) = placed {
            // They may try again as soon as they are told, and have to have it back by then.
            self.ledger.enter(Entry::Refused(visit, item.id));
            if let Some(why) = why {
                self.refuse(visit, why);
            }
        } else {
            self.strive(
                visit,
                if item.id.is_on_loan() {
                    Goal::PlaceBuildersFurniture
                } else {
                    Goal::PlaceFurniture
                },
            );
        }
    }

    fn place_on_floor(
        &mut self,
        visit: VisitId,
        item: &Item,
        position: Position,
        rotation: Direction,
    ) -> Result<(), Refusal> {
        let placed = self.put_by_hand(visit, item, position, rotation)?;
        let has_settings = is_box(&placed.item) || placed.item.chest.is_some();
        if has_settings && !placed.item.id.is_on_loan() {
            self.offer_box(visit, placed.item.id);
        }
        self.count_furniture(&placed.item);
        Ok(())
    }

    /// Puts something new on the floor as far as somebody may and it fits there, and gives it back as it stands there.
    pub(super) fn put_by_hand(
        &mut self,
        visit: VisitId,
        item: &Item,
        position: Position,
        rotation: Direction,
    ) -> Result<FloorItem, Refusal> {
        self.check_total()?;
        self.check_keys(item)?;
        self.check_jukebox(item)?;
        let rotation = put_down(item, rotation);
        self.check_build(visit, item, None, (position, rotation))?;
        let z = self
            .site(&self.others(visit))
            .place(item, position, rotation)?;
        let z = self.built_at(visit, &Placement::Floor(position, rotation), z);

        let mut item = item.clone();
        // It is up to whoever puts it down again whether people may walk under it.
        item.allows_underpass = self.tools_of(visit).allows_underpass;
        Ok(self.put_new(item, (position, rotation, z), |placed| {
            Entry::Placed(visit, placed.into())
        }))
    }

    /// Puts something new on the floor where there is a place for it, for everybody to see, and enters that in the
    /// ledger. Gives it back as it stands there.
    pub(super) fn put_new(
        &mut self,
        mut item: Item,
        (position, rotation, z): (Position, Direction, f64),
        entry: impl FnOnce(&FloorItem) -> Entry,
    ) -> FloorItem {
        item.stage = Stage::Untouched;
        if is_box(&item) {
            DARK.clone_into(&mut item.state);
        }
        if item.definition.kind.nature == Nature::Shuffled {
            item.state.clear();
        }
        if item.definition.kind.conduct == Conduct::Explode {
            LOADED.clone_into(&mut item.state);
        }
        self.set_up(&mut item);
        let placed = FloorItem {
            item,
            position,
            rotation,
            z,
        };
        let squares: Vec<Position> = placed.footprint().collect();
        self.ground.arrangement.put(placed.clone());

        self.wire(placed.item.id, None);
        self.plug_in(placed.item.id);
        self.plant(placed.item.id);
        self.stir(&placed.item);
        // Water is in another state now for what is around it.
        let there = self.ground.arrangement.floor_item(placed.item.id);
        let placed = there.cloned().unwrap_or(placed);

        self.tell_heights(&squares);
        self.chest_put_down(placed.item.id);
        self.tell(packet::floor_item_added(&placed));
        if !placed.item.id.is_double() {
            self.restoring.note((&placed).into());
        }
        self.ledger.enter(entry(&placed));
        self.settle_people(&squares);
        let placed = self.as_it_is(placed);
        self.heed(&placed.item);
        self.rollers.rest(placed.item.id);
        if placed.item.definition.kind.conduct == Conduct::SetPace {
            self.light_dial();
        }
        self.note_placed(placed.item.id);
        placed
    }

    fn place_on_wall(
        &mut self,
        visit: VisitId,
        item: &Item,
        place: WallPlace,
    ) -> Result<(), Refusal> {
        self.check_rights(visit)?;
        self.check_total()?;
        if self.ground.arrangement.wall_items().len() >= self.settings.furniture.walls {
            return Err(Refusal::RoomFull);
        }
        let is_dimmer = item.definition.kind.nature == Nature::Dimmer;
        if is_dimmer && self.has_dimmer() {
            return Err(Refusal::SecondDimmer);
        }

        let mut item = item.clone();
        item.stage = Stage::Untouched;
        let placed = WallItem { item, place };
        self.tell(packet::wall_item_added(&placed));
        self.restoring.note((&placed).into());
        self.ledger.enter(Entry::Placed(visit, (&placed).into()));
        let id = placed.item.id;
        self.ground.arrangement.hang(placed);
        if is_dimmer {
            self.light_anew(id);
        }
        if let Some(hung) = self.ground.arrangement.wall_item(id) {
            self.count_furniture(&hung.item);
        }
        Ok(())
    }

    /// Moves something on the floor, or turns it.
    pub(super) fn move_item(
        &mut self,
        visit: VisitId,
        id: ItemId,
        position: Position,
        rotation: Direction,
    ) {
        self.free_fixture(id);
        let Some(moving) = self.ground.arrangement.floor_item(id).cloned() else {
            return;
        };
        let rotation = put_down(&moving.item, rotation);
        // The client has moved it already. Whoever may not is told, and where it still is.
        let moved = if self.ground.layout.holds(position) {
            let from = Some(&moving);
            let checked = self.check_build(visit, &moving.item, from, (position, rotation));
            checked.and_then(|()| {
                self.site(&self.others(visit))
                    .shift(&moving, position, rotation)
            })
        } else {
            self.tell_one(visit, packet::floor_item_changed(&moving));
            return;
        };
        let mut moved = match moved {
            Ok(moved) => moved,
            Err(why) => {
                self.refuse(visit, why);
                self.tell_one(visit, packet::floor_item_changed(&moving));
                return;
            }
        };

        moved.item.allows_underpass |= self.tools_of(visit).allows_underpass;

        let mut squares: Vec<Position> = moving.footprint().chain(moved.footprint()).collect();
        squares.sort_unstable();
        squares.dedup();
        self.ground.arrangement.put(moved.clone());
        self.stir(&moved.item);
        self.stack_totem(&moved, moving.position);
        if let Some(there) = self.ground.arrangement.floor_item(id) {
            moved = there.clone();
        }
        self.ledger.enter(Entry::Changed((&moved).into()));

        self.notice_moved_away(&moving, position);
        let moved = self.as_it_is(moved);
        self.close_passage(id);
        self.tell(packet::floor_item_changed(&moved));
        self.tell_heights(&squares);
        self.settle_people(&squares);
        let moved = self.as_it_is(moved);
        self.moved_from_under(&moving, &moved);
        self.close_area(&moving);
        self.rollers.rest(id);
        if moving.position != position {
            self.strive(visit, Goal::MoveFurniture);
        }
        if moving.rotation != rotation {
            self.strive(visit, Goal::RotateFurniture);
        }
    }

    /// Hangs something on a wall somewhere else.
    pub(super) fn move_wall_item(&mut self, visit: VisitId, id: ItemId, place: WallPlace) {
        if let Err(why) = self.check_rights(visit) {
            self.refuse(visit, why);
            return;
        }
        let Some(mut item) = self.ground.arrangement.wall_item(id).cloned() else {
            return;
        };
        let has_moved = item.place != place;
        item.place = place;
        self.tell(packet::wall_item_changed(&item));
        self.ledger.enter(Entry::Changed((&item).into()));
        self.ground.arrangement.hang(item);
        if has_moved {
            self.strive(visit, Goal::MoveFurniture);
        }
    }

    /// The same as [`pick_up`](Self::pick_up), but if it is a box that remembers what is in it for good, their client
    /// first asks whether they want to lose that.
    pub(super) fn try_pick_up(&mut self, visit: VisitId, id: ItemId) {
        let keeps_values = self.wired.keeps_values(id);
        if keeps_values && !id.is_passing() && self.taker(visit, id).is_some() {
            let is_on_wall = self.ground.arrangement.wall_item(id).is_some();
            self.tell_one(visit, packet::values_would_be_lost(id, is_on_wall));
            return;
        }
        self.pick_up(visit, id);
    }

    /// Takes something out of the room, for its owner.
    ///
    /// People take what is their own, wherever it is. Whoever has a say over others may take out what is theirs too,
    /// but only the owner of the room what is the owner's. To whom every room is, it becomes theirs.
    pub(super) fn pick_up(&mut self, visit: VisitId, id: ItemId) {
        if id.is_passing() {
            if self.may_dissolve(visit, id) && !self.is_going(id) {
                self.do_away_with(id);
            }
            return;
        }
        let Some(taker) = self.taker(visit, id) else {
            return;
        };
        let is_withered = self.is_withered(id);
        if let Taker::NewOwner(owner) = &taker {
            self.ground.arrangement.hand_over(id, owner);
        }
        if let Some(item) = self.take_out(id) {
            // What is on loan goes back to nobody.
            self.ledger.enter(if is_withered || item.id.is_on_loan() {
                Entry::Discarded(item.id)
            } else if matches!(taker, Taker::NewOwner(_)) {
                Entry::Cleared(vec![item])
            } else {
                Entry::PickedUp(visit, Box::new(item))
            });
        }
    }

    /// Takes several things out as [`pick_up`](Self::pick_up) does. A box that remembers what is in it for good
    /// stays, as nobody can be asked first whether that is to be lost.
    pub(super) fn pick_up_many(&mut self, visit: VisitId, items: &[ItemId]) {
        for &id in items {
            if !self.wired.keeps_values(id) {
                self.pick_up(visit, id);
            }
        }
    }

    /// As what somebody would take something out of the room, if they may.
    fn taker(&self, visit: VisitId, id: ItemId) -> Option<Taker> {
        let visitor = self.visitor(visit)?;
        let arrangement = &self.ground.arrangement;
        let item = arrangement.item(id)?;
        let is_note =
            arrangement.wall_item(id).is_some() && item.definition.kind.nature == Nature::Note;
        if is_note || self.is_going(id) {
            return None;
        }
        let user = visitor.profile.id;
        if item.owner.id == user {
            return Some(Taker::Owner);
        }
        let has_a_say = visitor.keys.has_rights
            || !matches!(visitor.rights, Rights::None | Rights::GroupMember);
        if !has_a_say {
            return None;
        }
        if visitor.keys.owns_any_room {
            return Some(Taker::NewOwner(Owner {
                id: user,
                name: visitor.profile.name.as_str().into(),
            }));
        }
        let landlord = self.settings.owner.id;
        (user == landlord || item.owner.id != landlord).then_some(Taker::Other)
    }

    /// Takes out what somebody gives up, if it is theirs and will do.
    pub(super) fn give_up(&mut self, visit: VisitId, id: ItemId, purpose: Purpose) {
        let Some(user) = self.visitor(visit).map(|visitor| visitor.profile.id) else {
            return;
        };
        let arrangement = &self.ground.arrangement;
        let item = arrangement
            .floor_item(id)
            .map(|item| &item.item)
            .or_else(|| arrangement.wall_item(id).map(|item| &item.item));
        let will_do = item.is_some_and(|item| item.owner.id == user && purpose.takes(item));
        if will_do
            && !self.is_going(id)
            && let Some(item) = self.take_out(id)
        {
            self.ledger.enter(Entry::GivenUp(visit, Box::new(item)));
        }
    }

    /// Takes something out of the room, for everybody to see.
    pub(super) fn take_out(&mut self, id: ItemId) -> Option<Item> {
        let mut item = self.remove(id, packet::floor_item_removed)?;
        if let Some(state) = renewed(&item) {
            item.state = state;
        }
        Some(item)
    }

    /// Takes something out of the room that goes to nobody.
    pub(super) fn do_away_with(&mut self, id: ItemId) -> Option<Item> {
        self.remove(id, packet::box_removed)
    }

    pub(super) fn remove(
        &mut self,
        id: ItemId,
        news: fn(&FloorItem) -> Result<Packet, WriteError>,
    ) -> Option<Item> {
        self.free_fixture(id);
        self.unplug(id);
        self.switch_off(id);
        self.uproot(id);
        self.drop_variables(id);
        self.unwire(id);
        self.rollers.forget(id);
        self.cracked.retain(|cracked| cracked.item != id);
        self.spending.retain(|&other| other != id);
        self.stop_work(id);
        self.take_fence_down(id);
        self.take_out_of_play(id);
        self.doubles.forget(id);
        if let Some(mut taken) = self.ground.arrangement.take(id) {
            self.end_games_without(&taken.item);
            self.stir(&taken.item);
            if floats(&taken.item) {
                DRY.clone_into(&mut taken.item.state);
            }
            self.see_gone(&taken, news(&taken));
            self.miss(&taken);
            put_at_rest(&mut taken.item);
            return Some(taken.item);
        }
        let taken = self.ground.arrangement.unhang(id)?;
        self.tell(packet::wall_item_removed(&taken));
        Some(taken.item)
    }

    /// Has everybody see that something is gone from the floor.
    pub(super) fn see_gone(&mut self, taken: &FloorItem, news: Result<Packet, WriteError>) {
        let squares: Vec<Position> = taken.footprint().collect();
        self.taken_from_under(taken);
        self.tell(news);
        self.tell_heights(&squares);
        self.settle_people(&squares);
    }

    /// Clears the room of everything but what is on loan, if it is theirs, and otherwise of what is.
    pub(super) fn pick_all(&mut self, visit: VisitId) {
        let Some(visitor) = self.visitor(visit) else {
            return;
        };
        let (user, is_theirs) = (visitor.profile.id, visitor.rights == Rights::Owner);
        self.clear(0, |item| {
            if is_theirs {
                !item.id.is_on_loan()
            } else {
                item.owner.id == user
            }
        });
    }

    /// Clears the room of what belongs to others, if they may.
    pub(super) fn eject_all(&mut self, visit: VisitId) {
        if let Some(visitor) = self.visitor(visit)
            && visitor.rights >= Rights::GroupAdmin
        {
            let user = visitor.profile.id;
            self.clear(0, |item| item.owner.id != user);
        }
    }

    /// Clears the room, whoever owns what is in it.
    pub(super) fn return_all(&mut self) {
        self.clear(0, |_| true);
    }

    /// Clears the room of what belongs to somebody.
    pub(super) fn return_to(&mut self, user: i32) {
        self.clear(0, |item| item.owner.id == user);
    }

    /// Takes everything out that `whether` is true of, but for the notes on the walls and gifts that burst. It goes back
    /// to its owners, one after the other. The clients are told that it is this user who took it, or with 0 nobody.
    pub(super) fn clear(&mut self, picker: i32, whether: impl Fn(&Item) -> bool) {
        let arrangement = &self.ground.arrangement;
        let floor = arrangement.floor_items().map(|item| &item.item);
        let walls = arrangement.wall_items().map(|item| &item.item);
        let mut leaving: BTreeMap<i32, Vec<ItemId>> = BTreeMap::new();
        for item in floor.chain(walls) {
            let stays = item.definition.kind.nature == Nature::Note
                || self.is_opening(item.id)
                || self.is_being_emptied(item.id)
                || self.is_being_used_up(item.id);
            if !stays && whether(item) {
                leaving.entry(item.owner.id).or_default().push(item.id);
            }
        }

        self.take_lots(leaving.into_values(), picker);
    }

    /// Takes furniture out in lots. Each belongs to one owner, and goes back to them. The clients are told that it is
    /// `picker` who took it, or with 0 nobody.
    pub(super) fn take_lots(&mut self, lots: impl IntoIterator<Item = Vec<ItemId>>, picker: i32) {
        let (mut squares, mut missed) = (Vec::new(), Vec::new());
        for items in lots {
            let (mut from_floor, mut from_walls, mut taken) = (Vec::new(), Vec::new(), Vec::new());
            for id in items {
                self.free_fixture(id);
                self.drop_variables(id);
                self.unplug(id);
                self.switch_off(id);
                let is_withered = self.is_withered(id);
                self.uproot(id);
                self.unwire(id);
                self.rollers.forget(id);
                self.cracked.retain(|cracked| cracked.item != id);
                self.stop_work(id);
                self.take_out_of_play(id);
                self.doubles.forget(id);
                if let Some(mut item) = self.ground.arrangement.take(id) {
                    self.end_games_without(&item.item);
                    squares.extend(item.footprint());
                    self.taken_from_under(&item);
                    missed.push(item.clone());
                    put_at_rest(&mut item.item);
                    from_floor.push(id);
                    if is_withered || id.is_on_loan() {
                        self.ledger.enter(Entry::Discarded(id));
                    } else {
                        taken.push(item.item);
                    }
                } else if let Some(item) = self.ground.arrangement.unhang(id) {
                    from_walls.push(id);
                    if id.is_on_loan() {
                        self.ledger.enter(Entry::Discarded(id));
                    } else {
                        taken.push(item.item);
                    }
                }
            }
            if !from_floor.is_empty() {
                self.tell(packet::floor_items_removed(&from_floor, picker));
            }
            if !from_walls.is_empty() {
                self.tell(packet::wall_items_removed(&from_walls, picker));
            }
            if !taken.is_empty() {
                self.ledger.enter(Entry::Cleared(taken));
            }
        }

        squares.sort_unstable();
        squares.dedup();
        self.tell_heights(&squares);
        self.settle_people(&squares);
        for item in missed {
            self.miss(&item);
        }
    }

    /// Something that is gone from the floor decides nothing any more.
    fn miss(&mut self, gone: &FloorItem) {
        let is_on = gone.item.state == "1";
        let is_rule = matches!(gone.item.definition.kind.nature, Nature::Ruling(_));
        let is_area =
            gone.item.definition.kind.shown == Shown::Details(Details::Values(Values::HiddenArea));
        let is_hiding = is_area && Values::HiddenArea.read(&gone.item.state).number("state") == 1;
        if (is_rule && is_on) || is_hiding {
            self.heed(&gone.item);
        }
        self.close_area(gone);
        self.clear_space(gone);
        if let Some(chest) = &gone.item.chest {
            self.chest_taken(chest);
        }
    }

    /// Somebody uses something, and says which of the things it does.
    pub(super) fn use_at(&mut self, visit: VisitId, id: ItemId, place: i32) {
        let before = self.condition_of(id);
        self.use_there(visit, id, place);
        if before.is_some() && self.condition_of(id) != before {
            self.strive(visit, Goal::UseFurniture);
        }
    }

    fn use_there(&mut self, visit: VisitId, id: ItemId, place: i32) {
        let item = self.ground.arrangement.item(id);
        match item.map(|item| item.definition.kind.nature) {
            Some(Nature::Jukebox) => self.use_jukebox(visit, id, place),
            Some(Nature::Clock(_)) => self.use_clock(visit, id, place),
            Some(Nature::Football(Football::Board(_))) => self.use_board(visit, id, place),
            _ => self.use_item(visit, id),
        }
    }

    /// Uses something: a lamp goes on, a gate opens.
    ///
    /// Anybody may fill a bowl of water, and walks up to it to do so.
    pub(super) fn use_item(&mut self, visit: VisitId, id: ItemId) {
        let bowl = self.ground.arrangement.floor_item(id);
        if let Some(bowl) = bowl.filter(|b| b.item.definition.kind.conduct == Conduct::Fill) {
            self.approach(visit, bowl.position, Act::Fill(id));
            return;
        }
        if self.offer_parcel(visit, id) {
            return;
        }
        let used = self.ground.arrangement.floor_item(id);
        if used.is_some_and(|used| used.item.definition.kind.nature == Nature::Seed) {
            self.ledger.enter(Entry::Pet(PetEntry::Planted(visit, id)));
            return;
        }
        if used.is_some_and(|used| is_box(&used.item)) {
            self.touch_box(visit, id);
            return;
        }
        if used.is_some_and(|used| used.item.definition.kind.nature == Nature::Link) {
            self.touch_link(visit, id);
            return;
        }
        if used.is_some_and(|used| used.item.chest.is_some()) {
            return self.touch_chest(visit, id);
        }
        if used.is_some_and(|used| matches!(used.item.definition.kind.nature, Nature::Window(_))) {
            return self.touch_window(visit, id);
        }
        let used = self.ground.arrangement.item(id);
        if used.is_some_and(|used| used.definition.kind.nature == Nature::StickyPole) {
            self.ledger.enter(Entry::TouchedPole(visit));
        }
        if used.is_some_and(|used| used.definition.kind.nature == Nature::RoomMaker) {
            self.tell_one(visit, room_packet::room_maker());
        }
        if self.use_adorned(visit, id) || self.use_curio(visit, id) {
            return;
        }
        let conduct = self.ground.arrangement.item(id);
        let conduct = conduct.map(|item| item.definition.kind.conduct);
        if let Some(which) = self.teleporter_of(id) {
            // There is nothing to do with an arrow but to walk onto it.
            if which != Teleporter::Linker {
                self.board(visit, id);
                return;
            }
        }
        match conduct {
            Some(Conduct::Vend(..)) => return self.vend(visit, id),
            Some(Conduct::LetThrough) => return self.pass_through(visit, id),
            Some(Conduct::Serve(_)) => return self.ask_for(visit, id),
            Some(Conduct::Crack(_)) => {
                let used = self.ground.arrangement.item(id);
                if used.is_some_and(|used| used.definition.states > 1) {
                    self.notice_change(visit, id);
                }
                return self.crack(visit, id);
            }
            Some(Conduct::Press) => return self.press_switch(visit, id),
            Some(Conduct::Show) => {
                if self.check_rights(visit).is_ok() {
                    self.use_high_scores(visit, id);
                }
                return;
            }
            Some(Conduct::Explode) => return self.launch(visit, id),
            Some(Conduct::SwitchForTheClub) if !self.is_in_club(visit) => {
                return self.tell_one(visit, room_packet::gate_is_for_the_club());
            }
            _ => {}
        }
        // What only those with rights open or lift, whoever rents where it is does not either.
        let takes_rights = matches!(conduct, Some(Conduct::Gate | Conduct::Lift));
        let has_rights =
            self.check_rights(visit).is_ok() || (!takes_rights && self.is_in_space_of(visit, id));
        if has_rights && let Some(used) = self.ground.arrangement.floor_item(id).cloned() {
            self.use_floor_item(visit, used);
        }
        self.hit(visit, id);
        self.throw_at(visit, id);
        if conduct == Some(Conduct::PressFromAfar) {
            self.press_from_afar(visit, id);
        }
        if !has_rights || self.ground.arrangement.floor_item(id).is_some() {
            return;
        }
        if conduct == Some(Conduct::Spin) {
            self.spin(visit, id);
            self.show_anew(id);
        } else {
            self.use_wall_item(visit, id);
        }
    }

    fn use_wall_item(&mut self, visit: VisitId, id: ItemId) {
        let used = self.ground.arrangement.wall_item(id).cloned();
        let Some(mut used) = used.filter(|used| {
            used.item.definition.kind.conduct == Conduct::Switch
                && !used.item.definition.name.eq_ignore_ascii_case(POSTER)
        }) else {
            return;
        };
        if used.item.definition.states > 0 {
            used.item.advance(used.item.definition.states);
            self.tell(packet::item_state(id, &used.item.state));
        }
        self.tell(packet::wall_item_changed(&used));
        self.ledger.enter(Entry::Changed((&used).into()));
        let has_states = used.item.definition.states > 1;
        self.ground.arrangement.hang(used);
        if has_states {
            self.notice_change(visit, id);
        }
    }

    /// Somebody presses a switch. If they are not beside it, they walk there first.
    pub(super) fn press_switch(&mut self, visit: VisitId, id: ItemId) {
        let Some(switch) = self.ground.arrangement.floor_item(id).cloned() else {
            return;
        };
        if self.is_near(visit, id) {
            self.use_floor_item(visit, switch);
        } else {
            self.approach(visit, switch.position, Act::Press(id));
        }
    }

    /// Puts something in its next state for anybody. Wired does not hear of it.
    fn press_from_afar(&mut self, visit: VisitId, id: ItemId) {
        let Some(mut pressed) = self.ground.arrangement.floor_item(id).cloned() else {
            return;
        };
        let states = pressed.item.definition.states;
        if self.visitor(visit).is_some() && states > 0 {
            pressed.item.advance(states);
            self.ground.arrangement.set_state(id, pressed.item.state);
            self.save(id);
            self.show_state(id);
        }
    }

    /// Whether somebody wears what something asks for that goes no further than its last state.
    fn is_in_costume(&self, visit: VisitId, item: &Item) -> bool {
        let state = item.state.parse::<i32>().unwrap_or(0);
        state < item.definition.states.saturating_sub(1)
            && self.visitor(visit).is_some_and(|visitor| {
                let asked = item.definition.service.effect_on(visitor.profile.gender);
                visitor.bearing.effect() == asked
            })
    }

    /// Somebody clicks something. It is up to wired whether anything comes of it.
    pub(super) fn click(&mut self, visit: VisitId, id: ItemId) {
        let item = self.ground.arrangement.item(id);
        let nature = item.map(|item| item.definition.kind.nature);
        if nature.is_some() {
            self.happen(Event::new(Cause::Clicked, Some(Who::Visitor(visit))).with(id));
        }
        if nature == Some(Nature::ClickTile) {
            self.happen(Event::new(Cause::ClickedTile, Some(Who::Visitor(visit))).with(id));
        }
        self.water(visit, id);
        if self.has_menu(false) {
            self.show_menu_of(visit, id);
        }
    }

    /// Lets wired know that somebody has changed the state of something.
    pub(super) fn notice_change(&mut self, visit: VisitId, id: ItemId) {
        for cause in [Cause::Toggled, Cause::Changed] {
            self.happen(Event::new(cause, Some(Who::Visitor(visit))).with(id));
        }
    }

    /// Lets wired know that somebody uses something that has states, whether or not that changes any.
    pub(super) fn notice_use(&mut self, visit: VisitId, id: ItemId) {
        let item = self.ground.arrangement.item(id);
        if item.is_some_and(|item| item.definition.states > 1) {
            self.notice_change(visit, id);
        }
    }

    pub(super) fn use_floor_item(&mut self, visit: VisitId, used: FloorItem) {
        let id = used.item.id;
        let is_antenna = used.item.definition.kind.nature == Nature::Antenna;
        self.put_to_use(visit, used);
        if is_antenna {
            self.touch_antenna(visit, id);
        }
    }

    fn put_to_use(&mut self, visit: VisitId, mut used: FloorItem) {
        let squares: Vec<Position> = used.footprint().collect();
        let conduct = used.item.definition.kind.conduct;
        let states = match conduct {
            Conduct::Feed if !is_filled(&used) => return,
            Conduct::PressInCostume if !self.is_in_costume(visit, &used.item) => return,
            Conduct::Idle
            | Conduct::Fill
            | Conduct::Roll
            | Conduct::Spin
            | Conduct::Vend(..)
            | Conduct::Serve(_)
            | Conduct::Crack(_)
            | Conduct::Show
            | Conduct::LetThrough => return,
            Conduct::SetPace => {
                self.turn_dial(used.item.id, false, false);
                self.notice_change(visit, used.item.id);
                return;
            }
            Conduct::Switch
            | Conduct::SwitchForTheClub
            | Conduct::Feed
            | Conduct::Press
            | Conduct::Explode
            | Conduct::PressFromAfar
            | Conduct::PressInCostume => used.item.definition.states,
            Conduct::Gate | Conduct::Flip => 2,
            Conduct::Lift => i32::try_from(used.item.definition.heights.len()).unwrap_or(i32::MAX),
        };
        if states <= 0 {
            return;
        }

        // What has heights without being there for them is lifted all the same.
        let is_lift = conduct == Conduct::Lift
            || (used.item.definition.kind.has_heights && !used.item.definition.heights.is_empty());
        let is_in_use = match conduct {
            // Closing on somebody would shut them in.
            Conduct::Gate => squares
                .iter()
                .any(|&square| self.ground.occupied.contains(square)),
            // Whatever stands on it would be left hanging where it was, or be stuck inside it.
            _ if is_lift => self
                .ground
                .arrangement
                .top(used.position, None)
                .is_some_and(|top| top.item.id != used.item.id),
            _ => false,
        };
        if is_in_use {
            return;
        }

        if conduct == Conduct::Flip {
            let is_on = used.item.state == "1";
            (if is_on { "0" } else { "1" }).clone_into(&mut used.item.state);
        } else {
            used.item.advance(states);
        }
        self.ground
            .arrangement
            .set_state(used.item.id, used.item.state.clone());
        let is_drawn_anew = is_lift || used.item.limited.is_some();
        if is_drawn_anew {
            self.tell(packet::floor_item_changed(&used));
        } else {
            self.tell(packet::item_state(used.item.id, &used.item.state));
        }
        self.tell_heights(&squares);
        if is_lift {
            self.lift_people(&used, &squares);
        }
        self.ledger.enter(Entry::Changed((&used).into()));
        self.heed(&used.item);
        if states > 1 {
            self.notice_change(visit, used.item.id);
        }
        if used.item.definition.kind.nature == Nature::Totem(Totem::Legs) {
            self.colour_heads(used.position, used.z);
        }
    }

    /// Takes everybody, and every bot and pet, on something that has changed height along with it.
    pub(super) fn lift_people(&mut self, lift: &FloorItem, squares: &[Position]) {
        let people = self.visitors.iter_mut().map(|visitor| &mut visitor.unit);
        let bots = self.residents.iter_mut().map(|resident| &mut resident.unit);
        let pets = self
            .companions
            .iter_mut()
            .map(|companion| &mut companion.unit);
        for unit in people.chain(bots).chain(pets) {
            let position = unit.position();
            let is_leaving = unit.status(Status::Move).is_some() && unit.goal() != position;
            if !squares.contains(&position) || is_leaving {
                continue;
            }
            if lift.item.definition.allows_sitting || unit.status(Status::Sit).is_some() {
                unit.sit_anew();
                continue;
            }
            let is_on_top = self
                .ground
                .arrangement
                .top(position, None)
                .is_none_or(|top| top.item.id == lift.item.id);
            let tile = self.ground.layout.tile(position);
            unit.stand_on(match tile {
                Some(tile) if !is_on_top => tile.stack_height(),
                _ => lift.top(),
            });
        }
    }

    /// Something as it is by now. What has been set off meanwhile may have moved it on, or changed it. If it is gone it
    /// is as it was.
    pub(super) fn as_it_is(&self, item: FloorItem) -> FloorItem {
        let there = self.ground.arrangement.floor_item(item.item.id);
        there.cloned().unwrap_or(item)
    }

    /// Sits people, bots and pets down, lays them down or stands them up where furniture has come or gone.
    ///
    /// Wired hears of whoever sits or lies then, and may do something with that furniture. So what has become of it is
    /// written down before this.
    pub(super) fn settle_people(&mut self, squares: &[Position]) {
        self.settle_all_but(&[], squares);
    }

    /// Does the same, but for some whom something else is about to be done with. Of a bot among them clients
    /// are still told where it is, as the emulator tells them.
    pub(super) fn settle_all_but(&mut self, except: &[Who], squares: &[Position]) {
        self.settle_those(|_, at| squares.contains(&at), except);
    }

    /// Does it for somebody alone.
    pub(super) fn settle_one(&mut self, who: Who) {
        self.settle_those(|other, _| other == who, &[]);
    }

    fn settle_those(&mut self, whom: impl Fn(Who, Position) -> bool, except: &[Who]) {
        let now = self.wired.seen();
        let mut records = Vec::new();
        let mut stopped = Vec::new();
        let mut settled = Vec::new();
        let people = self
            .visitors
            .iter_mut()
            .map(|v| (Who::Visitor(v.visit), &mut v.unit, &mut v.bearing));
        let bots = self
            .residents
            .iter_mut()
            .map(|r| (Who::Bot(r.bot.id), &mut r.unit, &mut r.bearing));
        for (who, unit, bearing) in people.chain(bots) {
            if !whom(who, unit.position()) {
                continue;
            }
            if except.contains(&who) {
                if matches!(who, Who::Bot(_)) {
                    records.extend(unit.report(now));
                }
            } else {
                let was_seated = unit.status(Status::Sit).is_some();
                let was_lying = unit.status(Status::Lay).is_some();
                self.ground.settle(unit);
                records.extend(unit.report(now));
                if unit.status(Status::Sit).is_some() && !was_seated {
                    let packet = bearing.stop_dancing(unit.id());
                    stopped.extend(packet.map(|packet| (who, packet)));
                    settled.push((who, Action::Sit));
                } else if unit.status(Status::Lay).is_some() && !was_lying {
                    settled.push((who, Action::Lie));
                }
            }
        }
        let pets = self
            .companions
            .iter_mut()
            .map(|companion| (Who::Pet(companion.pet.id), &mut companion.unit));
        for (who, unit) in pets {
            if whom(who, unit.position()) && !except.contains(&who) {
                self.ground.settle(unit);
                records.extend(unit.report(now));
            }
        }
        let mut have_stopped = Vec::new();
        for (who, packet) in stopped {
            self.tell(packet);
            if let Who::Bot(bot) = who {
                self.write_down(bot);
            }
            have_stopped.push(who);
        }
        if !records.is_empty() {
            self.tell(room_packet::user_status(&records));
        }
        // Boxes may move people, which would not last if clients were told after that where they were.
        for who in have_stopped {
            self.befall(Cause::StoppedDancing, who);
        }
        for (who, action) in settled {
            if let Who::Visitor(visit) = who {
                self.has_acted(visit, action);
            }
        }
    }

    /// Works out how high some squares have become, and tells everybody.
    pub(super) fn tell_heights(&mut self, squares: &[Position]) {
        self.unsettle();
        let tiles = self.ground.settle_tiles(squares);
        if !self.wired.keeps_heights(&tiles) {
            self.tell_tiles(&tiles);
        }
    }

    /// Tells everybody how high some squares are.
    pub(super) fn tell_tiles(&self, tiles: &[Tile]) {
        match packet::stack_heights(tiles, self.settings.tells) {
            Ok(packets) => packets.iter().for_each(|packet| self.broadcast(packet)),
            Err(error) => error!(room = %self.id, %error, "a packet could not be written"),
        }
    }

    /// Some furniture is not what it was.
    pub(super) fn redefine(&mut self, changed: &HashMap<i32, Arc<Definition>>) {
        let before: Vec<Position> = self.ground.arrangement.covered().collect();
        if self.ground.arrangement.redefine(changed) {
            self.unsettle();
            let covered = self.ground.arrangement.covered();
            let squares: Vec<Position> = before.into_iter().chain(covered).collect();
            self.ground.settle_tiles(&squares);
        }
        match room_packet::height_map(&self.ground.layout, self.settings.tells) {
            Ok(packet) => self.broadcast(&packet),
            Err(error) => error!(room = %self.id, %error, "a packet could not be written"),
        }
    }

    pub(super) fn refuse(&self, visit: VisitId, why: Refusal) {
        self.tell_one(visit, packet::refusal(why));
    }

    pub(super) fn check_total(&self) -> Result<(), Refusal> {
        let arrangement = &self.ground.arrangement;
        let count = arrangement.floor_items().len() + arrangement.wall_items().len();
        if count >= self.settings.furniture.total {
            return Err(Refusal::RoomFull);
        }
        Ok(())
    }

    /// Whether a square is floor somebody may put something on.
    pub(super) fn check_floor(&self, visit: VisitId, position: Position) -> Result<(), Refusal> {
        let tile = self.ground.layout.tile(position).ok_or(Refusal::NoSpace)?;
        if tile.state() == TileState::Invalid {
            return Err(Refusal::NoSpace);
        }
        self.check_rights(visit)
    }

    pub(super) fn check_rights(&self, visit: VisitId) -> Result<(), Refusal> {
        let has_rights = self
            .visitor(visit)
            .is_some_and(|visitor| visitor.rights != Rights::None);
        has_rights.then_some(()).ok_or(Refusal::NoRights)
    }

    /// Where everybody stands but one.
    pub(super) fn others(&self, visit: VisitId) -> Occupied {
        let mut others = self.ground.occupied.clone();
        if let Some(visitor) = self.visitor(visit) {
            others.remove(visitor.unit.position());
        }
        others
    }

    /// The room as somebody finds it who wants to put something in it.
    pub(super) const fn site<'a>(&'a self, others: &'a Occupied) -> Site<'a> {
        Site {
            layout: &self.ground.layout,
            arrangement: &self.ground.arrangement,
            others,
            limits: self.settings.furniture,
            passage: None,
        }
    }
}
