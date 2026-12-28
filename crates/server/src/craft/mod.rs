//! What can be made out of furniture, on which table.
//!
//! A table, which the database calls an altar, has recipes. Each says how many of which furniture it takes and what comes of it.
//! Some are secret until somebody finds out by laying the right things on the table, and of some only so many can be made.

pub mod packet;
pub(crate) mod table;

use std::collections::{BTreeMap, HashMap};

use crate::furniture::{Catalogue, StoredItem};
use crate::order;

/// A recipe as the database has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredRecipe {
    /// Its number.
    pub id: i32,
    /// What the client knows it by.
    pub name: String,
    /// What comes of it, by its number in the catalogue.
    pub reward: i32,
    /// What making it counts for, or nothing.
    pub achievement: String,
    /// Whether it has to be found out.
    pub is_secret: bool,
    /// How often it can still be made, if there is an end to it.
    pub left: Option<i32>,
    /// What it takes, and how many of each.
    pub ingredients: Vec<(i32, i32)>,
}

/// All recipes as the database has them.
#[derive(Debug, Clone, Default)]
pub struct Recipes {
    /// The recipes.
    pub recipes: Vec<StoredRecipe>,
    /// Which table has which: its number in the catalogue, and that of the recipe.
    pub altars: Vec<(i32, i32)>,
}

/// Something a recipe takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ingredient {
    /// Its number in the catalogue.
    pub article: i32,
    /// Its name there.
    pub name: String,
    /// How many of it.
    pub amount: i32,
}

/// How something is made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipe {
    /// Its number.
    pub id: i32,
    /// What the client knows it by.
    pub name: String,
    /// What comes of it, by its number in the catalogue.
    pub reward: i32,
    /// The name of that.
    pub reward_name: String,
    /// What making it counts for, or nothing.
    pub achievement: String,
    /// Whether it has to be found out.
    pub is_secret: bool,
    /// How often it can still be made, if there is an end to it.
    pub left: Option<i32>,
    /// What it takes.
    pub ingredients: Vec<Ingredient>,
}

impl Recipe {
    /// Whether it cannot be made any more.
    #[must_use]
    pub fn is_sold_out(&self) -> bool {
        self.left.is_some_and(|left| left <= 0)
    }

    /// Whether somebody who has found out these may know of it.
    #[must_use]
    pub fn is_known(&self, found: &[i32]) -> bool {
        !self.is_secret || found.contains(&self.id)
    }

    /// How many of this it takes, if it does.
    fn takes(&self, article: i32) -> Option<i32> {
        let mut ingredients = self.ingredients.iter();
        let ingredient = ingredients.find(|ingredient| ingredient.article == article)?;
        Some(ingredient.amount)
    }

    /// Whether it takes exactly these.
    fn is_of(&self, laid: &Laid) -> bool {
        self.ingredients.len() == laid.len()
            && laid
                .iter()
                .all(|(&article, &amount)| self.takes(article) == Some(amount))
    }

    /// Whether it can be made once more is laid beside these, or nothing.
    fn may_come_of(&self, laid: &Laid) -> bool {
        laid.iter()
            .all(|(&article, &amount)| self.takes(article).is_some_and(|takes| takes >= amount))
    }
}

/// What lies on a table: how many of each, by its number in the catalogue.
pub type Laid = HashMap<i32, i32>;

/// A table and what is made on it.
#[derive(Debug, Clone, Default)]
struct Altar {
    /// Its recipes, in the order in which the emulator goes through them.
    recipes: Vec<i32>,
    /// The names of all that goes into them, with their numbers.
    ingredients: Vec<(i32, String)>,
}

/// All tables.
#[derive(Debug, Clone, Default)]
pub struct Workshop {
    recipes: HashMap<i32, Recipe>,
    altars: BTreeMap<i32, Altar>,
}

impl Workshop {
    /// The tables of a hotel with this furniture.
    #[must_use]
    pub fn new(stored: Recipes, catalogue: &Catalogue) -> Self {
        let recipes: HashMap<i32, Recipe> = stored
            .recipes
            .into_iter()
            .filter_map(|stored| recipe(stored, catalogue))
            .map(|recipe| (recipe.id, recipe))
            .collect();
        let mut altars: BTreeMap<i32, Altar> = BTreeMap::new();
        for (altar, id) in stored.altars {
            let Some(recipe) = recipes.get(&id) else {
                continue;
            };
            if catalogue.article(altar).is_none() {
                continue;
            }
            let altar = altars.entry(altar).or_default();
            if !altar.recipes.contains(&id) {
                altar.recipes.push(id);
            }
            for ingredient in &recipe.ingredients {
                let is_known = |(article, _): &(i32, String)| *article == ingredient.article;
                if !altar.ingredients.iter().any(is_known) {
                    let ingredient = (ingredient.article, ingredient.name.clone());
                    altar.ingredients.push(ingredient);
                }
            }
        }
        for altar in altars.values_mut() {
            altar.recipes = order::put_in(std::mem::take(&mut altar.recipes), 1);
        }
        Self { recipes, altars }
    }

    /// Whether this is a table.
    #[must_use]
    pub fn is_altar(&self, article: i32) -> bool {
        self.altars.contains_key(&article)
    }

    /// What is made on a table.
    pub fn on(&self, altar: i32) -> impl Iterator<Item = &Recipe> {
        let ids = self.altars.get(&altar).into_iter();
        let ids = ids.flat_map(|altar| &altar.recipes);
        ids.filter_map(|id| self.recipes.get(id))
    }

    /// The names of all that goes into what is made on a table.
    #[must_use]
    pub fn ingredients(&self, altar: i32) -> Vec<&str> {
        let altar = self.altars.get(&altar).into_iter();
        let ingredients = altar.flat_map(|altar| &altar.ingredients);
        ingredients.map(|(_, name)| name.as_str()).collect()
    }

    /// What has this number, on any table.
    #[must_use]
    pub fn numbered(&self, id: i32) -> Option<&Recipe> {
        let mut all = self.altars.keys().flat_map(|&altar| self.on(altar));
        all.find(|recipe| recipe.id == id)
    }

    /// What is called this, on any table.
    #[must_use]
    pub fn called(&self, name: &str) -> Option<&Recipe> {
        let mut all = self.altars.keys().flat_map(|&altar| self.on(altar));
        all.find(|recipe| recipe.name == name)
    }

    /// What comes of exactly these on a table.
    #[must_use]
    pub fn made_of(&self, altar: i32, laid: &Laid) -> Option<&Recipe> {
        self.on(altar).find(|recipe| recipe.is_of(laid))
    }

    /// What may still come of these on a table once there is more, and whether nothing more is needed.
    pub fn within_reach(&self, altar: i32, laid: &Laid) -> impl Iterator<Item = (&Recipe, bool)> {
        self.on(altar)
            .filter(|recipe| !recipe.is_sold_out() && recipe.may_come_of(laid))
            .map(|recipe| (recipe, recipe.is_of(laid)))
    }

    /// How many recipes somebody has yet to find for which these are a start, and whether these are one of them.
    #[must_use]
    pub fn weigh(&self, altar: i32, laid: &Laid, found: &[i32]) -> (usize, bool) {
        let exact = self.made_of(altar, laid);
        if exact.is_some_and(|recipe| found.contains(&recipe.id)) {
            return (1, true);
        }
        let new = self.within_reach(altar, laid);
        let new = new.filter(|(recipe, _)| !found.contains(&recipe.id));
        new.fold((0, false), |(count, is_one), (_, is_it)| {
            (count.saturating_add(1), is_one || is_it)
        })
    }

    /// One less can be made of something, or one more again. Nothing happens where there is no end to it.
    pub fn count(&mut self, recipe: i32, by: i32) {
        let recipe = self.recipes.get_mut(&recipe);
        if let Some(left) = recipe.and_then(|recipe| recipe.left.as_mut()) {
            *left = left.saturating_add(by);
        }
    }

    /// Nothing more can be made of it.
    pub fn close(&mut self, recipe: i32) {
        if let Some(recipe) = self.recipes.get_mut(&recipe) {
            recipe.left = Some(0);
        }
    }
}

/// A recipe, unless nobody knows what comes of it. What it takes that is not in the catalogue is left out, as the emulator
/// does, so that it can be made without.
fn recipe(stored: StoredRecipe, catalogue: &Catalogue) -> Option<Recipe> {
    let named = |article| {
        let article = catalogue.article(article)?;
        Some(article.definition.name.clone())
    };
    let Some(reward_name) = named(stored.reward) else {
        tracing::warn!(
            recipe = stored.id,
            reward = stored.reward,
            "nothing in the catalogue comes of a recipe"
        );
        return None;
    };
    let mut ingredients: Vec<Ingredient> = Vec::new();
    for (article, amount) in stored.ingredients {
        let Some(name) = named(article) else {
            tracing::warn!(
                recipe = stored.id,
                article,
                "a recipe takes something that is not in the catalogue"
            );
            continue;
        };
        // What is listed twice counts once, as it is listed last.
        let mut known = ingredients.iter_mut();
        if let Some(known) = known.find(|known| known.article == article) {
            known.amount = amount;
        } else {
            ingredients.push(Ingredient {
                article,
                name,
                amount,
            });
        }
    }
    Some(Recipe {
        id: stored.id,
        name: stored.name,
        reward: stored.reward,
        reward_name,
        achievement: stored.achievement,
        is_secret: stored.is_secret,
        left: stored.left,
        ingredients,
    })
}

/// Something is to be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Making {
    /// By whom.
    pub user: i32,
    /// How.
    pub recipe: i32,
    /// Whether there is an end to it.
    pub is_limited: bool,
    /// Whether they know of it from then on.
    pub is_found: bool,
    /// What comes of it, by its number in the catalogue.
    pub reward: i32,
    /// What is used up for it.
    pub spent: Vec<i32>,
}

/// What came of that.
#[derive(Debug, Clone, PartialEq)]
pub enum Made {
    /// This, and whether they did not know of it before.
    Item(Vec<StoredItem>, bool),
    /// It cannot be made any more. Nothing is used up.
    SoldOut,
    /// Something was not there or not theirs. Nothing is used up.
    Missing,
}
