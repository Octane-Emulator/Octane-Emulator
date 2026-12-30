//! Looking after monster plants: treating them, giving them something, breeding two of them and making compost of one.

use super::companion::{Companion, Scene};
use super::monster::{GROWS_FOR, Growth, MonsterPlant};
use super::packet::{self as pet_packet, Courted};
use super::{Grooming, PetEntry, PetId, Seedling};
use crate::floor::Direction;
use crate::furniture::{ItemId, packet as furniture_packet};
use crate::room::Room;
use crate::room::clock::seconds;
use crate::room::feat::Step;
use crate::room::ledger::Entry;
use crate::room::visitor::{Client, VisitId};
use crate::walking::Status;
use crate::wall_clock::now;

/// How much happier it makes a plant to be looked after, and what it learns from that.
const CHEERED: i32 = 10;
const LEARNT: i32 = 10;
/// For how many cycles somebody may say yes to breeding their plant, and after how many both hear that it is too late.
const STANDS_FOR: u32 = seconds(60);
const ENDS_AFTER: u32 = seconds(61);
/// How rare both have to be for their seeds to be of the rare kind now and then.
const RARE: i32 = 8;

/// Something somebody does for a plant of theirs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gardening {
    /// They give it water.
    Water,
    /// They give it light.
    Light,
    /// They let anybody ask to breed theirs with it, or nobody any more.
    OpenOrClose,
    /// They make compost of it, as it is dead.
    Compost,
}

/// Something somebody wants with two plants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Courting {
    /// To breed them, or to ask whoever has the other.
    Ask,
    /// Not to, after all.
    Refuse,
    /// To say yes.
    Accept,
}

/// Which seeds the hotel has for those whose plants breed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seeds {
    /// Whether it has common ones.
    pub common: bool,
    /// Whether it has rare ones.
    pub rare: bool,
}

/// Somebody has been asked whether their plant may breed with another.
#[derive(Debug, Clone, Copy)]
pub(in crate::room) struct Courtship {
    /// The plant that was asked for.
    asked: PetId,
    /// Whose it is.
    owner: i32,
    /// The plant it is to breed with, and who asked.
    with: PetId,
    by: i32,
    /// How many cycles ago.
    ago: u32,
}

/// What does something to a plant, by its name in the catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Potion {
    /// It brings a dead one back.
    Revival,
    /// It makes one grow.
    Fertiliser,
    /// It lets one breed again.
    Rebreeding,
}

impl Potion {
    /// What a piece of furniture of this name does to a plant, if it does anything to this one.
    fn of(name: &str, plant: &MonsterPlant, now: i64) -> Option<Self> {
        let is = |other: &str| name.eq_ignore_ascii_case(other);
        if is("mnstr_revival") {
            return plant.is_dead(now).then_some(Self::Revival);
        }
        if is("mnstr_fert") {
            return (!plant.is_grown()).then_some(Self::Fertiliser);
        }
        let suits = match plant.rarity() {
            ..=5 => "mnstr_rebreed",
            6..=8 => "mnstr_rebreed_2",
            _ => "mnstr_rebreed_3",
        };
        let may = plant.is_grown() && !plant.may_breed && !plant.is_dead(now);
        (may && name.starts_with("mnstr_rebreed") && is(suits)).then_some(Self::Rebreeding)
    }

    /// The face a plant makes of it.
    const fn face(self) -> &'static str {
        match self {
            Self::Revival => "rev",
            Self::Fertiliser => "spd",
            Self::Rebreeding => "reb",
        }
    }
}

/// What a plant is seen doing that has grown so far.
const fn growing(stage: i32) -> Option<Status> {
    Some(match stage {
        1 => Status::Grow1,
        2 => Status::Grow2,
        3 => Status::Grow3,
        4 => Status::Grow4,
        5 => Status::Grow5,
        6 => Status::Grow6,
        7 => Status::Grow7,
        _ => return None,
    })
}

impl Companion {
    /// Sees how far a plant is.
    pub(super) fn grow(&mut self, scene: &mut Scene<'_>) {
        let born = self.pet.born;
        let Some(plant) = self.pet.plant_mut() else {
            return;
        };
        let (growth, stage) = (plant.grow(born, scene.now), plant.stage);
        match growth {
            Growth::Dead(is_news) => {
                self.unit.keep_statuses(|status| status == Status::Rip);
                if self.unit.status(Status::Rip).is_none() {
                    self.unit.set_status(Status::Rip, "");
                }
                if is_news {
                    scene.news.push(super::companion::News::Died);
                }
                return;
            }
            Growth::Same => {}
            Growth::Sprouts => {
                self.unit.keep_statuses(|_| false);
                if let Some(status) = growing(stage) {
                    self.unit.set_status(status, "");
                }
                scene.news.push(super::companion::News::Sprouted);
            }
            Growth::Grown => scene.news.push(super::companion::News::Sprouted),
        }
        if scene.chance.below(1_000) < 10 {
            self.show_feelings(scene);
        }
    }
}

impl<C: Client> Room<C> {
    /// Somebody does something for a plant of theirs.
    pub(in crate::room) fn garden(&mut self, visit: VisitId, id: PetId, what: Gardening) {
        let user = self.visitor(visit).map(|visitor| visitor.profile.id);
        let Some((user, pet)) = user.zip(self.pet_mut(id)) else {
            return;
        };
        let (now, owner) = (now(), pet.owner.id);
        let Some(plant) = pet.plant_mut().filter(|_| owner == user) else {
            return;
        };
        match what {
            Gardening::Water | Gardening::Light => {
                if !plant.is_thirsty(now) {
                    return;
                }
                plant.renew(now);
                pet.cheer(CHEERED);
                self.write_down_pet(id);
                self.show_plant(id);
                let kind = i32::from(what == Gardening::Light);
                self.tell(pet_packet::supplemented(id, user, kind));
            }
            Gardening::OpenOrClose => {
                if plant.is_breedable(now) {
                    plant.is_public = !plant.is_public;
                    self.write_down_pet(id);
                    self.show_plant(id);
                }
            }
            Gardening::Compost => {
                if plant.is_dead(now)
                    && let Some(gone) = self.see_off(id)
                {
                    self.ledger
                        .enter(Entry::Pet(PetEntry::Composted(visit, Box::new(gone))));
                }
            }
        }
    }

    /// Somebody has come up to a plant to treat it. That costs them nothing, and it does not have to be theirs.
    pub(super) fn treat_plant(&mut self, visit: VisitId, id: PetId) {
        let user = self.visitor(visit).map(|visitor| visitor.profile.id);
        let Some((user, pet)) = user.zip(self.pet_mut(id)) else {
            return;
        };
        let now = now();
        let Some(plant) = pet.plant_mut().filter(|plant| plant.is_thirsty(now)) else {
            return;
        };
        plant.renew(now);
        pet.cheer(CHEERED);
        // It learns, but it does not get any further by that.
        pet.experience = pet.experience.saturating_add(LEARNT);
        self.feat(user, "MonsterPlantTreater", Step::By(5));
        if let Some(companion) = self.companion(id) {
            self.tell(pet_packet::learnt(id, companion.unit.id(), LEARNT));
        }
        self.write_down_pet(id);
        self.show_plant(id);
        if let Some(companion) = self.companion(id) {
            self.tell(pet_packet::scratched(&companion.pet));
        }
    }

    /// Somebody uses something on a plant, which is gone then.
    pub(super) fn nurse(&mut self, visit: VisitId, id: PetId, with: Grooming) {
        let user = self.visitor(visit).map(|visitor| visitor.profile.id);
        let item = match &with {
            Grooming::With(item) => {
                let item = self.ground.arrangement.item(*item);
                item.filter(|item| !self.is_going(item.id))
            }
            Grooming::WithOwn(item) => Some(&**item),
            Grooming::Ride | Grooming::Unsaddle(_) | Grooming::OpenOrClose => return,
        };
        let is_theirs = |owner: i32| Some(owner) == user;
        let item = item.filter(|item| is_theirs(item.owner.id) && !item.is_borrowed());
        let pet = self.companion(id).map(|companion| &companion.pet);
        let plant = pet
            .filter(|pet| is_theirs(pet.owner.id))
            .and_then(super::Pet::plant);
        let potion = item
            .zip(plant)
            .and_then(|(item, plant)| Potion::of(&item.definition.name, plant, now()));
        let Some((potion, user)) = potion.zip(user) else {
            if let Grooming::WithOwn(item) = with {
                self.ledger.enter(Entry::Refused(visit, item.id));
            }
            return;
        };

        self.apply(id, potion);
        match with {
            Grooming::WithOwn(item) => {
                self.ledger
                    .enter(Entry::Pet(PetEntry::WornOut(visit, item.id)));
                self.ledger.enter(Entry::Discarded(item.id));
            }
            Grooming::With(item) => {
                self.remove(item, furniture_packet::floor_item_removed);
                self.ledger.enter(Entry::Discarded(item));
            }
            _ => {}
        }
        self.tell_where_pet_is(id);
        self.show_plant(id);
        if let Some(companion) = self.companions.iter_mut().find(|c| c.pet.id == id) {
            companion.unit.clear_status(Status::Gesture);
        }
        if potion == Potion::Revival {
            self.feat(user, "MonsterPlantHealer", Step::By(1));
        }
    }

    fn apply(&mut self, id: PetId, potion: Potion) {
        self.with_companion(id, |companion, scene| {
            if potion == Potion::Fertiliser {
                companion.pet.born = companion.pet.born.saturating_sub(GROWS_FOR);
            }
            companion.unit.keep_statuses(|_| false);
            companion.unit.set_status(Status::Gesture, potion.face());
            let now = scene.now;
            let Some(plant) = companion.pet.plant_mut() else {
                return;
            };
            match potion {
                Potion::Revival => {
                    plant.renew(now);
                    plant.has_died = false;
                }
                Potion::Rebreeding => plant.may_breed = true,
                Potion::Fertiliser => {
                    companion.grow(scene);
                    let stage = companion.pet.plant().map_or(0, |plant| plant.stage);
                    companion.unit.set_status(Status::Gesture, potion.face());
                    if let Some(status) = growing(stage) {
                        companion.unit.set_status(status, "");
                    }
                }
            }
        });
        self.write_down_pet(id);
    }

    /// Tells everybody what can be done with a plant now.
    pub(super) fn show_plant(&self, id: PetId) {
        if let Some(companion) = self.companion(id) {
            let unit = companion.unit.id();
            self.tell(pet_packet::pleased(&companion.pet, unit, now()));
        }
    }

    /// A seed has been planted, and this has come of it. `None` is nothing: the seed stays what it was.
    pub(in crate::room) fn sprout(&mut self, seed: ItemId, plant: Option<super::Pet>) {
        let known = self.spending.len();
        self.spending.retain(|&other| other != seed);
        let Some(plant) = plant else {
            return;
        };
        let was = self.ground.arrangement.floor_item(seed).cloned();
        let Some(was) = was.filter(|_| self.spending.len() < known) else {
            // It is nowhere to come out of.
            self.ledger
                .enter(Entry::Pet(PetEntry::MovedOut(Box::new(plant))));
            return;
        };
        let id = plant.id;
        self.do_away_with(seed);
        self.bring_out(plant, (was.position, was.z, Direction::North));
        self.with_companion(id, Companion::grow);
        self.tell_where_pet_is(id);
    }

    /// Somebody wants to breed two plants, of which one is theirs, or to be asked for that no more.
    pub(in crate::room) fn court(
        &mut self,
        visit: VisitId,
        pets: [PetId; 2],
        wish: Courting,
        seeds: Seeds,
    ) {
        let now = now();
        let Some(user) = self.visitor(visit).map(|visitor| visitor.profile.id) else {
            return;
        };
        let [one, two] = pets;
        let look = |id| {
            let pet = &self.companion(id)?.pet;
            let plant = pet.plant().filter(|plant| plant.is_breedable(now))?;
            Some((id, pet.owner.id, plant.is_public))
        };
        let Some((one, two)) = look(one).zip(look(two)).filter(|_| one != two) else {
            return;
        };
        let [has_one, has_two] = [one, two].map(|(_, owner, _)| owner == user);
        if !has_one && !has_two {
            return;
        }
        let answers = wish != Courting::Ask && self.are_courting(one.0, two.0);
        let is_open = |(_, _, is_public): (PetId, i32, bool), is_theirs| is_theirs || is_public;
        if !answers && (!is_open(one, has_one) || !is_open(two, has_two)) {
            return;
        }
        let (mine, theirs) = if has_one { (one, two) } else { (two, one) };
        let (mine, theirs) = ((mine.0, mine.1), (theirs.0, theirs.1));
        match wish {
            Courting::Ask => self.ask_to_breed(visit, mine, theirs, seeds),
            Courting::Refuse => self.refuse_to_breed(visit, mine.0, theirs),
            Courting::Accept => self.agree_to_breed(visit, mine.0, theirs.0, seeds),
        }
    }

    /// What was asked for a plant, unless that is too long ago.
    fn courtship_on(&self, asked: PetId) -> Option<Courtship> {
        let mut all = self.courtships.iter();
        all.find(|courtship| courtship.asked == asked && courtship.ago <= STANDS_FOR)
            .copied()
    }

    fn are_courting(&self, one: PetId, two: PetId) -> bool {
        let is_with = |asked, with| self.courtship_on(asked).is_some_and(|c| c.with == with);
        is_with(one, two) || is_with(two, one)
    }

    fn tell_courted(&self, user: i32, how: Courted) {
        if let Some(visit) = self.visit_by(user) {
            self.tell_one(visit, pet_packet::courted(how));
        }
    }

    fn ask_to_breed(
        &mut self,
        visit: VisitId,
        (mine, user): (PetId, i32),
        (theirs, owner): (PetId, i32),
        seeds: Seeds,
    ) {
        if owner == user {
            self.breed_plants(mine, theirs, seeds);
            return;
        }
        if self.visit_by(owner).is_none() {
            self.tell_one(visit, pet_packet::courted(Courted::Off));
            return;
        }
        let before = self.courtship_on(theirs);
        self.courtships
            .retain(|courtship| courtship.asked != theirs);
        self.courtships.push(Courtship {
            asked: theirs,
            owner,
            with: mine,
            by: user,
            ago: 0,
        });
        if let Some(before) = before.filter(|before| before.by != user) {
            self.tell_courted(before.by, Courted::Off);
        }
        self.tell_courted(owner, Courted::Asked(theirs, mine));
    }

    fn refuse_to_breed(&mut self, visit: VisitId, mine: PetId, (theirs, owner): (PetId, i32)) {
        let asked = if self.courtship_on(mine).is_some() {
            mine
        } else {
            theirs
        };
        let found = self.courtships.iter().position(|c| c.asked == asked);
        if let Some(found) = found {
            let courtship = self.courtships.remove(found);
            self.tell_courted(courtship.by, Courted::Off);
            self.tell_courted(owner, Courted::Off);
            self.tell_one(visit, pet_packet::courted(Courted::Off));
        }
    }

    fn agree_to_breed(&mut self, visit: VisitId, mine: PetId, theirs: PetId, seeds: Seeds) {
        let courtship = self.courtship_on(mine);
        let Some(courtship) = courtship.filter(|courtship| courtship.with == theirs) else {
            return;
        };
        self.courtships.retain(|courtship| courtship.asked != mine);
        if self.visit_by(courtship.by).is_none() {
            self.tell_one(visit, pet_packet::courted(Courted::Off));
            return;
        }
        self.tell_courted(courtship.by, Courted::On);
        self.tell_one(visit, pet_packet::courted(Courted::On));
        self.breed_plants(theirs, mine, seeds);
    }

    /// Two plants breed, which each does once. Whoever has one of them gets a seed, if they are here.
    fn breed_plants(&mut self, one: PetId, two: PetId, seeds: Seeds) {
        let rarity = |id: PetId| {
            let plant = self.companion(id).and_then(|c| c.pet.plant());
            plant.map_or(0, MonsterPlant::rarity)
        };
        let rarities = [one, two].map(rarity);
        let sum: i32 = rarities.iter().sum();
        let is_rare = rarities.iter().all(|&rarity| rarity >= RARE)
            && usize::try_from(sum).is_ok_and(|sum| self.chance.below(100) <= sum)
            && seeds.rare;
        if !is_rare && !seeds.common {
            tracing::error!(room = %self.id, "plants do not breed: the hotel has no seeds");
            return;
        }
        for id in [one, two] {
            if let Some(plant) = self.pet_mut(id).and_then(super::Pet::plant_mut) {
                plant.may_breed = false;
                plant.is_public = false;
            }
            self.write_down_pet(id);
        }
        self.show_plant(two);
        self.show_plant(one);
        for id in [one, two] {
            if let Some(companion) = self.companions.iter_mut().find(|c| c.pet.id == id) {
                companion.unit.set_status(Status::Gesture, "reb");
            }
            self.tell_where_pet_is(id);
            if let Some(companion) = self.companions.iter_mut().find(|c| c.pet.id == id) {
                companion.unit.clear_status(Status::Gesture);
            }
        }

        let owners = [one, two].map(|id| self.companion(id).map(|c| c.pet.owner.clone()));
        let [first, second] = owners.map(|o| o.filter(|o| self.visit_by(o.id).is_some()));
        let second = second.filter(|second| {
            let one = self.companion(one).map(|c| c.pet.owner.id);
            one != Some(second.id)
        });
        let [of_one, of_two] = rarities;
        let seedling = |owner, rarity| {
            Some(Seedling {
                owner: owner?,
                rarity,
                is_rare,
            })
        };
        let sown = [seedling(first, of_one), seedling(second, of_two)];
        self.ledger
            .enter(Entry::Pet(PetEntry::Sown(Box::new(sown))));
    }

    /// Has those hear who were asked for their plant, or asked for another, that it is too late.
    pub(in crate::room) fn run_courtships(&mut self, cycles: u32) {
        for courtship in &mut self.courtships {
            courtship.ago = courtship.ago.saturating_add(cycles);
        }
        let is_over = |courtship: &Courtship| courtship.ago >= ENDS_AFTER;
        let over: Vec<Courtship> = self.courtships.iter().copied().filter(is_over).collect();
        self.courtships.retain(|courtship| !is_over(courtship));
        for courtship in over {
            self.tell_courted(courtship.by, Courted::Off);
            self.tell_courted(courtship.owner, Courted::Off);
        }
    }
}
