//! The creator tools, in which whoever builds with wired looks after that of a room.

use std::sync::Arc;
use std::time::Duration;

use polaris_game::furniture::Kind;
use polaris_game::{Definition, MonitorRules};
use polaris_protocol::PacketReader;
use polaris_server::sample;
use polaris_server::wired::Masks;

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World};

const RIGHTS: u16 = 780;
const TROUBLES: u16 = 15;
const PAGE: u16 = 918;
const FOLLOW: u16 = 2023;
const STATES: u16 = 1453;
const STATS: u16 = 1891;
const NOTICE_WITH_LINK: u16 = 1992;
const ALERT: u16 = 3801;
const EVERYTHING: u16 = 5101;
const RULES: u16 = 5102;

/// The furniture of room 1: a stack that goes off when somebody says `go`, and a lamp.
const SAYS: i32 = 10;
const ACTS: i32 = 11;
const LAMP: i32 = 20;

/// The usual rooms, with an effect of some sort in room 1 and what that is set to.
fn with_effect(behaviour: &'static str, setup: &'static str) -> impl FnOnce(&mut Tables) {
    move |tables| {
        rooms(tables);
        let behaviours = ["wf_trg_says_something", behaviour, "default"];
        for (id, behaviour) in (1..).zip(behaviours) {
            let mut article = sample::article(id);
            article.definition = Arc::new(Definition {
                kind: Kind::named(behaviour),
                height: 0.5,
                allows_walking: true,
                states: 3,
                ..(*article.definition).clone()
            });
            tables.catalogue.push(article);
        }
        let copies = [
            (SAYS, 1, (2, 2), r#"{"key":"go"}"#),
            (ACTS, 2, (2, 2), setup),
            (LAMP, 3, (1, 1), ""),
        ];
        for (id, article, (x, y), setup) in copies {
            let mut item = sample::stored(id, 1);
            item.article = article;
            item.place.room = 1;
            (item.place.x, item.place.y) = (x, y);
            item.place.z = if id == ACTS { 0.5 } else { 0.0 };
            setup.clone_into(&mut item.setup);
            tables.furniture.insert(id, item);
        }
    }
}

fn with_log(tables: &mut Tables) {
    let setup = r#"{"message":"somebody was here","delay":0,"userSource":0,"logLevel":1}"#;
    with_effect("wf_act_log", setup)(tables);
}

/// Who may do what: the masks, then what of it the one who is told may do, and the clocks.
pub(crate) fn rules(body: &[u8]) -> (i32, i32, [bool; 3], String) {
    let mut body = PacketReader::new(body);
    assert_eq!(body.read_i32().unwrap(), 1, "it is about room 1");
    let (inspect, modify) = (body.read_i32().unwrap(), body.read_i32().unwrap());
    let may = [(); 3].map(|()| body.read_bool().unwrap());
    (
        inspect,
        modify,
        may,
        body.read_string().unwrap().into_owned(),
    )
}

/// Waits for long enough that the hotel takes the next question of the same sort.
async fn a_while() {
    tokio::time::sleep(Duration::from_millis(260)).await;
}

async fn set_rules(client: &mut Client, modify: i32, inspect: i32, timezone: &str) {
    client
        .say(1936, |body| {
            body.write_i32(modify);
            body.write_i32(inspect);
            body.write_string(timezone).unwrap();
        })
        .await;
}

#[tokio::test]
async fn a_word_opens_the_menu_of_whoever_may_look_into_boxes() {
    let world = World::with(rooms).await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut one, ":wired").await;
    assert_eq!(text(&mut one, FOLLOW).await, "wired-tools/show");
    talk(&mut two, ":wired").await;
    assert_eq!(text(&mut two, FOLLOW).await, "wired-tools/invalid");
}

#[tokio::test]
async fn the_owner_says_who_may_do_what_and_by_which_clocks() {
    let world = World::with(rooms).await;
    let [mut one, mut two] = together(&world).await;
    two.say(10022, |_| {}).await;
    let nothing = (0, 0, [false; 3], String::new());
    assert_eq!(rules(&two.until(RULES).await), nothing);

    // It is not theirs to say.
    set_rules(&mut two, 2, 1, "Europe/Rome").await;
    assert_eq!(rules(&two.until(RULES).await), nothing);

    // Whoever may set boxes may look into them, and of a group those who run it are in it.
    set_rules(&mut one, 4, 1, " Europe/Rome ").await;
    let rome = || "Europe/Rome".to_owned();
    assert_eq!(rules(&one.until(RULES).await), (13, 12, [true; 3], rome()));
    let may = [true, false, false];
    assert_eq!(rules(&two.until(RULES).await), (13, 12, may, rome()));
    world
        .wait_for(|tables| {
            let masks = Masks {
                inspect: 13,
                modify: 12,
            };
            let room = &tables.rooms[&1];
            room.wired == Some(masks) && room.timezone == "Europe/Rome"
        })
        .await;

    // A client of old says nothing of the clocks, and asks for all of it in the same way.
    a_while().await;
    one.say(10023, |body| {
        body.write_i32(2);
        body.write_i32(0);
    })
    .await;
    assert_eq!(rules(&two.until(RULES).await), (0, 0, [false; 3], rome()));
    a_while().await;
    one.until(RULES).await;
    one.say(10023, |_| {}).await;
    assert_eq!(rules(&one.until(RULES).await), (2, 0, [true; 3], rome()));
}

#[tokio::test]
async fn whoever_gets_rights_hears_what_they_may_do_now() {
    let world = World::with(|tables| {
        rooms(tables);
        tables.rooms.get_mut(&1).unwrap().wired = Some(Masks {
            inspect: 2,
            modify: 2,
        });
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    one.say(808, |body| body.write_i32(2)).await;
    let may = [true, true, false];
    assert_eq!(rules(&two.until(RULES).await), (2, 2, may, String::new()));
}

#[tokio::test]
async fn the_monitor_shows_what_comes_up() {
    let world = World::with(with_log).await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut two, "go").await;
    one.until(STATES).await;

    one.say(1957, |_| {}).await;
    let stats = one.until(STATS).await;
    let mut stats = PacketReader::new(&stats);
    assert!(stats.read_f64().unwrap() > 0.0, "there has been some work");
    assert!((stats.read_f64().unwrap() - 10_000.0).abs() < 0.1);
    assert!(!stats.read_bool().unwrap());
    assert_eq!(stats.read_i32().unwrap(), 3, "pieces on the floor");

    one.say(1132, |_| {}).await;
    let troubles = one.until(TROUBLES).await;
    let written = troubles.windows(9).position(|name| name == b"WIRED_LOG");
    let count = &troubles[written.unwrap() + 9..];
    // Its sort comes before the count.
    let mut count = PacketReader::new(count);
    count.read_string().unwrap();
    assert_eq!(count.read_i32().unwrap(), 1);

    one.say(3882, |body| {
        for number in [1, 20, 1, 1] {
            body.write_i32(number);
        }
        body.write_string("HERE").unwrap();
    })
    .await;
    let page = one.until(PAGE).await;
    let line = b"somebody was here [user-2]";
    assert!(page.windows(line.len()).any(|part| part == line));

    one.say(10021, |body| body.write_i32(1)).await;
    let everything = one.until(EVERYTHING).await;
    assert!(!everything.windows(line.len()).any(|part| part == line));

    // Nobody else is shown any of it.
    for header in [1957, 1132, 1632, 10021] {
        two.say(header, |_| {}).await;
    }
    let told = two.so_far().await;
    let is_shown = |header: &u16| [STATS, TROUBLES, EVERYTHING].contains(header);
    assert!(!told.iter().any(is_shown), "{told:?}");
}

#[tokio::test]
async fn a_room_is_closed_and_opened_again_with_everybody_in_it() {
    let world = World::with(with_log).await;
    let [mut one, mut two] = together(&world).await;
    // They may not.
    two.say(3761, |body| body.write_bool(false)).await;
    assert!(!two.so_far().await.contains(&122));

    one.say(248, |body| {
        for number in [LAMP, 3, 1, 4] {
            body.write_i32(number);
        }
    })
    .await;
    let is_at = |tables: &Tables, x| tables.furniture[&LAMP].place.x == x;
    world.wait_for(|tables| is_at(tables, 3)).await;

    one.say(3761, |body| body.write_bool(true)).await;
    world.wait_for(|tables| is_at(tables, 1)).await;
    // They are sent back into it.
    one.go_to(1).await;
    two.go_to(1).await;
    world.people_in(1, 2).await;
    assert_eq!(
        world.change(|tables| tables.furniture[&LAMP].place.rotation),
        0
    );
}

#[tokio::test]
async fn furniture_is_put_back_as_it_was_when_a_box_was_set() {
    let setup = r#"{"state":true,"direction":true,"position":true,"altitude":false,"items":
        [{"item_id":20,"state":"2","rotation":2,"x":3,"y":3,"z":0.0}],"delay":0,"furniSource":100}"#;
    let world = World::with(with_effect("wf_act_match_to_sshot", setup)).await;
    let [mut one, mut two] = together(&world).await;
    let is_there = |tables: &Tables| {
        let lamp = &tables.furniture[&LAMP];
        (lamp.place.x, lamp.place.y, &*lamp.state) == (3, 3, "2")
    };
    two.say(3373, |body| body.write_i32(ACTS)).await;
    two.so_far().await;
    assert!(!world.change(|tables| is_there(tables)));
    one.say(3373, |body| body.write_i32(ACTS)).await;
    world.wait_for(is_there).await;
}

/// Says how somebody likes the creator tools.
pub(crate) async fn like(client: &mut Client, tries_rooms: bool) {
    client
        .say(1226, |body| {
            body.write_bool(true);
            body.write_bool(false);
            body.write_bool(tries_rooms);
            body.write_i32(0);
            body.write_bool(true);
            body.write_bool(true);
            body.write_string("volter-2 <b>").unwrap();
        })
        .await;
}

#[tokio::test]
async fn whoever_tries_their_room_out_builds_nothing_until_they_stop() {
    let world = World::with(with_log).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    like(&mut one, true).await;
    let entry = "1 likes the menu 1,0,1,1,volter2b, without whispers: true";
    world
        .wait_for(|tables| tables.book.iter().any(|written| written == entry))
        .await;
    let shown = one.until(RIGHTS).await;
    assert_eq!(
        PacketReader::new(&shown).read_i32().unwrap(),
        0,
        "as if they had none"
    );

    let put_elsewhere = |x: i32| {
        move |body: &mut polaris_protocol::PacketWriter| {
            for number in [LAMP, x, 1, 0] {
                body.write_i32(number);
            }
        }
    };
    one.say(248, put_elsewhere(3)).await;
    one.so_far().await;
    assert_eq!(world.change(|tables| tables.furniture[&LAMP].place.x), 1);

    like(&mut one, false).await;
    let shown = one.until(RIGHTS).await;
    assert_eq!(PacketReader::new(&shown).read_i32().unwrap(), 5);
    one.say(248, put_elsewhere(3)).await;
    world
        .wait_for(|tables| tables.furniture[&LAMP].place.x == 3)
        .await;
}

#[tokio::test]
async fn everybody_hears_when_wired_is_stopped_in_a_room() {
    let mut house = World::house();
    house.wired.monitor = MonitorRules {
        events: 1,
        stops_for: 300_000,
        ..MonitorRules::default()
    };
    let moves = r#"{"direction":5,"rotation":0,"delay":0,"itemIds":[20],"furniSource":100}"#;
    let world = World::open(house, |tables| {
        with_effect("wf_act_move_rotate", moves)(tables);
        let mut article = sample::article(4);
        article.definition = Arc::new(Definition {
            kind: Kind::named("wf_trg_walks_off_furni"),
            ..(*article.definition).clone()
        });
        tables.catalogue.push(article);
        let mut item = sample::stored(12, 1);
        item.article = 4;
        item.place.room = 1;
        (item.place.x, item.place.y) = (3, 3);
        item.setup = r#"{"itemIds":[20],"furniSource":100}"#.to_owned();
        tables.furniture.insert(12, item);
        // It needs something to do.
        let mut effect = tables.furniture[&ACTS].clone();
        effect.id = 13;
        (effect.place.x, effect.place.y) = (3, 3);
        tables.furniture.insert(13, effect);
        with(tables, 3, |account| grant(account, "acc_modtool_room_info"));
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    let mut three = world.log_in(3).await;
    one.walk(1, 1).await;
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    two.walk(1, 1).await;
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    talk(&mut one, "go").await;
    let alert = text(&mut two, ALERT).await;
    assert!(alert.ends_with("It will resume in 5 minutes."), "{alert}");
    let notice = three.until(NOTICE_WITH_LINK).await;
    let link = b"event:navigator/goto/1";
    assert!(notice.windows(link.len()).any(|part| part == link));
}
