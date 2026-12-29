//! Recipes in the tables `crafting_recipes`, `crafting_recipes_ingredients`, `crafting_altars_recipes` and `users_recipes`.

use std::collections::HashMap;

use mysql::{PooledConn, TxOpts};
use polaris_persistence::Prepared;

use super::{Made, Making, Recipes, StoredRecipe};
use crate::furniture::table::one;
use crate::shop::till::id_of;
use crate::store::{Columns, StoreError};
use crate::wired::api::boxes;

type Conn = Prepared<PooledConn>;

/// All recipes that are in use and take anything.
pub(crate) fn all(conn: &mut Conn) -> Result<Recipes, StoreError> {
    let rows: Vec<(i32, i32, i32)> = conn.exec(
        "SELECT recipe_id, item_id, amount FROM crafting_recipes_ingredients",
        (),
    )?;
    let mut ingredients: HashMap<i32, Vec<(i32, i32)>> = HashMap::new();
    for (recipe, article, amount) in rows {
        let ingredients = ingredients.entry(recipe).or_default();
        ingredients.push((article, amount));
    }
    let rows: Vec<mysql::Row> = conn.exec(
        "SELECT id, product_name, reward, achievement, secret, limited, remaining \
         FROM crafting_recipes WHERE enabled = '1' ORDER BY id",
        (),
    )?;
    let mut recipes = Vec::new();
    for row in rows {
        let mut row = Columns(row);
        let id = row.get("id")?;
        let Some(ingredients) = ingredients.remove(&id) else {
            continue;
        };
        let left = row.get("remaining")?;
        recipes.push(StoredRecipe {
            id,
            name: row.get("product_name")?,
            reward: row.get("reward")?,
            achievement: row.get("achievement")?,
            is_secret: row.flag("secret")?,
            left: row.flag("limited")?.then_some(left),
            ingredients,
        });
    }
    let altars = conn.exec(
        "SELECT altar_id, recipe_id FROM crafting_altars_recipes ORDER BY altar_id, recipe_id",
        (),
    )?;
    Ok(Recipes { recipes, altars })
}

/// The recipes somebody has found out.
pub(crate) fn found_by(conn: &mut Conn, user: i32) -> Result<Vec<i32>, StoreError> {
    Ok(conn.exec(
        "SELECT recipe FROM users_recipes WHERE user_id = ? ORDER BY recipe",
        (user,),
    )?)
}

/// Uses up what something is made of and gives them what comes of it, or nothing of it.
pub(crate) fn make(conn: &mut Conn, making: &Making) -> Result<Made, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    if making.is_limited {
        let taken = work
            .exec_iter(
                "UPDATE crafting_recipes SET remaining = remaining - 1 WHERE id = ? AND remaining > 0",
                (making.recipe,),
            )?
            .affected_rows();
        if taken != 1 {
            work.rollback()?;
            return Ok(Made::SoldOut);
        }
    }
    for item in &making.spent {
        let gone = work
            .exec_iter(
                "DELETE FROM items WHERE id = ? AND user_id = ?",
                (item, making.user),
            )?
            .affected_rows();
        if gone != 1 {
            work.rollback()?;
            return Ok(Made::Missing);
        }
    }
    if !boxes::may_have(&mut work, making.user, making.reward)? {
        work.rollback()?;
        return Ok(Made::Missing);
    }
    let id = id_of(&work.exec_iter(
        "INSERT INTO items (user_id, item_id, extra_data, limited_data) VALUES (?, ?, '', '0:0')",
        (making.user, making.reward),
    )?);
    let item = one(&mut work, id)?;
    let is_new = making.is_found
        && work
            .exec_iter(
                "INSERT IGNORE INTO users_recipes (user_id, recipe) VALUES (?, ?)",
                (making.user, making.recipe),
            )?
            .affected_rows()
            == 1;
    work.commit()?;
    Ok(Made::Item(item.into_iter().collect(), is_new))
}
