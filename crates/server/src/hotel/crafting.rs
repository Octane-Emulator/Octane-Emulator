//! Making furniture out of other furniture.
//!
//! What is used up leaves the inventory when it is asked for, and is back in it when nothing comes of it. The client is only
//! told once it is done.

use std::collections::HashSet;

use octane_game::{Command, Craft, Item, ItemId, Step, VisitId};
use octane_net::ConnectionId;

use super::ledger::MOVABLES;
use super::{Hotel, Moment};
use crate::craft::{Laid, Made, Making, Recipe, packet};
use crate::furniture::packet::{item_removed, items_are_new, out_of_date};
use crate::session::{CraftRequest, Guest};
use crate::shop::notice::sold_out;
use crate::store::StoreError;

/// What making anything by its recipe counts for.
const MADE: &str = "Atcg";
/// What finding out a recipe counts for.
const FOUND_OUT: &str = "AtcgSecret";

/// Something is being made.
#[derive(Debug)]
struct Bench {
    making: Making,
    recipe: Recipe,
    /// What is used up for it.
    spent: Vec<Item>,
}

/// Any things that somebody has of what a recipe takes, if they have enough. What is rented does not count.
fn gather(guest: &Guest, recipe: &Recipe) -> Option<Vec<ItemId>> {
    let mut items = Vec::new();
    for ingredient in &recipe.ingredients {
        let amount = usize::try_from(ingredient.amount).unwrap_or(0);
        let before = items.len();
        let held = guest.furniture.look();
        let held =
            held.filter(|item| item.definition.id == ingredient.article && item.rented_for < 0);
        items.extend(held.map(|item| item.id).take(amount));
        if items.len().saturating_sub(before) < amount {
            return None;
        }
    }
    Some(items)
}

/// What somebody has laid on a table, if all of it is theirs, only once there, and not rented.
fn all_laid(guest: &Guest, items: &[ItemId]) -> Option<Laid> {
    let mut seen = HashSet::new();
    let is_twice = |item: &ItemId| !seen.insert(*item);
    if items.iter().any(is_twice) {
        return None;
    }
    let wanted: HashSet<ItemId> = items.iter().copied().collect();
    let held = guest.furniture.look();
    let held = held.filter(|item| wanted.contains(&item.id) && item.rented_for < 0);
    let mut laid = Laid::new();
    let mut count = 0_usize;
    for item in held {
        add(&mut laid, item.definition.id);
        count = count.saturating_add(1);
    }
    (count == items.len()).then_some(laid)
}

fn add(laid: &mut Laid, article: i32) {
    let amount = laid.entry(article).or_default();
    *amount = amount.saturating_add(1);
}

impl Hotel {
    /// A client asks something at a table that things are made on.
    pub(super) fn craft(&self, id: ConnectionId, request: CraftRequest) {
        match request {
            CraftRequest::At(altar, craft) => {
                let makes = matches!(craft, Craft::Make(_) | Craft::Try(_));
                if makes && self.whereabouts(id).is_none() {
                    return self.tell(id, packet::result(None));
                }
                self.act(id, |visit| Command::AtAltar(visit, altar, Box::new(craft)));
            }
            CraftRequest::Read(name) => self.read_recipe(id, &name),
            CraftRequest::Overloaded => self.tell(id, packet::result(None)),
            CraftRequest::Nothing => {}
        }
    }

    /// Somebody wants to know what something is made of. What they have yet to find out they are not told.
    fn read_recipe(&self, id: ConnectionId, name: &str) {
        let Some(guest) = self.guest(id) else { return };
        let recipe = self.workshop.called(name);
        match recipe.filter(|recipe| recipe.is_known(&guest.account.recipes)) {
            Some(recipe) if recipe.is_sold_out() => self.tell(id, sold_out()),
            Some(recipe) => self.tell(id, packet::recipe(recipe)),
            None => {}
        }
    }

    /// Somebody wants something at what the room says is this, if there is anything.
    pub(super) fn at_altar(&mut self, visit: VisitId, altar: Option<i32>, craft: Craft) {
        let Some(id) = self.visits.get(&visit).map(|visit| visit.id) else {
            return;
        };
        let Some(guest) = self.guest(id) else { return };
        let found = &guest.account.recipes;
        let altar = altar.filter(|&altar| self.workshop.is_altar(altar));
        match craft {
            Craft::Look => {
                let Some(altar) = altar else { return };
                let recipes = self.workshop.on(altar);
                let recipes: Vec<_> = recipes.filter(|recipe| recipe.is_known(found)).collect();
                let ingredients = self.workshop.ingredients(altar);
                self.tell(id, packet::products(&recipes, &ingredients));
            }
            Craft::Weigh(items) => {
                let Some(altar) = altar else { return };
                let mut laid = Laid::new();
                for item in items {
                    // The same thing twice counts twice here, which only tells of more than can be made.
                    let item = guest.furniture.at_hand(item);
                    if let Some(item) = item.filter(|item| item.rented_for < 0) {
                        add(&mut laid, item.definition.id);
                    }
                }
                let (count, is_one) = self.workshop.weigh(altar, &laid, found);
                self.tell(id, packet::within_reach(count, is_one));
            }
            Craft::Make(name) => {
                let recipe = altar.and_then(|altar| {
                    let mut recipes = self.workshop.on(altar);
                    recipes.find(|recipe| recipe.name == name)
                });
                let recipe = recipe.filter(|recipe| recipe.is_known(found));
                let recipe = recipe.cloned();
                self.make(id, recipe, None);
            }
            Craft::Try(items) => {
                let laid = all_laid(guest, &items);
                let recipe = altar.zip(laid);
                let recipe = recipe.and_then(|(altar, laid)| self.workshop.made_of(altar, &laid));
                let recipe = recipe.cloned();
                self.make(id, recipe, Some(items));
            }
        }
    }

    /// Makes something, if it is anything, of these or else of whatever they have.
    fn make(&mut self, id: ConnectionId, recipe: Option<Recipe>, laid: Option<Vec<ItemId>>) {
        let is_found = laid.is_some();
        let Some(recipe) = recipe else {
            return self.tell(id, packet::result(None));
        };
        if recipe.is_sold_out() {
            return self.tell(id, sold_out());
        }
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let items = laid.or_else(|| gather(guest, &recipe));
        // Nothing comes of nothing.
        let Some(items) = items.filter(|items| !items.is_empty()) else {
            return self.tell(id, packet::result(None));
        };
        let items = items.into_iter();
        let spent: Vec<Item> = items
            .filter_map(|item| guest.furniture.discard(item))
            .collect();
        let making = Making {
            user: guest.account.id,
            recipe: recipe.id,
            is_limited: recipe.left.is_some(),
            is_found,
            reward: recipe.reward,
            spent: spent.iter().map(|item| item.id.get()).collect(),
        };
        // So that two people do not both pass for the last one.
        self.workshop.count(recipe.id, -1);
        let bench = Bench {
            making: making.clone(),
            recipe,
            spent,
        };
        self.ask_then(
            MOVABLES,
            move |store| store.make(&making),
            move |hotel, made, now| hotel.is_made(bench, made, now),
        );
    }

    /// It is made, or it is not.
    fn is_made(&mut self, bench: Bench, made: Result<Made, StoreError>, now: Moment) {
        let Bench {
            making,
            recipe,
            spent,
        } = bench;
        let user = making.user;
        let made = made.unwrap_or_else(|error| {
            tracing::error!(user, recipe = recipe.id, %error, "nothing is made");
            Made::Missing
        });
        let id = self.connections.get(&user).copied();
        let (items, is_new) = match made {
            Made::Item(items, is_new) => (items, is_new),
            failure => {
                if let Some(guest) = self.guest_called(user) {
                    for item in spent {
                        guest.furniture.add(item);
                    }
                }
                let answer = if failure == Made::SoldOut {
                    self.workshop.close(recipe.id);
                    sold_out()
                } else {
                    self.workshop.count(recipe.id, 1);
                    packet::result(None)
                };
                if let Some(id) = id {
                    self.tell(id, answer);
                }
                return;
            }
        };
        self.release_used_up(user, &spent);
        let items = self.catalogue.items(items, now.seconds());
        self.studio.show(items.iter().map(|item| &item.definition));
        if !recipe.achievement.is_empty() {
            self.achieve(user, &recipe.achievement, Step::By(1));
        }
        if is_new {
            self.achieve(user, FOUND_OUT, Step::By(1));
        }
        if !making.is_found {
            self.achieve(user, MADE, Step::By(1));
        }
        let Some(id) = id else { return };
        self.tell(id, packet::result(Some(&recipe)));
        if let Some(guest) = self.guest_mut(id)
            && is_new
        {
            guest.account.recipes.push(recipe.id);
        }
        for item in items {
            self.tell(id, items_are_new([item.id].into_iter()));
            if let Some(guest) = self.guest_mut(id) {
                guest.furniture.add(item);
            }
        }
        for item in spent {
            self.tell(id, item_removed(item.shown_id()));
        }
        self.tell(id, out_of_date());
    }
}
