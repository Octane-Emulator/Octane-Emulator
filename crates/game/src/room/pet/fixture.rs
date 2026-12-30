//! What pets do with furniture: sleep in a nest, eat and drink from bowls, play.
//!
//! A pet that walks onto something it has a use for stops there, and begins with it once it has
//! arrived. The reference implementation has it begin while it is still taking the step, so that the
//! clients see it glide along asleep.
//!
//! While a pet uses a toy, a tree or a trampoline, the state of the piece says so. That is put right
//! as soon as the pet is gone from it, or it from under the pet.

use super::Vocal;
use super::companion::{Companion, Doing, Later, News, Scene};
use crate::furniture::{FloorItem, ItemId, Nature, PetFixture, packet as furniture_packet};
use crate::room::Room;
use crate::room::clock::seconds;
use crate::room::gate::Caller;
use crate::room::ground::Ground;
use crate::room::ledger::Entry;
use crate::room::visitor::Client;
use crate::walking::Status;

/// How hungry or thirsty a pet has to be to walk up to a bowl and not just past it.
const HUNGRY: i32 = 35;
/// How much of its hunger a bite takes away.
const BITE: i32 = 40;
/// It bites again while it is as hungry as this.
const PECKISH: i32 = 10;
/// How much of its thirst a drink takes away.
const GULP: i32 = 75;
/// A pet this rested does not lie down in a nest it comes across.
const RESTED: i32 = 85;
/// A pet has to be more rested than this to play.
const LIVELY: i32 = 35;
/// How happy playing makes it.
const FUN: i32 = 25;
/// The shortest it plays with a toy, in cycles.
const PLAY_FOR: u32 = 5;
/// It plays for up to this many cycles longer.
const PLAY_LONGER: usize = 20;

/// The state of something no pet is playing with.
const AT_REST: &str = "0";
/// The state of something one is.
const IN_USE: &str = "1";

/// How many portions are gone from a bowl of food, or left in one of water.
fn portions(item: &FloorItem) -> i32 {
    item.item.state.parse().map_or(0, |state: i32| state.max(0))
}

/// How many portions a bowl holds.
fn holds(item: &FloorItem) -> i32 {
    item.item.definition.states.saturating_sub(1).max(1)
}

/// What use a piece of furniture is to pets.
fn fixture(item: &FloorItem) -> Option<PetFixture> {
    match item.item.definition.kind.nature {
        Nature::ForPets(fixture) => Some(fixture),
        _ => None,
    }
}

/// Whether there is something in a bowl.
pub(in crate::room) fn is_filled(item: &FloorItem) -> bool {
    match fixture(item) {
        Some(PetFixture::Food) => portions(item) < holds(item),
        Some(PetFixture::Drink) => portions(item) > 0,
        _ => true,
    }
}

impl Scene<'_> {
    fn set_state(&mut self, id: ItemId, state: &str) {
        self.ground.arrangement.set_state(id, state.to_owned());
        self.news.push(News::Used(id));
    }

    /// Something of this kind an animal has a use for, with something in it.
    fn find(&mut self, fixture_: PetFixture, companion: &Companion) -> Option<ItemId> {
        let species = &companion.pet.species;
        let found: Vec<ItemId> = self
            .ground
            .arrangement
            .floor_items()
            .filter(|item| fixture(item) == Some(fixture_) && is_filled(item))
            .filter(|item| species.goes_to(fixture_, item.item.definition.id))
            .map(|item| item.item.id)
            .collect();
        self.chance.pick(&found).copied()
    }
}

impl Companion {
    /// Has it set off for a piece of furniture, and says whether it gets there. If it is there
    /// already, it begins with it at the next cycle.
    pub(super) fn go_to(&mut self, id: ItemId, scene: &mut Scene<'_>) -> bool {
        let Some(item) = scene.ground.arrangement.floor_item(id) else {
            return false;
        };
        let to = item.position;
        if item
            .footprint()
            .any(|square| square == self.unit.position())
        {
            self.arriving = Some(id);
            return true;
        }
        self.go(to, scene)
    }

    /// Goes to sleep: in a nest, or where it is if there is none.
    pub(super) fn find_nest(&mut self, scene: &mut Scene<'_>) {
        let is_down = self.unit.status(Status::Lay).is_some();
        if !self.may_lie_down() || is_down && self.using.is_some() {
            return;
        }
        if let Some(nest) = scene.find(PetFixture::Nest, self)
            && self.go_to(nest, scene)
        {
            return;
        }
        if is_down {
            return;
        }
        self.unit.halt();
        let level = self.level_here(scene.ground);
        self.unit.pose(Status::Lay, level);
        self.turn_to(Some(Doing::Lying));
        self.say(Vocal::Sleeping, scene);
    }

    /// Goes to eat or drink, if there is anything. Says whether there is.
    pub(super) fn find_bowl(&mut self, which: PetFixture, scene: &mut Scene<'_>) -> bool {
        let bowl = scene.find(which, self);
        if let Some(bowl) = bowl {
            self.go_to(bowl, scene);
        }
        bowl.is_some()
    }

    /// A toy it could play with: one it has a use for, or else any.
    pub(super) fn some_toy(&self, scene: &mut Scene<'_>) -> Option<ItemId> {
        scene.find(PetFixture::Toy, self).or_else(|| {
            let mut items = scene.ground.arrangement.floor_items();
            items
                .find(|item| fixture(item) == Some(PetFixture::Toy))
                .map(|item| item.item.id)
        })
    }

    /// Goes to play with a toy, if there is one.
    pub(super) fn find_toy(&mut self, scene: &mut Scene<'_>) {
        if let Some(toy) = self.some_toy(scene) {
            self.play_with(toy, scene);
        }
    }

    pub(super) fn play_with(&mut self, toy: ItemId, scene: &mut Scene<'_>) {
        if self.go_to(toy, scene) {
            self.turn_to(Some(Doing::Playing));
        }
        self.say(Vocal::Playful, scene);
    }

    /// Goes to a tree to hang from, if there is one for it.
    pub(super) fn find_tree(&mut self, scene: &mut Scene<'_>) {
        if let Some(tree) = scene.find(PetFixture::Tree, self) {
            self.turn_to(Some(Doing::Free));
            self.go_to(tree, scene);
        }
    }

    /// Whether it is in a tree.
    pub(super) fn is_in_a_tree(&self, scene: &Scene<'_>) -> bool {
        let top = scene.ground.arrangement.top(self.unit.position(), None);
        top.and_then(fixture) == Some(PetFixture::Tree)
    }

    /// Takes a step, and stops on something it has a use for. Says whether the clients have to hear.
    pub(super) fn step(&mut self, scene: &mut Scene<'_>) -> bool {
        let from = self.unit.position();
        Caller::default().look_ahead(&scene.ground.arrangement, &mut self.unit);
        let is_news = scene.ground.step_figure(&mut self.unit);
        let to = self.unit.position();
        if to != from {
            let arrangement = &scene.ground.arrangement;
            let [left, reached] = [from, to].map(|at| arrangement.top(at, None));
            if let Some(item) = reached
                && left.is_none_or(|left| left.item.id != item.item.id)
                && self.wants(item, scene.ground)
            {
                self.arriving = Some(item.item.id);
                self.unit.halt();
            }
        }
        is_news
    }

    /// Whether it stops on something it steps onto.
    fn wants(&self, item: &FloorItem, ground: &Ground) -> bool {
        let Some(fixture) = fixture(item) else {
            return false;
        };
        if !self
            .pet
            .species
            .has_use_for(fixture, item.item.definition.id)
            || !is_filled(item)
        {
            return false;
        }
        let needs = self.pet.needs;
        let is_its_goal = item.footprint().any(|square| square == self.unit.goal());
        match fixture {
            PetFixture::Nest => needs.energy <= RESTED && self.may_lie_down(),
            PetFixture::Food => needs.hunger >= HUNGRY,
            PetFixture::Drink => needs.thirst >= HUNGRY,
            PetFixture::Toy => needs.energy > LIVELY,
            PetFixture::Tree | PetFixture::Trampoline => needs.energy > LIVELY && is_its_goal,
            PetFixture::Breeding => !ground.is_full(item.item.id),
        }
    }

    /// Begins with something it has arrived at, if it is still there for it.
    pub(super) fn begin(&mut self, id: ItemId, scene: &mut Scene<'_>) {
        let item = scene.ground.arrangement.top(self.unit.position(), None);
        let Some(item) = item.filter(|item| item.item.id == id && self.wants(item, scene.ground))
        else {
            return;
        };
        let Some(fixture) = fixture(item) else {
            return;
        };
        if fixture == PetFixture::Breeding {
            self.unit.stop();
            self.using = Some(id);
            self.settle_in(id, scene);
            return;
        }
        let facing = item.rotation;
        let level = self.level_here(scene.ground);

        self.later.clear();
        self.unit.stop();
        self.unit.get_done();
        if !matches!(fixture, PetFixture::Nest | PetFixture::Trampoline) {
            self.unit.turn_to(facing);
        }
        self.using = Some(id);
        match fixture {
            PetFixture::Nest => {
                self.turn_to(Some(Doing::Nesting));
                self.unit.pose(Status::Lay, level);
            }
            PetFixture::Food => {
                self.turn_to(Some(Doing::Eating));
                self.unit.pose(Status::Eat, "0");
                self.bite(scene);
            }
            PetFixture::Drink => {
                self.unit.pose(Status::Eat, level);
                self.say(Vocal::Drinking, scene);
                self.expect(1, Later::Drunk(id));
                scene.news.push(News::Drank(GULP));
            }
            PetFixture::Toy => {
                self.unit.pose(Status::Play, level);
                self.play_on(id, scene);
            }
            PetFixture::Tree => {
                self.turn_to(Some(Doing::Free));
                self.unit.pose(Status::Hang, "");
                self.say(Vocal::Playful, scene);
                scene.set_state(id, IN_USE);
            }
            PetFixture::Trampoline => {
                self.turn_to(Some(Doing::Jumping));
                self.unit.pose(Status::Jump, "");
                self.pet.cheer(FUN);
                scene.set_state(id, IN_USE);
                self.expect(seconds(4), Later::Bounced(id));
            }
            PetFixture::Breeding => {}
        }
    }

    /// Plays with a toy it is at.
    fn play_on(&mut self, toy: ItemId, scene: &mut Scene<'_>) {
        self.turn_to(Some(Doing::Playing));
        self.say(Vocal::Playful, scene);
        scene.set_state(toy, IN_USE);
        let longer = u32::try_from(scene.chance.below(PLAY_LONGER)).unwrap_or_default();
        self.expect(PLAY_FOR + longer, Later::Played);
    }

    /// Takes a bite from the bowl it is at, or is done with it.
    pub(super) fn bite(&mut self, scene: &mut Scene<'_>) {
        let bowl = self
            .using
            .and_then(|id| scene.ground.arrangement.floor_item(id))
            .filter(|bowl| is_filled(bowl) && self.pet.needs.hunger >= PECKISH)
            .map(|bowl| (bowl.item.id, portions(bowl)));
        let Some((bowl, gone)) = bowl else {
            self.using = None;
            self.turn_to(Some(Doing::Free));
            self.unit.get_done();
            return;
        };
        if gone == 0 || scene.chance.below(3) == 0 {
            self.say(Vocal::Eating, scene);
        }
        self.pet.hunger(-BITE);
        scene.set_state(bowl, &(gone + 1).to_string());
        scene.news.push(News::Fed(BITE));
    }

    /// Has drunk from a bowl.
    pub(super) fn swallow(&mut self, bowl: ItemId, scene: &mut Scene<'_>) {
        self.pet.thirst(-GULP);
        if let Some(item) = scene.ground.arrangement.floor_item(bowl) {
            let left = (portions(item) - 1).clamp(0, holds(item));
            scene.set_state(bowl, &left.to_string());
        }
        self.using = None;
        self.turn_to(Some(Doing::Free));
        self.unit.get_done();
    }

    /// Has played enough.
    pub(super) fn stop_playing(&mut self, scene: &mut Scene<'_>) {
        if let Some(toy) = self.using.take() {
            self.pet.cheer(FUN);
            scene.set_state(toy, AT_REST);
        }
        self.unit.get_done();
        self.turn_to(Some(Doing::Free));
    }

    /// Has jumped enough, and goes elsewhere.
    pub(super) fn stop_bouncing(&mut self, trampoline: ItemId, scene: &mut Scene<'_>) {
        self.using = None;
        scene.set_state(trampoline, AT_REST);
        self.unit.get_done();
        self.turn_to(Some(Doing::Free));
        self.wander(scene);
    }

    /// Lets go of what it was using, if one of the two is somewhere else by now.
    pub(super) fn let_go(&mut self, scene: &mut Scene<'_>) {
        let at = self.unit.position();
        let is_there = |id: ItemId| scene.ground.arrangement.at(at).any(|i| i.item.id == id);
        if self.using.is_some_and(|id| !is_there(id)) {
            self.leave_off(scene);
        }
    }

    /// Leaves off using whatever it is using.
    pub(super) fn leave_off(&mut self, scene: &mut Scene<'_>) {
        let Some(id) = self.using.take() else {
            return;
        };
        self.later.retain(|&(_, what)| {
            !matches!(what, Later::Drunk(_) | Later::Played | Later::Bounced(_))
        });
        let fixture = scene.ground.arrangement.floor_item(id).and_then(fixture);
        if fixture == Some(PetFixture::Breeding) {
            scene.ground.move_out(id, self.pet.id);
            let state = AT_REST.to_owned();
            scene.ground.arrangement.set_state(id, state);
            scene.news.push(News::Left(id));
        } else if fixture.is_some_and(PetFixture::is_plaything) {
            scene.set_state(id, AT_REST);
        }
        self.unit.get_done();
        if matches!(
            self.doing,
            Some(Doing::Nesting | Doing::Eating | Doing::Playing | Doing::Jumping | Doing::InNest)
        ) {
            self.turn_to(None);
        }
    }
}

impl<C: Client> Room<C> {
    /// Has every pet let go of something that is about to go somewhere else.
    pub(in crate::room) fn free_fixture(&mut self, id: ItemId) {
        let pets: Vec<_> = self
            .companions
            .iter()
            .filter(|companion| companion.using == Some(id))
            .map(|companion| companion.pet.id)
            .collect();
        for pet in pets {
            self.with_companion(pet, Companion::leave_off);
        }
    }

    /// Fills a bowl of water to the brim.
    pub(in crate::room) fn fill(&mut self, id: ItemId) {
        let full = self.ground.arrangement.floor_item(id).map(holds);
        if let Some(full) = full {
            let arrangement = &mut self.ground.arrangement;
            arrangement.set_state(id, full.to_string());
            self.tell_of_fixture(id);
        }
    }

    /// Tells everybody of the state something is in that pets use, and has it saved if it is worth
    /// it.
    pub(super) fn tell_of_fixture(&self, id: ItemId) {
        let Some(item) = self.ground.arrangement.floor_item(id) else {
            return;
        };
        self.tell(furniture_packet::item_state(id, &item.item.state));
        if !fixture(item).is_some_and(PetFixture::is_plaything) {
            self.ledger.enter(Entry::Changed(item.into()));
        }
    }
}
