//! The pets people have, and what they do with those in their room.

use octane_game::room::Licence;
use octane_game::room::pet::packet::{self, NameFault};
use octane_game::room::pet::{NestOrder, Pet, PetEntry, PetId, PetRules, Words};
use octane_game::{Command, Position, VisitId};
use octane_net::ConnectionId;

use super::entrance::key;
use super::ledger::MOVABLES;
use super::{Hotel, Message, Moment};
use crate::account::Rank;
use crate::furniture::packet::out_of_date;
use crate::pet::{Whereabouts, packet::whereabouts};
use crate::room::RoomRecord;
use crate::session::PetRequest;
use crate::store::StoreError;

/// Whoever holds this may do in rooms of others what their owners may.
const OWNS_ANY_ROOM: &str = "acc_anyroomowner";
/// Whoever holds this may put pets down in rooms of others.
const DECORATES: &str = "acc_placefurni";
/// Whoever holds this may have as many as they like, in a room and of their own.
pub(super) const HAS_ANY_NUMBER: &str = "acc_unlimited_pets";

/// What people of a rank may do with pets they bring into a room.
pub(super) fn placing_licence(rank: &Rank) -> Licence {
    Licence {
        anywhere: rank.holds(OWNS_ANY_ROOM) || rank.holds(DECORATES),
        without_limit: rank.holds(HAS_ANY_NUMBER),
    }
}

impl Hotel {
    /// Somebody wants something with pets.
    pub(super) fn with_pets(&mut self, id: ConnectionId, request: PetRequest, now: Moment) {
        match request {
            PetRequest::List => self.list_pets(id, now),
            PetRequest::Place(pet, at) => self.place_pet(id, pet, at),
            PetRequest::Move(pet, to, facing) => {
                self.act(id, |visit| Command::MovePet(visit, pet, to, facing));
            }
            PetRequest::PickUp(pet) => self.pick_up_pet(id, pet),
            PetRequest::Scratch(pet) => self.scratch_pet(id, pet, now),
            PetRequest::Give(pet) => self.act(id, |visit| Command::GivePet(visit, pet)),
            PetRequest::Inspect(pet) => {
                self.act(id, |visit| Command::InspectPet(visit, pet, now.seconds()));
            }
            PetRequest::Ask(pet) => self.act(id, |visit| Command::AskPet(visit, pet)),
            PetRequest::NameTricks(words) => self.name_tricks(id, words),
            PetRequest::Rename(pet, name) => self.rename_pet(id, pet, &name),
            PetRequest::LetGo(pet) => self.let_pet_go(id, pet),
            PetRequest::Find => self.find_pets(id),
            PetRequest::Garden(plant, what) => {
                self.act(id, |visit| Command::Garden(visit, plant, what));
            }
            PetRequest::Court(plants, wish) => self.court_plants(id, plants, wish),
            PetRequest::NameYoung(nest, name, parents) => {
                self.name_young(id, nest, &name, parents);
            }
            PetRequest::LeaveNest(nest) => {
                self.act(id, |visit| Command::Nest(visit, nest, NestOrder::Stop));
            }
            PetRequest::RetirementPrice => self.tell_retirement_price(id),
            PetRequest::Retire(pet) => self.retire_pet(id, pet),
        }
    }

    /// A client wants to know what pets somebody has.
    pub(super) fn list_pets(&mut self, id: ConnectionId, now: Moment) {
        self.read_belongings_again(id, now);
        self.show_pets(id);
    }

    pub(super) fn show_pets(&mut self, id: ConnectionId) {
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let packet = session
            .guest()
            .and_then(|guest| guest.pets.list())
            .map(|pets| packet::inventory(&pets));
        if let Some(packet) = packet {
            session.send(packet);
        }
    }

    /// Somebody puts a pet of theirs in the room they are in.
    pub(super) fn place_pet(&mut self, id: ConnectionId, pet: PetId, at: Option<Position>) {
        let Some((room, visit)) = self.whereabouts(id) else {
            return;
        };
        let fauna = self.fauna.clone();
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let licence = placing_licence(&guest.account.rank);
        if let Some(pet) = guest.pets.send(pet, visit) {
            // The hotel may have learnt something about animals since it was last in a room.
            let pet = Pet {
                species: fauna.species(pet.species.number),
                ..pet
            };
            self.tell_room(room, Command::PlacePet(visit, Box::new(pet), at, licence));
        }
    }

    /// Somebody takes a pet out of the room they are in.
    pub(super) fn pick_up_pet(&mut self, id: ConnectionId, pet: PetId) {
        let Some((_, visit)) = self.whereabouts(id) else {
            return;
        };
        let coming = self.visits.get(&visit).map_or(0, |v| v.fetching.pets);
        let Some(guest) = self.guest(id) else {
            return;
        };
        let rank = &guest.account.rank;
        let licence = Licence {
            anywhere: rank.holds(OWNS_ANY_ROOM),
            without_limit: rank.holds(HAS_ANY_NUMBER)
                || guest.pets.len().saturating_add(coming) < self.house.pets.per_person,
        };
        if let Some(visit) = self.visits.get_mut(&visit) {
            visit.fetching.pets = coming.saturating_add(1);
        }
        self.act(id, |visit| Command::TakePet(visit, pet, licence));
    }

    /// Somebody goes to scratch a pet, if they have not scratched too many today, or to treat a plant.
    pub(super) fn scratch_pet(&self, id: ConnectionId, pet: PetId, now: Moment) {
        let (Some(session), Some(guest)) = (self.sessions.get(&id), self.guest(id)) else {
            return;
        };
        if guest.stay().is_none() {
            return;
        }
        let (takes, days) = (
            self.house.pets.days_until_trusted,
            guest.account.days(now.seconds()),
        );
        if days < takes {
            session.send(packet::too_young(takes, days));
        } else {
            let may = guest.account.respect.for_pets > 0;
            self.act(id, |visit| Command::ScratchPet(visit, pet, may));
        }
    }

    /// Somebody has walked up to a pet to scratch it, and does. On their way they may have scratched
    /// another.
    fn scratch(&mut self, room: i32, visit: VisitId, pet: PetId) {
        let Some(id) = self.visits.get(&visit).map(|visit| visit.id) else {
            return;
        };
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let left = &mut guest.account.respect.for_pets;
        if *left <= 0 {
            return;
        }
        *left -= 1;
        let (user, left) = (guest.account.id, *left);
        self.desk
            .note(key(user), "whom they scratched", move |store| {
                store.keep_pet_respects(user, left)
            });
        self.tell_room(room, Command::PetScratched(pet, user));
    }

    /// Somebody calls a pet of theirs something else, wherever it is.
    pub(super) fn rename_pet(&mut self, id: ConnectionId, pet: PetId, name: &str) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let name = name.trim();
        let censor = |name: &str| self.cleaned(id, name);
        let checked = self.house.pets.check_name(name, censor);
        let is_inside = guest.stay().is_some();

        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        if let Err(fault) = checked {
            session.send(packet::renamed(pet, Err(fault)));
            return;
        }
        let theirs = session.guest().and_then(|guest| guest.pets.find(pet));
        if let Some(theirs) = theirs {
            theirs.rename(name);
            let theirs = theirs.clone();
            self.desk
                .note(MOVABLES, "what a pet is called", move |store| {
                    store.put_pet_away(&theirs)
                });
            session.send(packet::renamed(pet, Ok(())));
        } else if is_inside {
            self.act(id, |visit| Command::RenamePet(visit, pet, name.to_owned()));
        } else {
            session.send(packet::renamed(pet, Err(NameFault::NotYours)));
        }
    }

    /// Somebody has other words for what pets can do, in every room they go to.
    pub(super) fn name_tricks(&mut self, id: ConnectionId, words: Words) {
        if let Some(guest) = self.guest_mut(id) {
            guest.words = words.clone();
            self.act(id, |visit| Command::NameTricks(visit, words));
        }
    }

    /// Somebody lets a pet of theirs go that is in no room. There is no way back.
    pub(super) fn let_pet_go(&mut self, id: ConnectionId, pet: PetId) {
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let has_gone = session
            .guest()
            .is_some_and(|guest| guest.pets.discard(pet).is_some());
        if !has_gone {
            return;
        }
        session.send(out_of_date());
        self.desk
            .note(MOVABLES, "that a pet is gone", move |store| {
                store.delete_pets(&[pet])
            });
        self.show_pets(id);
    }

    /// A client wants to know where somebody's pets are that are in rooms.
    pub(super) fn find_pets(&self, id: ConnectionId) {
        if let Some(user) = self.guest(id).map(|guest| guest.account.id) {
            self.desk.ask(
                MOVABLES,
                move |store| store.pets_out(user),
                move |pets| Message::PetsFound { id, pets },
            );
        }
    }

    /// It is known where they are.
    pub(super) fn pets_found(&self, id: ConnectionId, pets: Result<Vec<Whereabouts>, StoreError>) {
        let pets = pets.unwrap_or_else(|error| {
            tracing::error!(%error, "nobody knows where their pets are");
            Vec::new()
        });
        if let Some(session) = self.sessions.get(&id) {
            session.send(whereabouts(&pets));
        }
    }

    /// Something has become of a pet in a room.
    pub(super) fn pet_entered(&mut self, room: i32, entry: PetEntry, now: Moment) {
        match entry {
            PetEntry::MovedIn(_, lodging) => {
                let pet = lodging.pet;
                if let Some(session) = self.session_of(pet.owner.id) {
                    session.send(packet::removed(pet.id));
                    if let Some(guest) = session.guest() {
                        guest.pets.remove(pet.id);
                    }
                }
            }
            PetEntry::Refused(visit, pet) => {
                // Whoever has left meanwhile has everything back already.
                if let Some(id) = self.visits.get(&visit).map(|visit| visit.id)
                    && let Some(guest) = self.guest_mut(id)
                {
                    guest.pets.keep(pet);
                }
            }
            PetEntry::Changed(_) => {}
            PetEntry::Grew(lodging) => {
                if let Some(session) = self.session_of(lodging.pet.owner.id) {
                    session.send(packet::grown_up(&lodging.pet));
                }
            }
            PetEntry::MovedOut(pet) => {
                if let Some(session) = self.session_of(pet.owner.id) {
                    session.send(packet::added(&pet));
                    if let Some(guest) = session.guest() {
                        guest.pets.add(*pet);
                    }
                }
            }
            PetEntry::Kept(visit) => self.tell_of_pet_limit(visit),
            PetEntry::WornOut(visit, item) => self.worn_out(visit, item),
            PetEntry::SaddleOff(user, article) => self.saddle_off(user, article),
            PetEntry::Reached(visit, pet) => self.scratch(room, visit, pet),
            other => self.has_flourished(room, other, now),
        }
    }

    /// Tells somebody that they have as many pets as they may keep.
    fn tell_of_pet_limit(&self, visit: VisitId) {
        if let Some(visit) = self.visits.get(&visit) {
            self.put_before(visit.id, &self.pet_limit());
        }
    }

    /// What somebody is told who has as many pets as they may keep.
    pub(super) fn pet_limit(&self) -> String {
        self.texts
            .say(
                "error.pets.max.inventory",
                "You've reached the maximum amount of pets in your inventory! The Limit is \
                 %amount%!",
            )
            .replace("%amount%", &self.house.pets.per_person.to_string())
    }

    /// What holds for the pets of a room that is opening.
    pub(super) fn pet_rules(&self, room: &RoomRecord) -> PetRules {
        let care = &self.house.pets;
        PetRules {
            limit: care.per_room,
            welcomes_all: room.allows_pets,
            obey_owner_only: care.obey_owner_only,
            are_silent: room.silences_pets,
            temper: care.temper,
        }
    }
}
