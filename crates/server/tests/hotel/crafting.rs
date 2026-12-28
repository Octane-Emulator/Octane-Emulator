//! Making furniture out of other furniture.

use std::sync::Arc;

use polaris_protocol::PacketReader;
use polaris_server::craft::{Recipes, StoredRecipe};
use polaris_server::sample;

use crate::memory::Tables;
use crate::people::{rooms, with};
use crate::world::{Client, World, number};

const PRODUCTS: u16 = 1000;
const RECIPE: u16 = 2774;
const RESULT: u16 = 618;
const WITHIN_REACH: u16 = 2124;
const SOLD_OUT: u16 = 377;
const NEW: u16 = 2103;
const REMOVED: u16 = 159;
const OUT_OF_DATE: u16 = 3151;

const LOOK: u16 = 1173;
const WEIGH: u16 = 3086;
const READ: u16 = 633;
const MAKE: u16 = 3591;
const TRY: u16 = 1251;

/// The table in room 1.
const ALTAR: i32 = 5;

fn recipe(id: i32, name: &str, ingredients: &[(i32, i32)]) -> StoredRecipe {
    StoredRecipe {
        id,
        name: name.to_owned(),
        reward: 10 + id,
        achievement: String::new(),
        is_secret: false,
        left: None,
        ingredients: ingredients.to_vec(),
    }
}

/// Room 1 has a table, on which a lamp is made of two pieces of wood and a stone, a crown of three stones by whoever finds
/// out, and one hat of a piece of wood. User 2 has wood, 21 to 23, and stones, 31 to 34.
pub(crate) fn table(tables: &mut Tables) {
    rooms(tables);
    let names = [
        (1, "wood"),
        (2, "stone"),
        (3, "altar"),
        (11, "lamp_furni"),
        (12, "crown_furni"),
        (13, "hat_furni"),
    ];
    for (article, name) in names {
        let mut sample = sample::article(article);
        name.clone_into(&mut Arc::make_mut(&mut sample.definition).name);
        tables.catalogue.push(sample);
    }
    let mut altar = sample::stored(ALTAR, 1);
    altar.article = 3;
    (altar.place.room, altar.place.x, altar.place.y) = (1, 2, 1);
    tables.furniture.insert(ALTAR, altar);
    for (article, ids) in [(1, 21..24), (2, 31..35)] {
        for id in ids {
            let mut item = sample::stored(id, 2);
            item.article = article;
            tables.furniture.insert(id, item);
        }
    }
    let mut crown = recipe(2, "crown", &[(2, 3)]);
    crown.is_secret = true;
    let mut hat = recipe(3, "hat", &[(1, 1)]);
    hat.left = Some(1);
    tables.recipes = Recipes {
        recipes: vec![recipe(1, "lamp", &[(1, 2), (2, 1)]), crown, hat],
        altars: vec![(3, 1), (3, 2), (3, 3)],
    };
}

/// Somebody in room 1, whose things are known.
async fn come(world: &World, user: i32) -> Client {
    let mut client = world.log_in(user).await;
    client.say(3150, |_| {}).await;
    client.until(994).await;
    client.go_to(1).await;
    client.so_far().await;
    client
}

async fn lay(client: &mut Client, how: u16, items: &[i32]) {
    client
        .say(how, |body| {
            body.write_i32(ALTAR);
            body.write_i32(items.len().try_into().unwrap());
            for item in items {
                body.write_i32(*item);
            }
        })
        .await;
}

async fn make(client: &mut Client, name: &str) {
    client
        .say(MAKE, |body| {
            body.write_i32(ALTAR);
            body.write_string(name).unwrap();
        })
        .await;
}

fn words(body: &mut PacketReader<'_>, count: i32) -> Vec<String> {
    (0..count)
        .map(|_| body.read_string().unwrap().into_owned())
        .collect()
}

/// What can be made, and what it takes.
async fn look(client: &mut Client) -> (Vec<String>, Vec<String>) {
    client.say(LOOK, |body| body.write_i32(ALTAR)).await;
    let told = client.until(PRODUCTS).await;
    let mut body = PacketReader::new(&told);
    let count = body.read_i32().unwrap();
    let products = words(&mut body, count * 2);
    let count = body.read_i32().unwrap();
    (products, words(&mut body, count))
}

/// What was made, if anything was.
async fn result(client: &mut Client) -> Option<Vec<String>> {
    let told = client.until(RESULT).await;
    let mut body = PacketReader::new(&told);
    body.read_bool().unwrap().then(|| words(&mut body, 2))
}

async fn weigh(client: &mut Client, items: &[i32]) -> (i32, bool) {
    lay(client, WEIGH, items).await;
    let told = client.until(WITHIN_REACH).await;
    let mut body = PacketReader::new(&told);
    (body.read_i32().unwrap(), body.read_bool().unwrap())
}

/// The furniture of user 2, by its kind.
fn theirs(tables: &Tables) -> Vec<i32> {
    let items = tables.furniture.values().filter(|item| item.owner == 2);
    let mut kinds: Vec<i32> = items.map(|item| item.article).collect();
    kinds.sort_unstable();
    kinds
}

#[tokio::test]
async fn a_lamp_is_made_by_its_recipe() {
    let world = World::with(table).await;
    let mut maker = come(&world, 2).await;
    let (products, ingredients) = look(&mut maker).await;
    assert_eq!(products, ["lamp", "lamp_furni", "hat", "hat_furni"]);
    assert_eq!(ingredients, ["wood", "stone"]);

    maker
        .say(READ, |body| body.write_string("lamp").unwrap())
        .await;
    let told = maker.until(RECIPE).await;
    let right = [
        &[0, 0, 0, 2, 0, 0, 0, 2][..],
        b"\0\x04wood\0\0\0\x01\0\x05stone",
    ];
    assert_eq!(told, right.concat());

    make(&mut maker, "lamp").await;
    let made = result(&mut maker).await.unwrap();
    assert_eq!(made, ["lamp", "lamp_furni"]);
    let new = maker.until(NEW).await;
    let new = i32::from_be_bytes(*new.last_chunk().unwrap());
    let mut gone = Vec::new();
    for _ in 0..3 {
        gone.push(number(&maker.until(REMOVED).await));
    }
    assert_eq!(gone, [21, 22, 31]);
    maker.until(OUT_OF_DATE).await;
    assert_eq!(world.change(|t| theirs(t)), [1, 2, 2, 2, 11]);
    assert_eq!(world.change(|t| t.furniture[&new].article), 11);

    // There is not enough wood for another, and nothing is taken for it.
    make(&mut maker, "lamp").await;
    assert_eq!(result(&mut maker).await, None);
    assert_eq!(world.change(|t| theirs(t)), [1, 2, 2, 2, 11]);
}

#[tokio::test]
async fn a_secret_is_found_out_by_laying_the_right_things() {
    let world = World::with(table).await;
    let mut maker = come(&world, 2).await;
    // Nobody is told of it.
    make(&mut maker, "crown").await;
    assert_eq!(result(&mut maker).await, None);
    maker
        .say(READ, |body| body.write_string("crown").unwrap())
        .await;
    assert!(!maker.so_far().await.contains(&RECIPE));

    // A stone may become a lamp or a crown.
    assert_eq!(weigh(&mut maker, &[31]).await, (2, false));
    assert_eq!(weigh(&mut maker, &[31, 32]).await, (1, false));
    assert_eq!(weigh(&mut maker, &[31, 32, 33]).await, (0, true));
    assert_eq!(weigh(&mut maker, &[31, 32, 33, 34]).await, (0, false));
    assert_eq!(weigh(&mut maker, &[21, 32, 33]).await, (0, false));
    maker.breathe().await;

    lay(&mut maker, TRY, &[31, 32, 33]).await;
    let made = result(&mut maker).await.unwrap();
    assert_eq!(made, ["crown", "crown_furni"]);
    maker.until(OUT_OF_DATE).await;
    assert_eq!(world.change(|tables| tables.found.clone()), [(2, 2)]);
    assert_eq!(world.change(|t| theirs(t)), [1, 1, 1, 2, 12]);
    let (products, _) = look(&mut maker).await;
    assert!(products.contains(&"crown".to_owned()), "{products:?}");
}

#[tokio::test]
async fn whoever_knows_a_secret_makes_it_by_name() {
    let world = World::with(|tables| {
        table(tables);
        with(tables, 2, |account| account.recipes = vec![2]);
    })
    .await;
    let mut maker = come(&world, 2).await;
    assert_eq!(weigh(&mut maker, &[31]).await, (1, false));
    assert_eq!(weigh(&mut maker, &[31, 32, 33]).await, (0, true));
    make(&mut maker, "crown").await;
    assert!(result(&mut maker).await.is_some());
    assert!(world.change(|tables| tables.found.is_empty()));
}

#[tokio::test]
async fn the_last_of_something_is_made_once() {
    let world = World::with(table).await;
    let mut maker = come(&world, 2).await;
    make(&mut maker, "hat").await;
    assert!(result(&mut maker).await.is_some());
    maker.until(OUT_OF_DATE).await;
    make(&mut maker, "hat").await;
    maker.until(SOLD_OUT).await;
    maker
        .say(READ, |body| body.write_string("hat").unwrap())
        .await;
    maker.until(SOLD_OUT).await;
    lay(&mut maker, TRY, &[22]).await;
    maker.until(SOLD_OUT).await;
    assert_eq!(world.change(|t| theirs(t)), [1, 1, 2, 2, 2, 2, 13]);
}

#[tokio::test]
async fn nothing_is_lost_when_the_database_has_no_more() {
    let world = World::with(table).await;
    let mut maker = come(&world, 2).await;
    // Something else has counted there.
    world.change(|tables| tables.recipes.recipes[2].left = Some(0));
    make(&mut maker, "hat").await;
    maker.until(SOLD_OUT).await;
    assert_eq!(world.change(|t| theirs(t)), [1, 1, 1, 2, 2, 2, 2]);
    // They still have all of it.
    make(&mut maker, "lamp").await;
    assert!(result(&mut maker).await.is_some());
}

#[tokio::test]
async fn what_is_laid_has_to_be_theirs_and_there_once() {
    let world = World::with(|tables| {
        table(tables);
        let mut other = tables.furniture[&31].clone();
        (other.id, other.owner) = (41, 3);
        tables.furniture.insert(41, other);
        // It is rented.
        tables.furniture.get_mut(&34).unwrap().rented_until = Some(i64::from(i32::MAX));
    })
    .await;
    let mut maker = come(&world, 2).await;
    let too_many: Vec<i32> = (1..=51).collect();
    for laid in [
        &[][..],
        &[31, 32, 32],
        &[31, 32, 41],
        &[31, 32, 34],
        &[31, 32],
        &too_many,
    ] {
        maker.breathe().await;
        lay(&mut maker, TRY, laid).await;
        assert_eq!(result(&mut maker).await, None, "{laid:?}");
    }
    assert_eq!(world.change(|t| theirs(t)).len(), 7);
}

#[tokio::test]
async fn nothing_is_made_where_there_is_no_table() {
    let world = World::with(table).await;
    let mut maker = world.log_in(2).await;
    maker.say(3150, |_| {}).await;
    maker.until(994).await;
    make(&mut maker, "lamp").await;
    assert_eq!(result(&mut maker).await, None, "in no room");
    maker.go_to(2).await;
    make(&mut maker, "lamp").await;
    assert_eq!(result(&mut maker).await, None, "in a room without one");
    maker.say(LOOK, |body| body.write_i32(ALTAR)).await;
    assert!(!maker.so_far().await.contains(&PRODUCTS));
}
