//! Pets that come and go: plants from seeds, the young of two in a nest, and those that retire.

use polaris_game::furniture::{FloorItem, Item};
use polaris_game::room::pet::packet::{self, Retirement, SeedShown};
use polaris_game::room::pet::{
    Courting, Litter, Lodging, NestOrder, PetEntry, Seedling, Seeds, Wish,
};
use polaris_game::{Command, ItemId, Pet, PetId, VisitId};
use polaris_net::ConnectionId;

use super::ledger::MOVABLES;
use super::pets::placing_licence;
use super::{Hotel, Moment};
use crate::achievement::Step;
use crate::furniture::Article;
use crate::furniture::packet::{items_are_new, out_of_date};
use crate::pet::records::{Farewell, Planting, Yield};
use crate::pet::sprouting;
use crate::prize::luck;
use crate::purse::{Booking, Currency};
use crate::room::occupant::Occupant;
use crate::store::StoreError;

/// What two plants bring forth, by their names in the catalogue: a common seed, and a rare one.
const SEEDS: [&str; 2] = ["mnstr_seed", "mnstr_seed_rare"];
/// What is left of a dead plant.
const COMPOST: &str = "mnstr_compost";
/// How the names of nests begin. What follows is the animal.
const NEST: &str = "pet_breeding_";
/// What the money for a pet that retires is written down as.
const RETIREMENT: &str = "pets.retirement";

impl Hotel {
    /// What seeds there are for whoever has plants that breed.
    fn seed(&self, is_rare: bool) -> Option<&Article> {
        let [common, rare] = self.house.pets.seeds;
        let [name, rare_name] = SEEDS;
        let (id, name) = if is_rare {
            (rare, rare_name)
        } else {
            (common, name)
        };
        self.catalogue
            .article(id)
            .or_else(|| self.catalogue.called(name))
    }

    /// Somebody wants something with two plants.
    pub(super) fn court_plants(&self, id: ConnectionId, plants: [PetId; 2], wish: Courting) {
        let seeds = Seeds {
            common: self.seed(false).is_some(),
            rare: self.seed(true).is_some(),
        };
        self.act(id, |visit| Command::Court(visit, plants, wish, seeds));
    }

    /// Somebody calls the young of two in a nest something.
    pub(super) fn name_young(
        &self,
        id: ConnectionId,
        nest: ItemId,
        name: &str,
        parents: [PetId; 2],
    ) {
        let Some(guest) = self.guest(id) else { return };
        let account = &guest.account;
        let censor = |name: &str| self.editor.censor_for(name, account);
        let name = crate::navigator::trimmed(name);
        let wish = Wish {
            name: name.to_owned(),
            is_fine: self.house.pets.check_name(name, censor).is_ok(),
            parents,
            licence: placing_licence(&account.rank),
        };
        self.act(id, |visit| {
            Command::Nest(visit, nest, NestOrder::Name(wish))
        });
    }

    /// Something has become of a plant, or of two in a nest.
    pub(super) fn has_flourished(&mut self, room: i32, entry: PetEntry, now: Moment) {
        match entry {
            PetEntry::Planted(visit, seed) => {
                let id = self.visits.get(&visit).map(|visit| visit.id);
                if let Some(guest) = id.and_then(|id| self.guest(id)) {
                    let licence = placing_licence(&guest.account.rank);
                    let end = polaris_game::End::Plant(licence.without_limit);
                    self.tell_room(room, Command::UseUp(visit, seed, end));
                }
            }
            PetEntry::Composted(visit, plant) => self.compost(room, visit, *plant),
            PetEntry::Sown(seeds) => self.hand_out_seeds(*seeds),
            PetEntry::Bred(litter) => self.have_born(room, *litter, now),
            _ => {}
        }
    }

    /// A seed is planted, and nothing is in the way of that.
    pub(super) fn plant(&self, room: i32, seed: &Item, now: Moment) {
        let planting = Planting {
            seed: seed.id.get(),
            owner: seed.owner.id,
            plant: sprouting(&seed.state, now.seconds(), &mut luck()),
            now: now.seconds(),
        };
        let (fauna, item) = (self.fauna.clone(), seed.id);
        self.ask_then(
            MOVABLES,
            move |store| store.plant_seed(&planting, &fauna),
            move |hotel, plant, _| {
                let plant = plant.unwrap_or_else(|error| {
                    tracing::error!(item = item.get(), %error, "a seed is not planted");
                    None
                });
                let fresh = plant.clone();
                let back = Command::Sprout(item, plant.map(Box::new));
                hotel.take_young(room, back, fresh);
            },
        );
    }

    /// Tells a room of a pet that is there now, or has whoever it belongs to keep it when the room is closed.
    fn take_young(&mut self, room: i32, news: Command<Occupant>, young: Option<Pet>) {
        if self.open.contains_key(&room) {
            return self.tell_room(room, news);
        }
        if let Some(young) = young
            && let Some(session) = self.session_of(young.owner.id)
        {
            session.send(packet::added(&young));
            if let Some(guest) = session.guest() {
                guest.pets.add(young);
            }
        }
    }

    /// A dead plant is made into compost, which stays where it was.
    fn compost(&self, room: i32, visit: VisitId, plant: Lodging) {
        let article = self.catalogue.called(COMPOST);
        let article = article.map(|article| article.definition.id);
        let (position, z, rotation) = (plant.position, plant.height, plant.facing);
        self.ask_then(
            MOVABLES,
            move |store| store.compost(room, &plant, article),
            move |hotel, compost, now| {
                let compost = compost.unwrap_or_else(|error| {
                    tracing::error!(?visit, %error, "a plant is not made into compost");
                    None
                });
                let compost = compost.into_iter().collect();
                let compost = hotel.catalogue.items(compost, now.seconds());
                hotel
                    .studio
                    .show(compost.iter().map(|item| &item.definition));
                for item in compost {
                    let laid = FloorItem {
                        item,
                        position,
                        rotation,
                        z,
                    };
                    hotel.tell_room(room, Command::LeaveCompost(Box::new(laid)));
                }
            },
        );
    }

    /// Two plants have bred, and whoever is there gets a seed of theirs.
    fn hand_out_seeds(&mut self, seeds: [Option<Seedling>; 2]) {
        let owners = seeds.iter().flatten();
        let owners: Vec<i32> = owners.map(|seed| seed.owner.id).collect();
        for user in &owners {
            self.achieve(*user, "MonsterPlantBreeder", Step::By(5));
        }
        let yields: Vec<Yield> = seeds
            .iter()
            .flatten()
            .filter_map(|seedling| {
                Some(Yield {
                    user: seedling.owner.id,
                    article: self.seed(seedling.is_rare)?.definition.id,
                    state: seedling.rarity.saturating_add(1).to_string(),
                })
            })
            .collect();
        self.ask_then(
            MOVABLES,
            move |store| store.harvest(&yields),
            move |hotel, harvest, now| match harvest {
                Ok(harvest) => {
                    let harvest = hotel.catalogue.items(harvest, now.seconds());
                    hotel.show_seeds(seeds, harvest);
                }
                Err(error) => tracing::error!(?owners, %error, "nobody gets their seeds"),
            },
        );
    }

    /// They have them, and both see what the other got.
    fn show_seeds(&mut self, seeds: [Option<Seedling>; 2], harvest: Vec<Item>) {
        self.studio
            .show(harvest.iter().map(|item| &item.definition));
        let shown = seeds.map(|seedling| {
            let seedling = seedling?;
            let item = harvest
                .iter()
                .find(|item| item.owner.id == seedling.owner.id)?;
            Some(SeedShown {
                item: item.id,
                sprite: item.definition.sprite,
                name: item.definition.name.clone(),
                owner: seedling.owner,
                rarity: seedling.rarity,
                is_rare: seedling.is_rare,
            })
        });
        let mut owners = Vec::new();
        for item in harvest {
            let Some(&id) = self.connections.get(&item.owner.id) else {
                continue;
            };
            self.tell(id, items_are_new([item.id].into_iter()));
            self.tell(id, out_of_date());
            if let Some(guest) = self.guest_mut(id) {
                guest.furniture.add(item);
            }
            owners.push(id);
        }
        for id in owners {
            self.tell(id, packet::seeds(&shown));
        }
    }

    /// Two have a young one.
    fn have_born(&self, room: i32, litter: Litter, now: Moment) {
        let (fauna, asked) = (self.fauna.clone(), litter.clone());
        let at = now.seconds();
        self.ask_then(
            MOVABLES,
            move |store| store.deliver(&asked, &fauna, at),
            move |hotel, young, _| {
                let young = young.unwrap_or_else(|error| {
                    tracing::error!(user = litter.user, %error, "there is no young one");
                    None
                });
                hotel.is_delivered_of(room, litter, young);
            },
        );
    }

    fn is_delivered_of(&mut self, room: i32, litter: Litter, young: Option<Pet>) {
        let (user, rarity) = (litter.user, litter.rarity);
        let goal = breeder_of(&litter.kind);
        let news = Command::Born(Box::new(litter), young.clone().map(Box::new));
        let id = young.as_ref().map(|young| young.id);
        self.take_young(room, news, young);
        let Some((pet, &id)) = id.zip(self.connections.get(&user)) else {
            return;
        };
        self.tell(id, packet::born(pet, rarity));
        if let Some(goal) = goal {
            self.achieve(user, &goal, Step::By(1));
        }
    }

    /// A client wants to know what it costs to have a pet retire.
    pub(super) fn tell_retirement_price(&self, id: ConnectionId) {
        self.tell(id, packet::retirement_price(self.house.pets.retirement));
    }

    /// Somebody has a pet of theirs retire. There is no way back.
    pub(super) fn retire_pet(&mut self, id: ConnectionId, pet: PetId) {
        let Some(price) = self.house.pets.retirement else {
            return self.tell(id, packet::retired(pet, Retirement::NotOffered));
        };
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let user = guest.account.id;
        let Some(theirs) = guest.pets.discard(pet) else {
            return self.tell(id, packet::retired(pet, Retirement::NotYours));
        };
        let due = (price > 0)
            .then(|| Booking::grant(user, Currency::CREDITS, price.saturating_neg(), RETIREMENT));
        self.ask_then(
            MOVABLES,
            move |store| store.retire(user, pet, due.as_ref()),
            move |hotel, farewell, _| hotel.has_retired(user, theirs, &farewell),
        );
    }

    fn has_retired(&mut self, user: i32, pet: Pet, farewell: &Result<Farewell, StoreError>) {
        let how = match farewell {
            Ok(Farewell::Gone(_)) => Retirement::Done,
            Ok(Farewell::TooDear) => Retirement::TooDear,
            Ok(Farewell::Unknown) => Retirement::Failed,
            Err(error) => {
                tracing::error!(user, pet = pet.id.get(), %error, "a pet does not retire");
                Retirement::Failed
            }
        };
        let Some(&id) = self.connections.get(&user) else {
            return;
        };
        let number = pet.id;
        if let Ok(Farewell::Gone(paid)) = farewell {
            if let Some(line) = paid {
                if let Some(guest) = self.guest_mut(id) {
                    guest.account.purse.settle(Currency::CREDITS, line);
                }
                self.tell_balance(user, Currency::CREDITS, 0);
            }
            self.tell(id, packet::removed(number));
        } else if let Some(guest) = self.guest_mut(id) {
            guest.pets.add(pet);
        }
        self.tell(id, packet::retired(number, how));
    }
}

/// What somebody gets further with who has had two breed in this nest.
fn breeder_of(nest: &str) -> Option<String> {
    let animal = nest.starts_with(NEST).then(|| nest.replace(NEST, ""))?;
    let mut letters = animal.chars();
    let first: String = letters.next()?.to_uppercase().collect();
    Some(format!("{first}{}Breeder", letters.as_str()))
}

#[cfg(test)]
mod tests {
    use super::breeder_of;

    #[test]
    fn a_nest_says_what_its_breeder_is() {
        let of = |nest| breeder_of(nest);
        assert_eq!(of("pet_breeding_dog").as_deref(), Some("DogBreeder"));
        assert_eq!(of("pet_breeding_"), None);
        assert_eq!(of("nest"), None);
    }
}
