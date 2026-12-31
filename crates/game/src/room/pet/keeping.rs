//! Putting pets in a room, moving them about, looking after them and taking them home.

use std::sync::Arc;

use super::companion::Companion;
use super::packet::{self as pet_packet, NameFault, PetRefusal};
use super::species::{GNOME, LEPRECHAUN};
use super::{Lodging, Looks, Pet, PetEntry, PetId, Species, Vocal};
use crate::floor::{Direction, Position, Tile};
use crate::furniture::Rule;
use crate::room::feat::Step;
use crate::room::goal::Goal;
use crate::room::intent::Act;
use crate::room::ledger::Entry;
use crate::room::rights::{Licence, Rights};
use crate::room::visitor::{Client, VisitId};
use crate::room::wired::Who;
use crate::room::{Room, packet};
use crate::walking::{Status, Unit};

/// How much happier it makes a pet to see its owner, to be scratched, or to be given something.
const CHEERED: i32 = 10;

/// What being scratched teaches it.
const FROM_SCRATCHING: i32 = 10;

/// Which way a pet faces that has just come into a room, whatever it came out of.
const FACING: Direction = Direction::North;

impl<C: Client> Room<C> {
    /// The room with these pets in it, which were there when it closed.
    ///
    /// One whose square is no longer part of the floor stands by the door.
    #[must_use]
    pub fn with_pets(mut self, pets: impl IntoIterator<Item = Lodging>) -> Self {
        for lodging in pets {
            let layout = &self.ground.layout;
            let (position, facing) = if layout.holds(lodging.position) {
                (lodging.position, lodging.facing)
            } else {
                (layout.door(), layout.door_direction())
            };
            self.house(lodging.pet, position, lodging.height, facing);
        }
        self
    }

    fn house(&mut self, pet: Pet, position: Position, height: f64, facing: Direction) {
        let unit = Unit::new(self.next_unit, position, height, facing);
        let mut unit = if matches!(pet.looks, Looks::Horse(_)) {
            unit.of_horse()
        } else {
            unit
        };
        unit.let_breed(pet.species.young.is_some());
        self.next_unit = self.next_unit.wrapping_add(1);
        self.ground.occupied.insert(position);
        self.companions.push(Companion::new(pet, unit));
    }

    /// Puts somebody's pet in the room, or gives it back. Without a square it is put down by whoever
    /// brings it.
    pub(in crate::room) fn place_pet(
        &mut self,
        visit: VisitId,
        pet: Pet,
        at: Option<Position>,
        licence: Licence,
    ) {
        let id = pet.id;
        let (tile, owner) = match self.check_pet(visit, at, licence) {
            Ok(place) => place,
            Err(why) => {
                // They may try again as soon as they are told, and have to have it back by then.
                self.ledger.enter(Entry::Pet(PetEntry::Refused(visit, id)));
                if let Some(why) = why {
                    self.tell_one(visit, pet_packet::refused(why));
                }
                return;
            }
        };

        self.house(pet, tile.position(), tile.stack_height(), FACING);
        let Some(companion) = self.companions.last_mut() else {
            return;
        };
        // It sits, and so turns no more than its head.
        companion.unit.set_status(Status::Sit, "0");
        companion.unit.look_at(owner);
        let lodging = Box::new(companion.lodging());
        self.ledger
            .enter(Entry::Pet(PetEntry::MovedIn(visit, lodging)));
        self.show_pet(id);
        self.be_put(Who::Pet(id), None);
    }

    /// Has a pet come out of something that stood here.
    pub(in crate::room) fn bring_out(
        &mut self,
        pet: Pet,
        (position, height, facing): (Position, f64, Direction),
    ) {
        let id = pet.id;
        self.house(pet, position, height, facing);
        if let Some(companion) = self.companions.last() {
            let lodging = companion.lodging();
            self.ledger
                .enter(Entry::Pet(PetEntry::Changed(Box::new(lodging))));
        }
        self.show_pet(id);
        self.be_put(Who::Pet(id), None);
    }

    /// Where a pet goes, and where whoever brings it is.
    fn check_pet(
        &self,
        visit: VisitId,
        at: Option<Position>,
        licence: Licence,
    ) -> Result<(Tile, Position), Option<PetRefusal>> {
        let visitor = self.visitor(visit).ok_or(None)?;
        let runs_the_room = visitor.rights == Rights::Owner;
        if !runs_the_room && !licence.anywhere && !self.settings.pets.welcomes_all {
            return Err(Some(PetRefusal::NotWelcome));
        }
        if self.companions.len() >= self.settings.pets.limit && !licence.without_limit {
            return Err(Some(PetRefusal::TooMany));
        }

        let (from, facing) = (visitor.unit.position(), visitor.unit.body());
        let is_taken = |square| self.ground.occupied.contains(square);
        // Only whoever runs the room chooses where.
        let chosen = at.filter(|_| runs_the_room);
        if chosen.is_some_and(is_taken) {
            return Err(Some(PetRefusal::SquareTaken));
        }
        let layout = &self.ground.layout;
        let place = chosen
            .or_else(|| {
                let in_front = self.ground.square_in_front(from, facing);
                in_front.filter(|&square| !is_taken(square))
            })
            .or_else(|| {
                let stands_well = layout.tile(from).is_some_and(|tile| tile.is_walkable());
                stands_well.then_some(from)
            })
            .unwrap_or(layout.door());
        let tile = layout
            .tile(place)
            .filter(|tile| tile.is_walkable() && tile.allows_stacking());
        match tile {
            Some(tile) => Ok((*tile, from)),
            None if chosen.is_some() => Err(Some(PetRefusal::SquareTaken)),
            None => Err(Some(PetRefusal::NoSpace)),
        }
    }

    /// Takes a pet out of the room, for its owner.
    pub(in crate::room) fn take_pet(&mut self, visit: VisitId, id: PetId, licence: Licence) {
        let Some((visitor, companion)) = self.visitor(visit).zip(self.companion(id)) else {
            return;
        };
        let is_theirs = visitor.profile.id == companion.pet.owner.id;
        if !is_theirs && visitor.rights == Rights::None && !licence.anywhere {
            return;
        }
        if is_theirs && !licence.without_limit {
            self.ledger.enter(Entry::Pet(PetEntry::Kept(visit)));
            return;
        }
        self.send_home(id);
    }

    /// Has the pets of somebody who has left go with them. Those of the owner of the room live there.
    pub(in crate::room) fn follow_home(&mut self, user: i32) {
        if user != self.settings.owner.id {
            self.send_home_all(|owner| owner == user);
        }
    }

    /// Has every pet go home that is not the owner's of the room.
    pub(in crate::room) fn turn_out_strays(&mut self) {
        let host = self.settings.owner.id;
        self.send_home_all(|owner| owner != host);
    }

    fn send_home_all(&mut self, belongs_to: impl Fn(i32) -> bool) {
        let going: Vec<PetId> = self
            .companions
            .iter()
            .filter(|companion| belongs_to(companion.pet.owner.id))
            .map(|companion| companion.pet.id)
            .collect();
        for pet in going {
            self.send_home(pet);
        }
    }

    fn send_home(&mut self, id: PetId) {
        if let Some(gone) = self.see_off(id) {
            self.ledger
                .enter(Entry::Pet(PetEntry::MovedOut(Box::new(gone.pet))));
        }
    }

    /// Takes a pet off the floor, and says where it was.
    pub(super) fn see_off(&mut self, id: PetId) -> Option<Lodging> {
        // Whoever rides it is on what is under it, and stays there.
        let was_ridden = self.is_ridden(id);
        self.throw_off(id, false);
        self.with_companion(id, Companion::leave_off);
        let index = self.companions.iter().position(|c| c.pet.id == id)?;
        let companion = self.companions.remove(index);
        self.leave_variables(self.keeper_of(Who::Pet(id)));
        let last_at = companion.unit.position();
        self.ground.occupied.remove(last_at);
        let under = self.ground.arrangement.top(last_at, None);
        if let Some(under) = under.map(|item| item.item.id).filter(|_| !was_ridden) {
            self.lighten(under);
        }
        self.tell(packet::user_removed(companion.unit.id()));
        Some(companion.lodging())
    }

    /// Sets a pet down somewhere else, or turns it.
    pub(in crate::room) fn move_pet(
        &mut self,
        visit: VisitId,
        id: PetId,
        to: Position,
        facing: Direction,
    ) {
        let plant = self.companion(id).map(|companion| &companion.pet);
        let owner = plant.filter(|pet| pet.plant().is_some());
        let owner = owner.map(|plant| plant.owner.id);
        // Whoever has a plant in a room moves it about, whatever they may do there otherwise.
        let has_rights = self.visitor(visit).is_some_and(|visitor| {
            visitor.rights != Rights::None || owner == Some(visitor.profile.id)
        });
        let Some(tile) = self.ground.layout.tile(to).copied() else {
            return;
        };
        let Some(from) = self.companion(id).map(|c| c.unit.position()) else {
            return;
        };
        let is_taken = to != from && self.ground.occupied.contains(to);
        if !has_rights || !tile.is_walkable() || is_taken || self.is_ridden(id) {
            return;
        }

        self.with_companion(id, |companion, scene| {
            companion.leave_off(scene);
            scene.ground.occupied.remove(from);
            scene.ground.occupied.insert(to);
            companion.unit.place(to, tile.stack_height());
            companion.unit.turn_to(facing);
        });
        self.tell_where_pet_is(id);
        self.be_put(Who::Pet(id), Some(from));
        self.write_down_pet(id);
    }

    /// Shows somebody what a pet can be told to do, if it listens to them.
    pub(in crate::room) fn show_tricks(&self, visit: VisitId, id: PetId) {
        if let Some((visitor, companion)) = self.visitor(visit).zip(self.companion(id))
            && (!self.settings.pets.obey_owner_only || visitor.profile.id == companion.pet.owner.id)
        {
            self.tell_one(visit, pet_packet::tricks(&companion.pet));
        }
    }

    /// Has somebody walk up to a pet to scratch it.
    ///
    /// Who has scratched as many as they may today still sees to plants.
    pub(in crate::room) fn go_scratch(&mut self, visit: VisitId, id: PetId, may: bool) {
        let is_plant = self.companion(id).is_some_and(|c| c.pet.plant().is_some());
        if may || is_plant {
            self.approach_pet(visit, id, Act::Scratch(id));
        }
    }

    /// Has somebody walk up to a pet for something.
    pub(in crate::room) fn approach_pet(&mut self, visit: VisitId, id: PetId, act: Act) {
        let at = self.companion(id).map(|c| c.unit.position());
        if let Some(at) = at {
            self.approach(visit, at, act);
        }
    }

    /// Asks the hotel whether somebody may scratch a pet, who has come up to it.
    pub(in crate::room) fn reach_pet(&mut self, visit: VisitId, id: PetId) {
        if self.companion(id).is_some_and(|c| c.pet.plant().is_some()) {
            self.treat_plant(visit, id);
        } else if self.companion(id).is_some() {
            self.ledger.enter(Entry::Pet(PetEntry::Reached(visit, id)));
        }
    }

    /// Has a pet scratched, which it likes.
    pub(in crate::room) fn scratch_pet(&mut self, id: PetId, by: i32) {
        self.with_companion(id, |companion, scene| {
            companion.pet.cheer(CHEERED);
            companion.pet.respect = companion.pet.respect.saturating_add(1);
            companion.learn(FROM_SCRATCHING, scene);
        });
        if let Some(companion) = self.companion(id) {
            let pet = &companion.pet;
            self.tell(pet_packet::scratched(pet));
            self.strive_for(by, Goal::RespectPet);
            self.feat(by, "PetRespectGiver", Step::By(1));
            self.feat_if_here(pet.owner.id, "PetRespectReceiver", 1);
            let giver = match pet.species.number {
                GNOME => Some("GnomeRespectGiver"),
                LEPRECHAUN => Some("LeprechaunRespectGiver"),
                _ => None,
            };
            if let Some(giver) = giver {
                self.feat(by, giver, Step::By(1));
            }
            self.feat_of_dwarf(pet, "GnomeRespectReceiver", "LeprechaunRespectReceiver", 1);
            self.write_down_pet(id);
        }
    }

    /// Hands a pet what somebody holds.
    pub(in crate::room) fn give_pet(&mut self, visit: VisitId, id: PetId) {
        if self.companion(id).is_none() || self.rules(Rule::HandItems) {
            return;
        }
        let Some(giver) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        if !giver.bearing.is_holding() {
            return;
        }
        let from = giver.unit.position();
        let handed = giver.bearing.hold(giver.unit.id(), 0);
        self.tell(handed);
        self.with_companion(id, |companion, scene| {
            companion.unit.look_at(from);
            companion.pet.cheer(CHEERED);
            companion.act_out(|moods| &moods.happy, scene);
        });
        self.show_plant(id);
    }

    /// Calls a pet something else, if it is whose it is who asks.
    pub(in crate::room) fn rename_pet(&mut self, visit: VisitId, id: PetId, name: &str) {
        let user = self.visitor(visit).map(|visitor| visitor.profile.id);
        let companion = self
            .companions
            .iter_mut()
            .find(|c| c.pet.id == id && Some(c.pet.owner.id) == user);
        let Some(companion) = companion else {
            let answer = pet_packet::renamed(id, Err(NameFault::NotYours));
            self.tell_one(visit, answer);
            return;
        };
        if companion.pet.name == name {
            return self.tell_one(visit, pet_packet::renamed(id, Ok(())));
        }
        companion.pet.rename(name);
        // The clients know it by what they were first told of it.
        self.tell_gone_and_back(id);
        self.write_down_pet(id);
        self.tell_one(visit, pet_packet::renamed(id, Ok(())));
    }

    fn tell_gone_and_back(&mut self, id: PetId) {
        if let Some(unit) = self.companion(id).map(|c| c.unit.id()) {
            self.tell(packet::user_removed(unit));
            self.show_pet(id);
        }
    }

    /// Has somebody's pets see that they are here.
    pub(in crate::room) fn greet(&mut self, user: i32) {
        let theirs: Vec<PetId> = self
            .companions
            .iter()
            .filter(|companion| companion.pet.owner.id == user)
            .map(|companion| companion.pet.id)
            .collect();
        for pet in theirs {
            self.with_companion(pet, |companion, scene| {
                companion.say(Vocal::Greeting, scene);
                companion.pet.cheer(CHEERED);
            });
        }
    }

    /// Shows everybody what a pet looks like, and what it is doing.
    fn show_pet(&mut self, id: PetId) {
        if let Some(companion) = self.companion(id) {
            self.tell(pet_packet::pets([(&companion.pet, &companion.unit)]));
        }
        self.tell_where_pet_is(id);
    }

    pub(super) fn tell_where_pet_is(&mut self, id: PetId) {
        let companion = self.companions.iter_mut().find(|c| c.pet.id == id);
        let now = self.wired.seen();
        if let Some(status) = companion.and_then(|companion| companion.unit.report(now)) {
            self.tell(packet::user_status(&[status]));
        }
    }

    pub(super) fn pet_mut(&mut self, id: PetId) -> Option<&mut Pet> {
        let mut all = self.companions.iter_mut();
        all.find(|companion| companion.pet.id == id)
            .map(|companion| &mut companion.pet)
    }

    pub(super) fn write_down_pet(&self, id: PetId) {
        if let Some(companion) = self.companion(id) {
            let lodging = Box::new(companion.lodging());
            self.ledger.enter(Entry::Pet(PetEntry::Changed(lodging)));
        }
    }

    /// Has every pet be what the hotel now says its kind is.
    pub(in crate::room) fn learn_species(&mut self, species: &[Arc<Species>]) {
        for companion in &mut self.companions {
            let known = &mut companion.pet.species;
            if let Some(species) = species.iter().find(|s| s.number == known.number) {
                *known = Arc::clone(species);
                companion.unit.let_breed(species.young.is_some());
            }
        }
    }
}
