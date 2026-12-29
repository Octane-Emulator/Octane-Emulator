//! Boxes that change how things look and how the room runs, as far as the hotel has a part in it.

use std::sync::Arc;
use std::time::Duration;

use polaris_game::Definition;
use polaris_game::furniture::Kind;
use polaris_protocol::PacketReader;
use polaris_server::sample;

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World};

const SET: u16 = 1155;
const NOT_SET: u16 = 156;
const SEEN: u16 = 5109;
const FURNITURE_LOOKS: u16 = 1826;
const PEOPLE_LOOK: u16 = 1454;
const SHINES: u16 = 9468;

const SAYS: i32 = 10;
const BOX: i32 = 11;
const LAMP: i32 = 12;

/// The usual rooms, of which the first has a stack for whoever says "hi": a box of this kind, which is set so. Beside it is
/// a lamp.
fn a_stack(behaviour: &'static str, text: &'static str) -> impl FnOnce(&mut Tables) {
    move |tables| {
        rooms(tables);
        let kinds = ["wf_trg_says_something", behaviour, "default"];
        for (article, behaviour) in (1..).zip(kinds) {
            let mut made = sample::article(article);
            made.definition = Arc::new(Definition {
                kind: Kind::named(behaviour),
                height: 0.5,
                allows_walking: true,
                ..(*made.definition).clone()
            });
            tables
                .catalogue
                .retain(|other| other.definition.id != article);
            tables.catalogue.push(made);
        }
        let texts = ["{\"key\":\"hi\"}", text, ""];
        for ((id, article), text) in (SAYS..).zip(1..).zip(texts) {
            let mut item = sample::stored(id, 1);
            item.article = article;
            item.place.room = 1;
            (item.place.x, item.place.y) = if id == LAMP { (1, 1) } else { (2, 2) };
            item.place.z = f64::from(id - SAYS) * 0.5;
            text.clone_into(&mut item.setup);
            tables.furniture.insert(id, item);
        }
    }
}

/// Somebody's client says that it can draw furniture one sees less of.
async fn understand(client: &mut Client) {
    client
        .say(10029, |body| {
            body.write_i32(1);
            body.write_i32(1);
        })
        .await;
}

/// Sends in the form for the effect, with the lamp picked for it.
async fn set(client: &mut Client, numbers: &[i32]) {
    tokio::time::sleep(Duration::from_millis(210)).await;
    client
        .say(2281, |body| {
            body.write_i32(BOX);
            body.write_i32(i32::try_from(numbers.len()).unwrap());
            for &number in numbers {
                body.write_i32(number);
            }
            body.write_string("").unwrap();
            body.write_i32(1);
            body.write_i32(LAMP);
            body.write_i32(0);
            for _ in 0..4 {
                body.write_i32(0);
            }
        })
        .await;
}

fn numbers(body: &[u8], count: usize) -> Vec<i32> {
    let mut body = PacketReader::new(body);
    (0..count).map(|_| body.read_i32().unwrap()).collect()
}

/// How many hundredths are seen of the lamp, if that is told.
fn opacity(body: &[u8]) -> Option<i32> {
    let mut body = PacketReader::new(body);
    let [version, room, count] = [(); 3].map(|()| body.read_i32().unwrap());
    assert_eq!((version, room), (1, 1));
    if count == 0 {
        return None;
    }
    assert_eq!(body.read_i32().unwrap(), LAMP);
    assert!(!body.read_bool().unwrap(), "it stands on the floor");
    Some(body.read_i32().unwrap())
}

#[tokio::test]
async fn how_much_is_seen_is_told_to_whoever_says_that_they_understand_it() {
    let world = World::with(a_stack("wf_act_change_opacity", "")).await;
    let [mut one, mut two] = together(&world).await;
    set(&mut one, &[1, 60, 0]).await;
    let why = text(&mut one, NOT_SET).await;
    assert_eq!(why, "Invalid opacity effect data");
    set(&mut one, &[1, 60, 0, 0]).await;
    one.until(SET).await;
    world
        .keeps(
            |tables| {
                let text = &tables.furniture[&BOX].setup;
                text.contains("\"visibility\":1,\"opacity\":40") && text.contains("[12]")
            },
            true,
        )
        .await;

    understand(&mut two).await;
    assert_eq!(opacity(&two.until(SEEN).await), None, "all is as usual");
    talk(&mut one, "hi").await;
    assert_eq!(opacity(&two.until(SEEN).await), Some(40));
    assert!(!one.before(TALK).await.contains(&SEEN));

    // Whoever comes in later is told of it once they say so as well.
    let mut three = world.log_in(3).await;
    three.go_to(1).await;
    understand(&mut three).await;
    assert_eq!(opacity(&three.until(SEEN).await), Some(40));
}

#[tokio::test]
async fn whoever_comes_in_is_told_of_what_shines() {
    let text =
        "{\"audience\":1,\"highlightType\":1,\"strength\":70,\"color\":255,\"itemIds\":[12]}";
    let world = World::with(a_stack("wf_act_set_highlight", text)).await;
    let [mut one, _two] = together(&world).await;
    talk(&mut one, "hi").await;
    let shines = [1, 70, 255, 0, 0];
    let mut told = vec![1, LAMP];
    told.extend(shines);
    assert_eq!(numbers(&one.until(SHINES).await, 7), told);

    let mut three = world.log_in(3).await;
    three.ask_for_room(1, "").await;
    three.until(1840).await;
    three.say(2300, |_| {}).await;
    let looks = three.until(FURNITURE_LOOKS).await;
    let mut told = vec![0, 1, LAMP];
    told.extend(shines);
    assert_eq!(numbers(&looks, 8), told);
    assert_eq!(numbers(&three.until(PEOPLE_LOOK).await, 2), [0, 0]);
}

#[tokio::test]
async fn how_fast_rollers_go_is_kept_when_a_box_says_so() {
    let world = World::with(|tables| {
        a_stack("wf_act_roller_speed", "{\"delay\":0,\"speed\":7}")(tables);
        with(tables, 1, |account| grant(account, "cmd_setspeed"));
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    talk(&mut one, "hi").await;
    world.keeps(|tables| tables.rooms[&1].roller_speed, 7).await;
    // The command for it goes by that as well.
    talk(&mut one, ":setspeed 3").await;
    told(&mut one, "Succes! Old speed: 7. New Speed: 3.").await;
    world.keeps(|tables| tables.rooms[&1].roller_speed, 3).await;
}
