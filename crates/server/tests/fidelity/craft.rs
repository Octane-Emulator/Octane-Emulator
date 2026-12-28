//! What comes of what on which table, held to what the emulator's own classes made of its own recipes.

use std::fs;

use polaris_protocol::Packet;
use polaris_server::craft::{Laid, Recipes, StoredRecipe, Workshop, packet};
use polaris_server::furniture::{Article, Catalogue};
use polaris_server::sample;

use super::hex;

/// The last piece of furniture there is.
const LAST: i32 = 50_000;

fn number(text: &str) -> i32 {
    text.parse().unwrap()
}

fn numbers(text: &str) -> Vec<i32> {
    let some = Some(text).filter(|text| *text != "-");
    some.map_or_else(Vec::new, |text| text.split(',').map(number).collect())
}

fn amounts(text: &str) -> Laid {
    let some = text.split(',').filter(|pair| *pair != "-");
    let pair = |pair: &str| {
        let (article, amount) = pair.split_once(':').unwrap();
        (number(article), number(amount))
    };
    some.map(pair).collect()
}

/// All furniture up to a number, but for one in 40.
fn catalogue() -> Catalogue {
    let article = |id| -> Article {
        let mut article = sample::article(id);
        let definition = std::sync::Arc::make_mut(&mut article.definition);
        definition.name = format!("item_{id}");
        article
    };
    (1..LAST).filter(|id| id % 40 != 7).map(article).collect()
}

fn recipe(of: &[&str]) -> StoredRecipe {
    let [id, name, reward, achievement, secret, limited, left] = of else {
        panic!("{of:?}")
    };
    StoredRecipe {
        id: number(id),
        name: (*name).to_owned(),
        reward: number(reward),
        achievement: (*achievement).to_owned(),
        is_secret: *secret == "1",
        left: (*limited == "1").then(|| number(left)),
        ingredients: Vec::new(),
    }
}

#[test]
#[ignore = "craft.txt is made, and is still to be put into tests/golden by hand"]
fn things_are_made_of_the_same() {
    let place = std::env::var("POLARIS_CRAFT_GOLDEN");
    let place = place.unwrap_or_else(|_| "tests/golden/craft.txt".to_owned());
    let text = fs::read_to_string(place).unwrap();
    let lines: Vec<Vec<&str>> = text
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.split('\t').collect())
        .collect();

    let mut stored = Recipes::default();
    for line in &lines {
        match line.as_slice() {
            ["recipe", of @ ..] => stored.recipes.push(recipe(of)),
            ["takes", recipe, article, amount] => {
                let mut recipes = stored.recipes.iter_mut();
                if let Some(recipe) = recipes.find(|stored| stored.id == number(recipe)) {
                    recipe.ingredients.push((number(article), number(amount)));
                }
            }
            ["altar", altar, recipe] => stored.altars.push((number(altar), number(recipe))),
            _ => {}
        }
    }
    // The emulator does not hear of a recipe that takes nothing.
    stored
        .recipes
        .retain(|recipe| !recipe.ingredients.is_empty());
    let workshop = Workshop::new(stored, &catalogue());
    let altars: Vec<i32> = (1..LAST).filter(|&id| workshop.is_altar(id)).collect();
    let find = |id: &str| {
        let mut all = altars.iter().flat_map(|&altar| workshop.on(altar));
        all.find(|recipe| recipe.id == number(id)).unwrap()
    };

    let mut compared = 0;
    for line in &lines {
        let same = |ours: Packet, theirs: &str| assert_eq!(hex(&ours), theirs, "{line:?}");
        match line.as_slice() {
            ["recipe" | "takes" | "altar", ..] => continue,
            ["none", altar] => assert!(!workshop.is_altar(number(altar))),
            ["result", "-", told] => same(packet::result(None).unwrap(), told),
            ["result", id, told] => same(packet::result(Some(find(id))).unwrap(), told),
            ["of", id, told] => same(packet::recipe(find(id)).unwrap(), told),
            ["reach", count, is_one, told] => {
                let count = count.parse().unwrap();
                same(packet::within_reach(count, *is_one == "1").unwrap(), told);
            }
            ["needs", id, takes @ ..] => {
                let ingredients = find(id).ingredients.iter();
                let ours = ingredients
                    .map(|it| (it.article, it.amount))
                    .collect::<Laid>();
                let theirs = takes
                    .iter()
                    .flat_map(|pair| amounts(pair))
                    .collect::<Laid>();
                assert_eq!(ours, theirs, "{line:?}");
            }
            ["list", altar, known, told] => {
                let (altar, known) = (number(altar), numbers(known));
                let recipes = workshop.on(altar);
                let recipes: Vec<_> = recipes.filter(|recipe| recipe.is_known(&known)).collect();
                let mut ingredients = workshop.ingredients(altar);
                ingredients.sort_by_key(|name| number(name.trim_start_matches("item_")));
                same(packet::products(&recipes, &ingredients).unwrap(), told);
            }
            ["lay", altar, laid, exact, reach] => {
                let (altar, laid) = (number(altar), amounts(laid));
                let ours = workshop.made_of(altar, &laid);
                let ours = ours.map_or_else(|| "-".to_owned(), |recipe| recipe.id.to_string());
                assert_eq!(ours, *exact, "{line:?}");
                let mut ours: Vec<_> = workshop
                    .within_reach(altar, &laid)
                    .map(|(recipe, is_it)| (recipe.id, if is_it { "!" } else { "" }))
                    .collect();
                ours.sort_unstable();
                let ours: Vec<_> = ours
                    .iter()
                    .map(|(id, is_it)| format!("{id}{is_it}"))
                    .collect();
                let ours = if ours.is_empty() {
                    "-".to_owned()
                } else {
                    ours.join(",")
                };
                assert_eq!(ours, *reach, "{line:?}");
            }
            _ => panic!("{line:?}"),
        }
        compared += 1;
    }
    assert_eq!(compared, 1504);
}
