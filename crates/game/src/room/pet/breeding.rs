//! Animals that breed: two of a kind in one nest, whose owners say what their young is called.

use super::companion::{Companion, Doing, News, Scene};
use super::obeying::Speaker;
use super::packet::{self as pet_packet, NestAnswer, NoNest};
use super::{Litter, Pet, PetEntry, PetId, Vocal, odds};
use crate::floor::Direction;
use crate::furniture::{ItemId, Nature, PetFixture};
use crate::room::Room;
use crate::room::clock::{Countdown, seconds};
use crate::room::ground::Ground;
use crate::room::ledger::Entry;
use crate::room::rights::Licence;
use crate::room::visitor::{Client, VisitId};

/// How long it takes until there is a young one.
const TAKES: u32 = seconds(2);
/// The state of a nest whose owners are asked what the young one is called.
const ASKING: &str = "1";
/// The state of one that has a young one coming.
const EXPECTING: &str = "2";
/// The state of any other.
const EMPTY: &str = "0";

/// Something somebody wants with a nest that has two parents in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NestOrder {
    /// To have their young, and to call it something.
    Name(Wish),
    /// Not to have any.
    Stop,
}

/// What somebody wants the young of two in a nest to be called.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wish {
    /// The name.
    pub name: String,
    /// Whether the hotel has nothing against it.
    pub is_fine: bool,
    /// Which two they have been asked for.
    pub parents: [PetId; 2],
    /// What they may do that others may not.
    pub licence: Licence,
}

/// The pets in a nest.
#[derive(Debug)]
pub(in crate::room) struct Couple {
    nest: ItemId,
    parents: [Option<PetId>; 2],
    /// What is to come of it, and when. Once the hotel is seeing to it, nothing is left.
    expects: Option<(Countdown, Box<Litter>)>,
}

impl Couple {
    fn is_full(&self) -> bool {
        self.parents.iter().all(Option::is_some)
    }
}

impl Ground {
    /// Whether there is no room in a nest for another.
    pub(super) fn is_full(&self, nest: ItemId) -> bool {
        self.full_nests.contains(&nest)
    }

    fn couple(&mut self, nest: ItemId) -> Option<&mut Couple> {
        self.couples.iter_mut().find(|couple| couple.nest == nest)
    }

    fn move_in(&mut self, nest: ItemId, pet: PetId) {
        if self.couple(nest).is_none() {
            self.couples.push(Couple {
                nest,
                parents: [None; 2],
                expects: None,
            });
        }
        let free = self
            .couple(nest)
            .filter(|couple| !couple.parents.contains(&Some(pet)))
            .and_then(|couple| couple.parents.iter_mut().find(|parent| parent.is_none()));
        if let Some(free) = free {
            *free = Some(pet);
        }
        self.count_nests();
    }

    pub(super) fn move_out(&mut self, nest: ItemId, pet: PetId) {
        for parent in self.couple(nest).into_iter().flat_map(|c| &mut c.parents) {
            if *parent == Some(pet) {
                *parent = None;
            }
        }
        self.count_nests();
    }

    /// Whether a pet is in some nest.
    fn is_nested(&self, pet: PetId) -> bool {
        self.couples
            .iter()
            .any(|couple| couple.parents.contains(&Some(pet)))
    }

    /// Sees which nests have no room.
    fn count_nests(&mut self) {
        let full = self.couples.iter().filter(|couple| couple.is_full());
        self.full_nests = full.map(|couple| couple.nest).collect();
    }
}

impl Companion {
    /// Is in a nest now, and waits for another.
    pub(super) fn settle_in(&mut self, nest: ItemId, scene: &mut Scene<'_>) {
        scene.ground.move_in(nest, self.pet.id);
        self.turn_to(Some(Doing::InNest));
        if scene.ground.is_full(nest) {
            scene.news.push(News::Paired(nest));
        }
    }

    /// Goes to a nest to breed, because its owner says so. Whoever says so hears why not.
    pub(super) fn go_breed(&mut self, speaker: Speaker, scene: &mut Scene<'_>) -> bool {
        if self.pet.owner.id != speaker.user {
            return false;
        }
        self.unit.stop();
        match self.free_nest(scene) {
            Ok(nest) if self.go_to(nest, scene) => {
                self.turn_to(Some(Doing::Breeding));
                self.say(Vocal::Happy, scene);
                true
            }
            Ok(_) => {
                scene
                    .news
                    .push(News::NoNest(speaker.visit, NoNest::OutOfReach));
                false
            }
            Err(why) => {
                scene.news.push(News::NoNest(speaker.visit, why));
                false
            }
        }
    }

    /// The first nest for its kind that has room.
    fn free_nest(&self, scene: &Scene<'_>) -> Result<ItemId, NoNest> {
        let kind = self.pet.species.name.to_lowercase();
        let (mut any, mut suitable, mut free) = (false, false, None);
        for item in scene.ground.arrangement.floor_items() {
            let item = &item.item;
            if item.definition.kind.nature != Nature::ForPets(PetFixture::Breeding) {
                continue;
            }
            any = true;
            if item.definition.name.to_lowercase().contains(&kind) {
                suitable = true;
                if free.is_none() && !scene.ground.is_full(item.id) {
                    free = Some(item.id);
                }
            }
        }
        if !any {
            Err(NoNest::Nowhere)
        } else if scene.ground.is_nested(self.pet.id) {
            Err(NoNest::InOneAlready)
        } else if !suitable {
            Err(NoNest::NoneSuitable)
        } else {
            free.ok_or(NoNest::Full)
        }
    }
}

impl<C: Client> Room<C> {
    /// Sees who has left which nest, and whose young has come.
    pub(in crate::room) fn run_nests(&mut self, cycles: u32) {
        if self.ground.couples.is_empty() {
            return;
        }
        let companions = &self.companions;
        let is_in = |pet: PetId, nest: ItemId| {
            let pet = companions.iter().find(|companion| companion.pet.id == pet);
            pet.is_some_and(|pet| pet.using == Some(nest))
        };
        let mut born = Vec::new();
        for couple in &mut self.ground.couples {
            for parent in &mut couple.parents {
                *parent = parent.filter(|&pet| is_in(pet, couple.nest));
            }
            if let Some((left, _)) = &mut couple.expects
                && left.pass(cycles)
            {
                born.extend(couple.expects.take());
            }
        }
        let spending = &self.spending;
        self.ground.couples.retain(|couple| {
            couple.parents.iter().any(Option::is_some)
                || couple.expects.is_some()
                || spending.contains(&couple.nest)
        });
        self.ground.count_nests();
        for (_, litter) in born {
            self.ledger.enter(Entry::Pet(PetEntry::Bred(litter)));
        }
    }

    fn parents(&self, nest: ItemId) -> [Option<&Pet>; 2] {
        let couple = self.ground.couples.iter().find(|c| c.nest == nest);
        let parents = couple.map_or([None; 2], |couple| couple.parents);
        parents.map(|parent| Some(&self.companion(parent?)?.pet))
    }

    /// There are two in a nest. Their owners are asked for a name if anything can come of it.
    pub(super) fn pair_up(&mut self, nest: ItemId) {
        let [Some(one), Some(two)] = self.parents(nest) else {
            return;
        };
        let visits = [one, two].map(|pet| self.visit_by(pet.owner.id));
        let young = one.species.young.as_ref();
        let ([Some(first), Some(second)], true, Some(young)) =
            (visits, one.species.number == two.species.number, young)
        else {
            self.free_couple(nest);
            return;
        };
        let packet = pet_packet::breeding(nest, [one, two], young);
        self.set_nest(nest, ASKING);
        if let Some(packet) = self.sound(packet) {
            let mut asked = vec![first];
            asked.extend(Some(second).filter(|&second| second != first));
            for visitor in self.visitors.iter().filter(|v| asked.contains(&v.visit)) {
                visitor.client.send(&packet);
            }
        }
    }

    fn set_nest(&mut self, nest: ItemId, state: &str) {
        self.ground.arrangement.set_state(nest, state.to_owned());
        self.show_anew(nest);
    }

    /// Lets both go wherever they like again.
    fn free_couple(&mut self, nest: ItemId) {
        self.ground.couples.retain(|couple| couple.nest != nest);
        self.ground.count_nests();
        for companion in &mut self.companions {
            if companion.using == Some(nest) {
                companion.using = None;
                companion.turn_to(Some(Doing::Free));
            }
        }
    }

    /// Somebody wants something with what is in a nest.
    pub(in crate::room) fn order_nest(&mut self, visit: VisitId, nest: ItemId, order: NestOrder) {
        let item = self.ground.arrangement.floor_item(nest);
        let is_nest = |nature| nature == Nature::ForPets(PetFixture::Breeding);
        let Some(item) = item.filter(|item| is_nest(item.item.definition.kind.nature)) else {
            return;
        };
        let owner = item.item.owner.id;
        self.run_nests(0);
        match order {
            NestOrder::Name(wish) => {
                let answer = match self.expect_young(visit, nest, wish) {
                    Ok(litter) => {
                        let expects = Some((Countdown::of(TAKES), Box::new(litter)));
                        if let Some(couple) = self.ground.couple(nest) {
                            couple.expects = expects;
                        }
                        self.spending.push(nest);
                        NestAnswer::Done
                    }
                    Err(why) => why,
                };
                self.tell_one(visit, pet_packet::nest_answered(nest, answer));
                if answer == NestAnswer::Done {
                    self.set_nest(nest, EXPECTING);
                }
            }
            NestOrder::Stop => self.stop_breeding(visit, nest, owner),
        }
    }

    /// Decides what young there is to be, if there can be any.
    fn expect_young(
        &mut self,
        visit: VisitId,
        nest: ItemId,
        wish: Wish,
    ) -> Result<Litter, NestAnswer> {
        let user = self.visitor(visit).map(|visitor| visitor.profile.id);
        let [Some(one), Some(two)] = self.parents(nest) else {
            return Err(NestAnswer::NoParents);
        };
        let is_theirs = [one, two].iter().any(|pet| Some(pet.owner.id) == user);
        if !wish.parents.contains(&one.id) || !is_theirs {
            return Err(NestAnswer::NoParents);
        }
        let item = self.ground.arrangement.floor_item(nest);
        let is_asking = item.is_some_and(|item| item.item.state == ASKING);
        let young = one.species.young.clone().filter(|_| is_asking);
        let Some((young, user)) = young.zip(user) else {
            return Err(NestAnswer::NoNest);
        };
        if !wish.is_fine {
            return Err(NestAnswer::BadName);
        }
        let levels = [one.level(), two.level()];
        let breed = odds::breed(levels, &mut self.chance);
        let kind = item_name(self, nest);
        Ok(Litter {
            visit,
            user,
            nest,
            kind,
            name: wish.name,
            species: young.species,
            breed,
            rarity: young.rarity(breed),
            licence: wish.licence,
        })
    }

    /// Somebody does not want the young that two could have.
    fn stop_breeding(&mut self, visit: VisitId, nest: ItemId, owner: i32) {
        let Some(user) = self.visitor(visit).map(|visitor| visitor.profile.id) else {
            return;
        };
        let owners = self.parents(nest).map(|pet| pet.map(|pet| pet.owner.id));
        if (!owners.contains(&Some(user)) && owner != user) || self.is_being_used_up(nest) {
            return;
        }
        self.set_nest(nest, EMPTY);
        let done = || pet_packet::nest_answered(nest, NestAnswer::Done);
        self.tell_one(visit, done());
        let [first, second] = owners.map(|owner| owner.filter(|&owner| owner != user));
        for other in first.into_iter().chain(second.filter(|_| second != first)) {
            if let Some(other) = self.visit_by(other) {
                self.tell_one(other, done());
            }
        }
        let [one, _] = owners;
        if one.is_some() {
            self.tell_one(visit, pet_packet::parcel_named(nest, Ok(()), ""));
        }
        if let Some(other) = second.and_then(|other| self.visit_by(other)) {
            self.tell_one(other, pet_packet::parcel_named(nest, Ok(()), ""));
        }
        self.free_couple(nest);
    }

    /// The hotel has written down what was to come of a nest. `None` is nothing: the nest stays, and is empty.
    pub(in crate::room) fn have_young(&mut self, litter: &Litter, young: Option<Pet>) {
        let nest = litter.nest;
        let known = self.spending.len();
        self.spending.retain(|&other| other != nest);
        let was = self.ground.arrangement.floor_item(nest).cloned();
        let was = was.filter(|_| self.spending.len() < known);
        self.free_couple(nest);
        let Some(young) = young else {
            self.set_nest(nest, EMPTY);
            return;
        };
        let is_full =
            self.companions.len() >= self.settings.pets.limit && !litter.licence.without_limit;
        let is_here = self.visitor(litter.visit).is_some();
        match &was {
            Some(was) if is_here && !is_full => {
                self.bring_out(young, (was.position, was.z, Direction::North));
            }
            _ => self
                .ledger
                .enter(Entry::Pet(PetEntry::MovedOut(Box::new(young)))),
        }
        if was.is_some() {
            self.take_out(nest);
        }
    }
}

/// What a nest is called in the catalogue.
fn item_name<C>(room: &Room<C>, nest: ItemId) -> String {
    let nest = room.ground.arrangement.floor_item(nest);
    nest.map_or_else(String::new, |nest| nest.item.definition.name.clone())
}
