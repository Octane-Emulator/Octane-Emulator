//! Making furniture out of other furniture.

use polaris_server::craft::{Made, Making, StoredRecipe};
use polaris_server::store::Store as _;

use super::Fixture;

const RECIPES: &str = r"
INSERT INTO items_base (id, item_name, public_name, customparams) VALUES
    (90, 'wood', '', ''), (91, 'stone', '', ''), (92, 'lamp', '', ''), (93, 'altar', '', '');
INSERT INTO crafting_recipes (id, product_name, reward, enabled, achievement, secret, limited, remaining) VALUES
    (1, 'lamp', 92, '1', 'Atcg', '0', '0', 5), (2, 'crown', 91, '1', '', '1', '1', 1), (3, 'off', 91, '0', '', '0', '0', 0),
    (4, 'nothing', 91, '1', '', '0', '0', 0);
INSERT INTO crafting_recipes_ingredients (recipe_id, item_id, amount) VALUES (1, 90, 2), (1, 91, 1), (2, 91, 3), (3, 90, 1);
INSERT INTO crafting_altars_recipes (altar_id, recipe_id) VALUES (93, 2), (93, 1), (93, 3), (93, 4);
INSERT INTO items (id, user_id, item_id, extra_data) VALUES
    (700, 7, 90, ''), (701, 7, 90, ''), (702, 7, 91, ''), (703, 7, 91, ''), (704, 8, 91, ''), (705, 7, 91, '');
";

const fn making(recipe: i32, spent: Vec<i32>) -> Making {
    Making {
        user: 7,
        recipe,
        is_limited: recipe == 2,
        is_found: recipe == 2,
        reward: 92,
        spent,
    }
}

#[test]
fn recipes_that_are_in_use_are_read() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(RECIPES);
    let read = hotel.store.recipes().unwrap();
    let lamp = StoredRecipe {
        id: 1,
        name: "lamp".to_owned(),
        reward: 92,
        achievement: "Atcg".to_owned(),
        is_secret: false,
        left: None,
        ingredients: vec![(90, 2), (91, 1)],
    };
    let crown = StoredRecipe {
        id: 2,
        name: "crown".to_owned(),
        reward: 91,
        achievement: String::new(),
        is_secret: true,
        left: Some(1),
        ingredients: vec![(91, 3)],
    };
    assert_eq!(read.recipes, [lamp, crown]);
    assert_eq!(read.altars, [(93, 1), (93, 2), (93, 3), (93, 4)]);
}

#[test]
fn something_is_made_and_the_rest_used_up_or_neither() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(RECIPES);
    let left = || {
        hotel.ask(
            "SELECT CONCAT((SELECT GROUP_CONCAT(id ORDER BY id) FROM items), ' ', \
             (SELECT remaining FROM crafting_recipes WHERE id = 2), ' ', \
             (SELECT COUNT(*) FROM users_recipes))",
        )
    };
    let before = "700,701,702,703,704,705 1 0";
    // One is not theirs, and one is not there.
    for last in [704, 799] {
        let made = hotel.store.make(&making(2, vec![702, 703, last])).unwrap();
        assert_eq!(made, Made::Missing);
        assert_eq!(left(), before);
    }

    let made = hotel.store.make(&making(1, vec![700, 701, 702])).unwrap();
    let Made::Item(items, is_new) = made else {
        panic!("{made:?}")
    };
    let [item] = items.as_slice() else {
        panic!("{items:?}")
    };
    assert_eq!((item.owner, item.article, is_new), (7, 92, false));

    let made = hotel.store.make(&making(2, vec![703, 705])).unwrap();
    assert!(matches!(made, Made::Item(_, true)), "{made:?}");
    assert!(left().ends_with(" 0 1"), "{}", left());
    let made = hotel.store.make(&making(2, vec![item.id])).unwrap();
    assert_eq!(made, Made::SoldOut);
    let there = format!("SELECT COUNT(*) FROM items WHERE id = {}", item.id);
    assert_eq!(hotel.ask(&there), "1");

    // They know it already.
    hotel.run("UPDATE crafting_recipes SET remaining = 1 WHERE id = 2;\n");
    let made = hotel.store.make(&making(2, vec![item.id])).unwrap();
    assert!(matches!(made, Made::Item(_, false)), "{made:?}");
}
