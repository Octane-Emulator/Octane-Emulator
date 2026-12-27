//! Tents, and furniture that has something to say.

use std::sync::Arc;

use polaris_game::furniture::Kind;
use polaris_server::House;
use polaris_server::house::TalkManner;
use polaris_server::sample;

use crate::memory::Tables;
use crate::people::{TALK, WHISPER, careful, grant, line, rooms, say, talk, told, with};
use crate::world::World;

/// Room 1 with something in it.
fn furnish(tables: &mut Tables, kind: &str, name: &str) {
    rooms(tables);
    let mut article = sample::article(1);
    let definition = Arc::make_mut(&mut article.definition);
    definition.kind = Kind::named(kind);
    name.clone_into(&mut definition.name);
    definition.allows_walking = true;
    tables.catalogue = vec![article];
    let mut item = sample::stored(5, 1);
    (item.place.room, item.place.x, item.place.y) = (1, 1, 1);
    tables.furniture.insert(5, item);
}

fn talkative() -> House {
    let manner = TalkManner {
        lines: 1,
        bubble: 28,
    };
    House {
        talkers: [("parrot".to_owned(), manner)].into(),
        furniture_hears: 50,
        ..careful()
    }
}

#[tokio::test]
async fn a_parrot_says_what_the_hotel_has_it_say() {
    let world = World::open(talkative(), |tables| {
        furnish(tables, "talking_furni", "parrot");
        for line in ["parrot.message.0", "parrot.message.1"] {
            tables.texts.insert(line.to_owned(), "Squawk!".to_owned());
        }
        with(tables, 1, |account| {
            grant(account, "acc_anychatcolor");
            grant(account, "cmd_update_texts");
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    // It does not listen to zombies.
    say(&mut one, 1314, "brains", 9).await;
    assert_eq!(line(&mut one, TALK).await, ("brains".to_owned(), 9));
    talk(&mut one, "hello").await;
    assert_eq!(line(&mut one, TALK).await, ("hello".to_owned(), 0));
    assert_eq!(line(&mut one, TALK).await, ("Squawk!".to_owned(), 28));

    tokio::time::sleep(std::time::Duration::from_millis(2600)).await;
    world.change(|tables| tables.texts.clear());
    talk(&mut one, ":update_texts").await;
    told(&mut one, "Updated texts!").await;
    talk(&mut one, "hello").await;
    line(&mut one, TALK).await;
    let (missing, _) = line(&mut one, TALK).await;
    assert!(missing.starts_with("parrot.message.") && missing.ends_with(" not found!"));
}

#[tokio::test]
async fn staff_read_what_is_said_in_a_tent() {
    let world = World::open(careful(), |tables| {
        furnish(tables, "tent", "tent");
        tables
            .texts
            .insert("hotel.room.tent.prefix".to_owned(), "Tipi".to_owned());
        with(tables, 2, |account| grant(account, "acc_see_tentchat"));
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    one.say(3320, |body| {
        body.write_i32(1);
        body.write_i32(1);
    })
    .await;
    tokio::time::sleep(std::time::Duration::from_millis(1600)).await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    talk(&mut one, "secret").await;
    let (heard, _) = line(&mut two, WHISPER).await;
    assert_eq!(heard, "[Tipi] secret");
}
