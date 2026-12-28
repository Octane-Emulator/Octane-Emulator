//! Rooms of one owner that go by the variables and texts of one another.

use std::sync::Arc;
use std::time::Duration;

use polaris_game::furniture::Kind;
use polaris_game::furniture::wired::SharedId;
use polaris_game::{Definition, Held, ItemId, Keeper, Needs};
use polaris_protocol::PacketReader;
use polaris_server::commons;
use polaris_server::furniture::{Catalogue, StoredItem};
use polaris_server::sample;

use crate::memory::{Memory, Tables};
use crate::people::*;
use crate::world::{Client, World};

const NOT_SET: u16 = 156;
const SET: u16 = 1155;
const EXTRA: u16 = 2168;
const MAKER: u16 = 2955;

/// The room that has something to go by, and its boxes: a variable of the room and a text.
const BANK: i32 = 3;
const TILL: i32 = 30;
const NEWS: i32 = 31;

/// The boxes of room 1 that go by them.
const BORROWED: i32 = 10;
const NOTICE: i32 = 11;

/// What each sort of box is by its name, in the order of their articles.
const BEHAVIOURS: [&str; 8] = [
    "wf_var_room",
    "wf_var_reference",
    "wf_xtra_text_output_global",
    "wf_trg_says_something",
    "wf_act_change_var_val",
    "wf_xtra_text_output_variable",
    "wf_act_show_message",
    "wf_act_modify_array",
];

fn lay(tables: &mut Tables, (id, article, room): (i32, i32, i32), x: i32, setup: &str) {
    let mut item = sample::stored(id, 1);
    item.article = article;
    item.place.room = room;
    (item.place.x, item.place.y) = (x, 2);
    item.place.z = f64::from(id % 10) * 0.5;
    setup.clone_into(&mut item.setup);
    tables.furniture.insert(id, item);
}

/// Rooms 1 and 3 belong to user 1. In both whoever says "more" has the till go up by one, and whoever says "what" is
/// told what is in it. In room 1 they are told the news of the bank as well.
pub(crate) fn shared(tables: &mut Tables) {
    rooms(tables);
    let mut bank = sample::room(BANK);
    (bank.owner_id, bank.name) = (1, "Bank".to_owned());
    tables.rooms.insert(BANK, bank);
    for (id, behaviour) in (1..).zip(BEHAVIOURS) {
        let mut article = sample::article(id);
        article.definition = Arc::new(Definition {
            kind: Kind::named(behaviour),
            height: 0.5,
            ..(*article.definition).clone()
        });
        tables.catalogue.push(article);
    }

    lay(
        tables,
        (TILL, 1, BANK),
        0,
        r#"{"variableName":"till","availability":11}"#,
    );
    let news = r#"{"placeholderName":"news","mode":0,"value":"closed"}"#;
    lay(tables, (NEWS, 3, BANK), 0, news);
    let borrowed = format!(
        r#"{{"variableName":"theirs","sourceRoomId":{BANK},"sourceRoomName":"Bank","sourceVariableItemId":{TILL},"sourceVariableName":"till","sourceTargetType":3,"hasValue":true,"readOnly":false}}"#
    );
    lay(tables, (BORROWED, 2, 1), 0, &borrowed);
    let notice = format!(
        r#"{{"placeholderName":"news","mode":1,"value":"","sourceRoomId":{BANK},"sourcePlaceholderName":"news","sourceValue":"as it was"}}"#
    );
    lay(tables, (NOTICE, 3, 1), 0, &notice);

    for (room, first, variable) in [(1, 12, BORROWED), (BANK, 32, TILL)] {
        let what = format!(r#""variableToken":"custom:{variable}","variableItemId":{variable}"#);
        lay(tables, (first, 4, room), 1, r#"{"key":"what"}"#);
        let writes = format!(r#"{{"targetType":3,{what},"displayType":1,"placeholderName":"it"}}"#);
        lay(tables, (first + 1, 6, room), 1, &writes);
        lay(
            tables,
            (first + 2, 7, room),
            1,
            r#"{"message":"$(it) $(news)"}"#,
        );
        lay(tables, (first + 3, 4, room), 2, r#"{"key":"more"}"#);
        let adds = format!(
            r#"{{"destinationTargetType":3,"destinationVariableToken":"custom:{variable}","destinationVariableItemId":{variable},"operation":1,"referenceConstantValue":1}}"#
        );
        lay(tables, (first + 4, 5, room), 2, &adds);
    }
}

/// The same where the till is a list, "more" puts another 6 into it, and "what" asks for the second.
fn shared_list(tables: &mut Tables) {
    const LIST: &str = r#""definition":{"name":"till","valueShape":"array","arrayFormat":"simple","arrayMode":"list","maxEntries":5}"#;
    shared(tables);
    let mut change = |id: i32, change: &dyn Fn(&str) -> String| {
        let item = tables.furniture.get_mut(&id).unwrap();
        item.setup = change(item.setup.trim_end_matches('}'));
    };
    for id in [TILL, BORROWED] {
        change(id, &|setup| format!("{setup},{LIST}}}"));
    }
    for (first, variable) in [(12, BORROWED), (32, TILL)] {
        let second = r#""arrayAddress":{"value":1}"#;
        change(first + 1, &|setup| format!("{setup},{second}}}"));
        change(first + 4, &|_| {
            format!(r#"{{"variableItemId":{variable},"fieldInputs":{{"1":{{"value":"6"}}}}}}"#)
        });
    }
    for id in [16, 36] {
        tables.furniture.get_mut(&id).unwrap().article = 8;
    }
}

/// The numbers of the list as they are in the database.
fn listed(tables: &Tables) -> Vec<i64> {
    let place = (BANK, Keeper::Room, ItemId::new(TILL));
    let rows = tables.rows.get(&place).map(|stored| &stored.rows);
    let rows = rows.into_iter().flatten();
    rows.flat_map(|(_, numbers)| numbers.iter().map(|&(_, number)| number))
        .collect()
}

/// The till as it is in the database.
fn kept(tables: &Tables) -> Option<i32> {
    let place = (BANK, Keeper::Room, ItemId::new(TILL));
    tables.variables.get(&place).and_then(|held| held.number)
}

/// Has so much be in it before anything is open.
fn fill(tables: &mut Tables, number: i32) {
    let held = Held {
        number: Some(number),
        since: 0,
        changed: 5,
    };
    let place = (BANK, Keeper::Room, ItemId::new(TILL));
    tables.variables.insert(place, held);
}

/// What somebody is told is in the till, and the news, once word has gone round.
pub(crate) async fn told(client: &mut Client) -> String {
    tokio::time::sleep(Duration::from_millis(250)).await;
    talk(client, "what").await;
    line(client, WHISPER).await.0
}

/// Sends in a form for a box, once it is long enough after the last.
async fn set(client: &mut Client, header: u16, id: i32, numbers: &[i32], text: &str, of: &[&str]) {
    tokio::time::sleep(Duration::from_millis(210)).await;
    client
        .say(header, |body| {
            body.write_i32(id);
            body.write_i32(numbers.len().try_into().unwrap());
            for &number in numbers {
                body.write_i32(number);
            }
            body.write_string(text).unwrap();
            // No furniture, nor sources.
            for _ in 0..3 {
                body.write_i32(0);
            }
            body.write_i32(of.len().try_into().unwrap());
            for variable in of {
                body.write_string(variable).unwrap();
            }
            body.write_i32(0);
        })
        .await;
}

/// A copy as it is stored, once what it is set to has this in it.
async fn stored(world: &World, id: i32, what: &str) -> StoredItem {
    for _ in 0..500 {
        let stored = world.change(|tables| tables.furniture[&id].clone());
        if stored.setup.contains(what) {
            return stored;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("{what:?} is not written down for {id}");
}

#[tokio::test]
async fn what_is_done_in_either_of_two_rooms_is_so_in_both_and_in_the_database() {
    let world = World::with(shared).await;
    let mut here = world.log_in(1).await;
    here.go_to(1).await;
    let mut there = world.log_in(7).await;
    there.go_to(BANK).await;

    talk(&mut here, "more").await;
    heard(&mut here).await;
    assert_eq!(told(&mut there).await, "1 closed");
    talk(&mut there, "more").await;
    heard(&mut there).await;
    assert_eq!(told(&mut here).await, "2 closed");
    world.keeps(kept, Some(2)).await;
}

#[tokio::test]
async fn a_table_is_the_same_in_two_rooms_and_there_when_they_open_again() {
    let world = World::with(shared_list).await;
    let mut here = world.log_in(1).await;
    here.go_to(1).await;
    let mut there = world.log_in(7).await;
    there.go_to(BANK).await;

    talk(&mut here, "more").await;
    heard(&mut here).await;
    assert_eq!(told(&mut there).await, " closed", "there is only one");
    talk(&mut there, "more").await;
    heard(&mut there).await;
    assert_eq!(told(&mut here).await, "6 closed");
    world.keeps(listed, vec![6, 6]).await;

    here.go_to(2).await;
    there.go_to(2).await;
    here.go_to(1).await;
    assert_eq!(told(&mut here).await, "6 closed");
    here.go_to(BANK).await;
    assert_eq!(told(&mut here).await, "6 closed");
}

#[tokio::test]
async fn a_room_that_opens_knows_what_is_in_another_that_does_not() {
    let world = World::with(|tables| {
        shared(tables);
        fill(tables, 40);
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    assert_eq!(told(&mut one).await, "40 closed");
    talk(&mut one, "more").await;
    heard(&mut one).await;
    world.keeps(kept, Some(41)).await;

    // What it has written is there when the other opens, and in itself when it opens again.
    one.go_to(BANK).await;
    assert_eq!(told(&mut one).await, "41 closed");
    talk(&mut one, "more").await;
    heard(&mut one).await;
    one.go_to(1).await;
    assert_eq!(told(&mut one).await, "42 closed");
}

#[tokio::test]
async fn what_is_done_while_a_room_opens_is_not_lost_on_it() {
    let world = World::with(|tables| {
        shared(tables);
        let slow = Duration::from_millis(300);
        tables.slow_to_furnish.insert(1, slow);
    })
    .await;
    let mut there = world.log_in(7).await;
    there.go_to(BANK).await;
    let mut here = world.log_in(1).await;
    here.ask_for_room(1, "").await;
    here.until(1840).await;
    here.say(2300, |_| {}).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    talk(&mut there, "more").await;
    heard(&mut there).await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(told(&mut here).await, "1 closed");
}

#[tokio::test]
async fn an_owner_chooses_a_variable_of_another_room() {
    let world = World::with(|tables| {
        shared(tables);
        fill(tables, 8);
        tables.furniture.get_mut(&BORROWED).unwrap().setup = String::new();
        let mut foreign = sample::room(4);
        foreign.owner_id = 9;
        tables.rooms.insert(4, foreign);
        let till = r#"{"variableName":"foreign","availability":11}"#;
        lay(tables, (40, 1, 4), 0, till);
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    assert_eq!(told(&mut one).await, "0 closed", "it borrows nothing");

    one.say(210, |body| {
        body.write_i32(BORROWED);
        body.write_i32(0);
    })
    .await;
    let shown = one.until(MAKER).await;
    let has = |text: &str| {
        shown
            .windows(text.len())
            .any(|part| part == text.as_bytes())
    };
    assert!(has("Bank") && has("room:30"));
    assert!(!has("foreign"), "it is somebody else's");

    set(&mut one, 2310, BORROWED, &[0], "theirs", &["room:40"]).await;
    one.until(NOT_SET).await;
    set(&mut one, 2310, BORROWED, &[0], "theirs", &["room:30"]).await;
    one.until(SET).await;
    let kept = stored(&world, BORROWED, "sourceRoomId").await.setup;
    assert!(kept.contains(r#""sourceRoomId":3"#) && kept.contains(r#""readOnly":false"#));
    assert_eq!(told(&mut one).await, "8 closed");
}

#[tokio::test]
async fn a_form_that_is_sent_in_while_another_is_looked_up_is_not_lost() {
    let world = World::with(|tables| {
        shared(tables);
        tables.slow_to_look_around = Duration::from_millis(400);
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    one.say(210, |body| {
        body.write_i32(BORROWED);
        body.write_i32(0);
    })
    .await;
    let text = "greeting\tnews";
    set(&mut one, 1883, NOTICE, &[1, 0, BANK], text, &[]).await;
    one.until(MAKER).await;
    one.until(SET).await;
    stored(&world, NOTICE, r#""placeholderName":"greeting""#).await;
}

#[tokio::test]
async fn a_text_that_is_changed_in_one_room_reads_so_in_the_other() {
    let world = World::with(shared).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let mut seven = world.log_in(7).await;
    seven.go_to(BANK).await;
    one.go_to(BANK).await;
    one.say(210, |body| {
        body.write_i32(NEWS);
        body.write_i32(0);
    })
    .await;
    let shown = one.until(EXTRA).await;
    let mut body = PacketReader::new(&shown);
    // Nothing is picked, and nothing can be.
    while body.read_i32().unwrap() != NEWS {}
    let typed = body.read_string().unwrap().into_owned();
    assert!(typed.starts_with("news\tclosed\t"), "{typed}");

    seven.go_to(1).await;
    assert_eq!(told(&mut seven).await, "0 closed");
    set(&mut one, 1883, NEWS, &[0, 0, 0], "news\topen", &[]).await;
    one.until(SET).await;
    assert_eq!(told(&mut seven).await, "0 open");
}

#[tokio::test]
async fn what_another_room_offers_is_gone_with_it() {
    let world = World::with(|tables| {
        shared(tables);
        fill(tables, 6);
        tables.standing(1, 1).has_rights = true;
    })
    .await;
    let mut seven = world.log_in(7).await;
    seven.go_to(1).await;
    let mut one = world.log_in(1).await;
    one.go_to(BANK).await;
    one.say(532, |body| body.write_i32(BANK)).await;
    world
        .keeps(|tables| tables.rooms.contains_key(&BANK), false)
        .await;
    assert_eq!(told(&mut seven).await, "0 as it was");
    talk(&mut seven, "more").await;
    heard(&mut seven).await;
    assert_eq!(told(&mut seven).await, "0 as it was");

    // Nor is anything left of it for when the room opens again.
    seven.go_to(2).await;
    one.go_to(1).await;
    assert_eq!(told(&mut one).await, "0 as it was");
}

#[test]
fn nobody_borrows_from_rooms_that_are_gone_or_nobodys() {
    let memory = Memory::default();
    let catalogue = {
        let mut tables = memory.tables.lock().unwrap();
        shared(&mut tables);
        fill(&mut tables, 6);
        tables.catalogue.drain(..).collect::<Catalogue>()
    };
    let till = SharedId {
        room: BANK,
        item: ItemId::new(TILL),
    };
    let needs = Needs {
        rooms: [BANK].into(),
        variables: [till].into(),
    };
    let loan = || commons::loan(&memory, &catalogue, &needs, now()).unwrap();
    assert_eq!((loan().offers.len(), loan().held.len()), (1, 1));
    let neighbours = |owner| {
        let found = commons::neighbours(&memory, &catalogue, (owner, 1), now());
        found.unwrap().len()
    };
    assert_eq!([neighbours(1), neighbours(9)], [1, 0]);

    // Somebody's hand has been in the database, and what the room had is still there.
    let change = |change: fn(&mut Tables)| change(&mut memory.tables.lock().unwrap());
    change(|tables| tables.rooms.get_mut(&BANK).unwrap().owner_id = 0);
    assert_eq!(neighbours(0), 0);
    change(|tables| drop(tables.rooms.remove(&BANK)));
    assert_eq!((loan().offers.len(), loan().held.len()), (0, 0));
}
