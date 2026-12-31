//! Things that are gone once somebody has used them, and have become something the hotel writes down.

use octane_protocol::Packet;

use super::Room;
use super::adorning::Objection;
use super::command::Placement;
use super::ledger::Entry;
use super::pet::packet::{self as pet_packet, NameFault, PetRefusal};
use super::pet::{Pet, PetEntry};
use super::rights::{Licence, Rights};
use super::visitor::{Client, VisitId};
use crate::floor::Direction;
use crate::furniture::{FloorItem, Item, ItemId, Nature, packet};

/// What somebody uses something up for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// To have what is in it in their wardrobe.
    Clothes,
    /// To have the pet that is in it, and call it something.
    Parcel(Box<Naming>),
    /// To have what the recycler has put in it.
    Prize,
    /// To have a collectible that may be in it.
    Reward,
    /// To have the emeralds it stands for.
    Emeralds,
    /// To have a monster plant grow from it. Whether no limit on pets stands in their way.
    Plant(bool),
}

/// What somebody calls the pet that is in a box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Naming {
    /// The name.
    pub name: String,
    /// What the hotel has against it, and what there is to say of that.
    pub fault: Option<(NameFault, String)>,
    /// What they may do that others may not.
    pub licence: Licence,
}

/// What was in a box.
#[derive(Debug)]
pub struct Unpacked {
    /// The pet.
    pub pet: Pet,
    /// What it lies in.
    pub nest: Option<Item>,
}

/// Which way a pet lies in what was in the box with it.
const NEST_FACES: Direction = Direction::South;

impl<C: Client> Room<C> {
    /// Whether the hotel is seeing to what something becomes. It stays where it is until then.
    pub(super) fn is_being_used_up(&self, id: ItemId) -> bool {
        self.spending.contains(&id)
    }

    /// Whether something is about to go, and so is not to be taken or used up any more.
    pub(super) fn is_going(&self, id: ItemId) -> bool {
        self.is_being_used_up(id) || self.is_broken(id) || self.is_opening(id)
    }

    /// Somebody uses up something of theirs, which is theirs for good.
    pub(super) fn use_up(&mut self, visit: VisitId, id: ItemId, end: End) {
        if let End::Parcel(naming) = &end {
            self.open_parcel(visit, id, naming);
            return;
        }
        if let End::Plant(without_limit) = end {
            self.plant_seed(visit, id, without_limit);
            return;
        }
        if matches!(end, End::Reward | End::Emeralds) {
            self.cash_in(visit, id, end);
            return;
        }
        let Some(user) = self.visitor(visit).map(|visitor| visitor.profile.id) else {
            return;
        };
        let item = self.ground.arrangement.item(id);
        let Some(item) = item.filter(|item| item.owner.id == user) else {
            return;
        };
        if end == End::Clothes && self.check_rights(visit).is_err() {
            self.ledger
                .enter(Entry::Objected(visit, Objection::MayNotRedeem));
            return;
        }
        if item.is_borrowed() && end != End::Prize || self.is_going(id) {
            return;
        }
        self.ledger
            .enter(Entry::UsedUp(visit, end, Box::new(item.clone())));
        self.spending.push(id);
    }

    /// Somebody gives something up for what the hotel has for it. They hear of it when that cannot be.
    fn cash_in(&mut self, visit: VisitId, id: ItemId, end: End) {
        let Some(user) = self.visitor(visit).map(|visitor| visitor.profile.id) else {
            return;
        };
        let item = self.ground.arrangement.item(id);
        // What is only rented is nobody's to give up.
        let is_theirs = item.is_some_and(|item| item.owner.id == user);
        let is_owned = item.filter(|item| !item.is_borrowed());
        let fault = match (&end, item) {
            (End::Emeralds, None) => return,
            (End::Emeralds, Some(_)) => {
                let holds = |item: &Item| {
                    let nature = item.definition.kind.nature;
                    matches!(nature, Nature::Wired(_) | Nature::Chest(_))
                };
                let is_worth_any =
                    is_owned.is_some_and(|item| item.definition.emeralds() > 0 && !holds(item));
                (!is_worth_any || !is_theirs).then_some(Objection::NoEmeralds(id, is_worth_any))
            }
            _ => (is_owned.is_none() || !is_theirs).then_some(Objection::GivesNothing),
        };
        if let Some(fault) = fault {
            self.ledger.enter(Entry::Objected(visit, fault));
        } else if let Some(item) = item.filter(|_| !self.is_going(id)) {
            self.ledger
                .enter(Entry::UsedUp(visit, end, Box::new(item.clone())));
            self.spending.push(id);
        }
    }

    /// Something that was given up is gone, and everybody sees this.
    pub(super) fn reveal(&mut self, id: ItemId, seen: &[Packet]) {
        let known = self.spending.len();
        self.spending.retain(|&other| other != id);
        if self.spending.len() < known {
            // Clients are told whose it was, unlike of anything else that is used up.
            self.remove(id, packet::floor_item_removed);
        }
        for packet in seen {
            self.broadcast(packet);
        }
    }

    /// Whether there are as many pets in the room as may be, with those that are about to come out of a box or a seed. The
    /// hotel takes a moment over each, in which more could be opened than there is room for.
    pub(super) fn has_all_pets(&self) -> bool {
        let holds_one = |id: &&ItemId| {
            let item = self.ground.arrangement.item(**id);
            item.is_some_and(|item| {
                let definition = &item.definition;
                definition.kind.nature == Nature::Seed || definition.service.parcel.is_some()
            })
        };
        let coming = self.spending.iter().filter(holds_one).count();
        self.companions.len().saturating_add(coming) >= self.settings.pets.limit
    }

    /// Somebody plants a seed of theirs, which is theirs for good.
    fn plant_seed(&mut self, visit: VisitId, id: ItemId, without_limit: bool) {
        let user = self.visitor(visit).map(|visitor| visitor.profile.id);
        let item = self.ground.arrangement.item(id).filter(|item| {
            Some(item.owner.id) == user
                && !item.is_borrowed()
                && item.definition.kind.nature == Nature::Seed
        });
        let Some(item) = item.cloned() else {
            return;
        };
        if self.has_all_pets() && !without_limit {
            self.tell_one(visit, pet_packet::refused(PetRefusal::TooMany));
        } else if !self.is_going(id) {
            let end = End::Plant(without_limit);
            self.ledger.enter(Entry::UsedUp(visit, end, Box::new(item)));
            self.spending.push(id);
        }
    }

    /// Somebody opens a box of theirs with a pet in it, which is called this from now on.
    fn open_parcel(&mut self, visit: VisitId, id: ItemId, naming: &Naming) {
        let Some((user, rights)) = self.visitor(visit).map(|v| (v.profile.id, v.rights)) else {
            return;
        };
        let item = self.ground.arrangement.item(id);
        let is_theirs = |item: &&Item| item.owner.id == user && !item.is_borrowed();
        let Some(item) = item.filter(is_theirs).cloned() else {
            self.tell_one(visit, pet_packet::parcel_named(id, Ok(()), ""));
            return;
        };
        let is_welcome =
            rights == Rights::Owner || naming.licence.anywhere || self.settings.pets.welcomes_all;
        if !is_welcome {
            self.tell_one(visit, pet_packet::refused(PetRefusal::NotWelcome));
            return;
        }
        if let Some((fault, detail)) = &naming.fault {
            self.tell_one(visit, pet_packet::parcel_named(id, Err(*fault), detail));
            return;
        }
        if self.has_all_pets() && !naming.licence.without_limit {
            self.tell_one(visit, pet_packet::refused(PetRefusal::TooMany));
            return;
        }
        if !self.is_going(id) {
            let end = End::Parcel(Box::new(naming.clone()));
            self.ledger.enter(Entry::UsedUp(visit, end, Box::new(item)));
            self.spending.push(id);
        }
    }

    /// Somebody uses a box with a pet in it, and is asked what to call that. Whether it is one, and there is room for
    /// another pet.
    pub(super) fn offer_parcel(&self, visit: VisitId, id: ItemId) -> bool {
        let Some(item) = self.ground.arrangement.item(id) else {
            return false;
        };
        let parcel = item.definition.service.parcel.as_ref();
        let Some(parcel) = parcel.filter(|parcel| parcel.opens) else {
            return false;
        };
        if self.has_all_pets() {
            return false;
        }
        let figure = parcel.figure(&item.state);
        self.tell_one(visit, pet_packet::parcel(id, figure.as_ref()));
        true
    }

    /// A box is open: it makes way for what was in it.
    pub(super) fn unpack(&mut self, id: ItemId, unpacked: Unpacked) {
        let Unpacked { pet, nest } = unpacked;
        let known = self.spending.len();
        self.spending.retain(|&other| other != id);
        let was = self.ground.arrangement.floor_item(id).cloned();
        let Some(was) = was.filter(|_| self.spending.len() < known) else {
            // It is nowhere to come out of.
            self.ledger
                .enter(Entry::Pet(PetEntry::MovedOut(Box::new(pet))));
            if let Some(nest) = nest {
                self.ledger.enter(Entry::Cleared(vec![nest]));
            }
            return;
        };
        self.take_out(id);
        if let Some(nest) = nest {
            self.lay_out(nest, &was);
        }
        self.bring_out(pet, (was.position, was.z, Direction::North));
    }

    /// Puts what a pet lies in where its box was, or gives it to whoever's it is if it does not fit.
    ///
    /// It stands there as if they had put it down themselves.
    fn lay_out(&mut self, mut nest: Item, was: &FloorItem) {
        let at = was.position;
        let by = self.visit_by(nest.owner.id);
        let z = self.check_total().and_then(|()| {
            let occupied = &self.ground.occupied;
            let others = by.map_or_else(|| occupied.clone(), |by| self.others(by));
            self.site(&others).place(&nest, at, NEST_FACES)
        });
        let z = z.map(|z| match by {
            Some(by) => {
                nest.allows_underpass = self.tools_of(by).allows_underpass;
                self.built_at(by, &Placement::Floor(at, NEST_FACES), z)
            }
            None => z,
        });
        match z {
            Ok(z) => self.put_out(&FloorItem {
                item: nest,
                position: at,
                rotation: NEST_FACES,
                z,
            }),
            Err(_) => self.ledger.enter(Entry::Cleared(vec![nest])),
        }
    }

    /// The hotel has seen to it: something is used up, or stays what it was.
    pub(super) fn spent(&mut self, id: ItemId, is_gone: bool) {
        let known = self.spending.len();
        self.spending.retain(|&other| other != id);
        if is_gone && self.spending.len() < known {
            let item = self.ground.arrangement.item(id);
            if item.is_some_and(|item| item.definition.is_recycler_box()) {
                // Clients are told whose it was, unlike of anything else that is used up.
                self.remove(id, packet::floor_item_removed);
            } else {
                self.do_away_with(id);
            }
        }
    }
}
