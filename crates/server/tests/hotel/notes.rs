//! Notes on the walls, and commands that are written like one.

use std::sync::Arc;
use std::time::Duration;

use polaris_game::furniture::{Kind, Mount};
use polaris_protocol::PacketReader;
use polaris_server::chat::Word;
use polaris_server::furniture::StoredItem;
use polaris_server::{House, sample};

use crate::memory::Tables;
use crate::people::{WHISPER, grant, line, talk, told, with};
use crate::world::{Client, World, number};

const HUNG: u16 = 2187;
const CHANGED: u16 = 2009;
const READ: u16 = 2202;
const TORN_OFF: u16 = 3208;
const WRITE_ON: u16 = 2366;
const TAKEN: u16 = 159;
const DANCE: u16 = 2233;

/// Room 1 belongs to user 1. User 2 has note 5, and there is a pole if that is said.
fn notes(has_pole: bool) -> impl FnOnce(&mut Tables) {
    move |tables| {
        let mut room = sample::room(1);
        (room.owner_id, room.owner_name) = (1, "user-1".to_owned());
        tables.rooms.insert(1, room);
        for (id, kind) in [(1, "postit"), (2, "sticky_pole")] {
            let mut article = sample::article(id);
            let definition = Arc::make_mut(&mut article.definition);
            (definition.kind, definition.mount) = (Kind::named(kind), Mount::Wall);
            tables.catalogue.push(article);
        }
        tables.furniture.insert(5, sample::stored(5, 2));
        if has_pole {
            let mut pole = StoredItem {
                article: 2,
                ..sample::stored(6, 1)
            };
            pole.place.room = 1;
            ":w=1,1 l=1,1 l".clone_into(&mut pole.place.wall);
            tables.furniture.insert(6, pole);
        }
    }
}

fn house() -> House {
    let mut house = World::house();
    house.notes.longest = 20;
    "%username%:\\r".clone_into(&mut house.notes.heading);
    house.watch.reports_forgery = true;
    house.furniture.notes = 200;
    house
}

/// Nobody may write on notes more often than this.
async fn wait_a_little() {
    tokio::time::sleep(Duration::from_millis(150)).await;
}

async fn stick(client: &mut Client) {
    client
        .say(2248, |body| {
            body.write_i32(5);
            body.write_string(":w=1,1 l=2,2 l").unwrap();
        })
        .await;
}

async fn write(client: &mut Client, item: i32, colour: &str, text: &str) {
    client
        .say(3666, |body| {
            body.write_i32(item);
            body.write_string(colour).unwrap();
            body.write_string(text).unwrap();
        })
        .await;
}

async fn leave(client: &mut Client, item: i32, text: &str) {
    client
        .say(3283, |body| {
            body.write_i32(item);
            body.write_string("").unwrap();
            body.write_string("ff9cff").unwrap();
            body.write_string(text).unwrap();
        })
        .await;
}

async fn read(client: &mut Client) -> String {
    client.say(3964, |body| body.write_i32(5)).await;
    let told = client.until(READ).await;
    let mut told = PacketReader::new(&told);
    assert_eq!(told.read_string().unwrap(), "5");
    told.read_string().unwrap().into_owned()
}

#[tokio::test]
async fn a_visitor_leaves_a_note_at_the_pole() {
    let world = World::open(house(), notes(true)).await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;
    let mut guest = world.log_in(2).await;
    guest.go_to(1).await;
    // Not in the way anything else is put down.
    guest
        .say(1258, |body| {
            body.write_string("5 :w=1,1 l=2,2 l").unwrap();
        })
        .await;
    stick(&mut guest).await;
    // The room says the one and the hotel the other, in no order.
    let (mut taken, mut asked) = (None, None);
    while taken.is_none() || asked.is_none() {
        match guest.next().await.unwrap() {
            (TAKEN, body) => taken = Some(number(&body)),
            (WRITE_ON, body) => asked = Some(number(&body)),
            _ => {}
        }
    }
    assert_eq!((taken, asked), (Some(5), Some(5)));
    owner.until(HUNG).await;

    leave(&mut guest, 5, "hello\tyou").await;
    owner.until(CHANGED).await;
    assert_eq!(read(&mut owner).await, "FF9CFF user-2:\rhelloyou");
    world
        .wait_for(|tables| {
            let note = &tables.furniture[&5];
            note.owner == 1 && note.state == "FF9CFF user-2:\rhelloyou"
        })
        .await;

    owner.say(3336, |body| body.write_i32(5)).await;
    guest.until(TORN_OFF).await;
    world
        .wait_for(|tables| !tables.furniture.contains_key(&5))
        .await;
}

#[tokio::test]
async fn what_is_written_on_a_note_is_looked_at() {
    let world = World::open(house(), |tables| {
        notes(false)(tables);
        let note = tables.furniture.get_mut(&5).unwrap();
        note.place.room = 1;
        note.place.wall = ":w=1,1 l=1,1 l".to_owned();
        "FFFF33".clone_into(&mut note.state);
        tables.words.push(Word {
            text: "darn".to_owned(),
            replacement: "oh".to_owned(),
            ..Word::default()
        });
        let text = "%username%: %amount% of %limit%";
        tables
            .texts
            .insert("scripter.warning.sticky.size".to_owned(), text.to_owned());
    })
    .await;
    let mut guest = world.log_in(2).await;
    guest.go_to(1).await;
    // There is no such colour, and this is too long.
    write(&mut guest, 5, "FFFFFF", "hello").await;
    wait_a_little().await;
    write(&mut guest, 5, "9CCEFF", "one and twenty signs.").await;
    world.wait_for(|tables| !tables.calls.is_empty()).await;
    world.change(|tables| assert_eq!(tables.calls[0].text, "user-2: 21 of 20"));
    wait_a_little().await;
    write(&mut guest, 5, "9cceff", "darn it").await;
    guest.until(CHANGED).await;
    assert_eq!(read(&mut guest).await, "9CCEFF oh it");
}

#[tokio::test]
async fn whoever_touches_the_pole_hears_what_it_is_for() {
    let world = World::open(house(), notes(true)).await;
    let mut guest = world.log_in(2).await;
    guest.go_to(1).await;
    guest
        .say(210, |body| {
            body.write_i32(6);
            body.write_i32(0);
        })
        .await;
    let what = "Place a sticky note from your inventory on a wall to leave a message!";
    assert_eq!(line(&mut guest, WHISPER).await.0, what);
}

#[tokio::test]
async fn several_commands_are_written_at_once() {
    let world = World::open(house(), |tables| {
        notes(false)(tables);
        with(tables, 1, |account| {
            grant(account, "cmd_multi");
            grant(account, "cmd_dance");
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;

    talk(&mut two, ":multi").await;
    told(&mut two, "You do not have permission to use this command.").await;
    leave(&mut two, -1234, ":dance 1").await;
    talk(&mut one, ":multi").await;
    assert_eq!(number(&one.until(WRITE_ON).await), -1234);
    leave(&mut one, -1234, ":nonsense\r:shutdown\r\r  :dance 2 \r").await;
    let danced = two.until(DANCE).await;
    let mut danced = PacketReader::new(&danced);
    danced.read_i32().unwrap();
    assert_eq!(danced.read_i32().unwrap(), 2);
    // The first thing they hear is of the dance, and so nothing of what came before.
    told(&mut one, "You are now doing dance 2!").await;
}
