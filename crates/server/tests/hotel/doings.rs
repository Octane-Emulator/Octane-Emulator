//! What boxes wait for people to do, in their rooms and elsewhere in the hotel, and what boxes have them do.

use std::sync::Arc;
use std::time::Duration;

use polaris_game::Definition;
use polaris_game::furniture::Kind;
use polaris_protocol::PacketReader;
use polaris_server::account::{Rank, Ranks};
use polaris_server::sample;

use crate::guilds::{ask, enter, house, with_guild};
use crate::memory::Tables;
use crate::people::*;
use crate::wired::set;
use crate::world::{Client, World, number};

const SAYS: u16 = 1314;
const SET: u16 = 1155;
const NOT_SET: u16 = 156;
const SURROUNDINGS: u16 = 347;
const HUSHED: u16 = 826;
const STATUS: u16 = 1640;
const FOLLOW: u16 = 2023;
const MENU: u16 = 9460;
const GROUPS: u16 = 9488;
const FURNITURE_MENU: u16 = 3571;
const KEY: u16 = 9311;
const ASLEEP: u16 = 1797;

/// The first boxes of both stacks there may be.
const FIRST: i32 = 10;
const SECOND: i32 = 20;

/// Puts a stack of boxes into room 1 that are set already.
pub(crate) fn stack(tables: &mut Tables, first: i32, boxes: &[(&str, &str)]) {
    for ((behaviour, setup), id) in boxes.iter().zip(first..) {
        let mut article = sample::article(id);
        article.definition = Arc::new(Definition {
            kind: Kind::named(behaviour),
            service: polaris_game::furniture::Service::default(),
            height: 0.5,
            allows_walking: true,
            ..(*article.definition).clone()
        });
        tables.catalogue.push(article);
        let mut item = sample::stored(id, 1);
        item.article = id;
        item.place.room = 1;
        (item.place.x, item.place.y) = (2, if first == FIRST { 2 } else { 3 });
        item.place.z = f64::from(id - first) * 0.5;
        (*setup).clone_into(&mut item.setup);
        tables.furniture.insert(id, item);
    }
}

const HI: (&str, &str) = ("wf_trg_says_something", r#"{"key":"hi"}"#);

/// What a box is written down as once somebody else has set it.
async fn written(world: &World, id: i32, what: &str) {
    for _ in 0..500 {
        if world.change(|tables| tables.furniture[&id].setup.contains(what)) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("{what:?} is not written down for {id}");
}

/// Waits until somebody is seen to sit, and says who.
async fn seated(client: &mut Client) -> i32 {
    loop {
        let states = client.until(STATUS).await;
        if String::from_utf8_lossy(&states).contains("/sit ") {
            return PacketReader::new(&states[4..]).read_i32().unwrap();
        }
    }
}

/// The rows of a menu: which box each is, what it says, and whether it can be chosen.
fn rows(body: &mut PacketReader<'_>) -> Vec<(i32, String, bool)> {
    let count = body.read_i32().unwrap();
    let rows = (0..count).map(|_| {
        let id = body.read_i32().unwrap();
        let text = body.read_string().unwrap().into_owned();
        (id, text, body.read_bool().unwrap())
    });
    rows.collect()
}

#[tokio::test]
async fn a_box_has_people_carry_out_what_whoever_sets_it_may_have_them_do() {
    let world = World::with(|tables| {
        rooms(tables);
        stack(tables, FIRST, &[HI, ("wf_act_say_command", "")]);
        with(tables, 1, |account| grant(account, "cmd_ban"));
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    // They may ban people, but have no box ban anybody. That is no command either.
    for command in [":ban user2", ":nonsense", ":moonwalk"] {
        set(&mut one, 2281, FIRST + 1, &[], command).await;
        one.until(NOT_SET).await;
    }
    set(&mut one, 2281, FIRST + 1, &[], ":sit").await;
    one.until(SET).await;
    written(&world, FIRST + 1, r#""configuredByUserId":1"#).await;
    say(&mut two, SAYS, "hi", 0).await;
    let unit = seated(&mut one).await;
    say(&mut two, SAYS, "yes", 0).await;
    assert_eq!(number(&one.until(TALK).await), unit);
}

#[tokio::test]
async fn a_box_of_old_does_no_more_than_whoever_has_set_it_may_by_now() {
    let ban = r#"{"command":":ban user2","userSource":0,"configuredByUserId":1}"#;
    let world = World::with(|tables| {
        rooms(tables);
        stack(tables, FIRST, &[HI, ("wf_act_say_command", ban)]);
        for user in [1, 2] {
            with(tables, user, |account| grant(account, "cmd_ban"));
        }
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    say(&mut two, SAYS, "hi", 0).await;
    say(&mut two, SAYS, "still here", 0).await;
    while line(&mut one, TALK).await.0 != "still here" {}
}

#[tokio::test]
async fn whoever_a_box_keeps_quiet_is_quiet_when_they_come_back_as_well() {
    let hush = r#"{"length":2,"message":"hush","userSource":0}"#;
    let world = World::with(|tables| {
        rooms(tables);
        stack(tables, FIRST, &[HI, ("wf_act_mute_triggerer", hush)]);
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    say(&mut two, SAYS, "hi", 0).await;
    assert_eq!(number(&two.until(HUSHED).await), 120);
    assert_eq!(line(&mut two, WHISPER).await.0, "hush");
    one.until(TALK).await;

    two.go_to(2).await;
    say(&mut two, SAYS, "here", 0).await;
    assert_eq!(line(&mut two, TALK).await.0, "here");
    two.go_to(1).await;
    one.so_far().await;
    say(&mut two, SAYS, "there", 0).await;
    let left = number(&two.until(HUSHED).await);
    // The clock of a room is up to a second ahead of that of the hotel.
    assert!((1..=121).contains(&left), "{left}");
    assert!(!one.so_far().await.contains(&TALK));
}

/// What boxes tell whoever comes into the group of the room, or leaves it.
fn about_the_group(tables: &mut Tables) {
    with_guild(tables);
    let trigger = "wf_trg_group_membership";
    let effect = "wf_act_show_message";
    let joined = [
        (trigger, r#"{"intParams":[0]}"#),
        (effect, r#"{"message":"welcome"}"#),
    ];
    let left = [
        (trigger, r#"{"intParams":[1],"text":"3"}"#),
        (effect, r#"{"message":"farewell"}"#),
    ];
    stack(tables, FIRST, &joined);
    stack(tables, SECOND, &left);
}

#[tokio::test]
async fn boxes_hear_of_who_comes_into_a_group_and_leaves_it() {
    let world = World::open(house(), about_the_group).await;
    let [mut owner, mut guest] = enter(&world, [1, 8]).await;
    ask(&mut guest, 998, &[3]).await;
    assert_eq!(line(&mut guest, WHISPER).await.0, "welcome");
    // The owner has them leave, which is the same to a box.
    let removes = |body: &mut polaris_protocol::PacketWriter| {
        body.write_i32(3);
        body.write_i32(8);
        body.write_bool(false);
    };
    owner.say(593, removes).await;
    assert_eq!(line(&mut guest, WHISPER).await.0, "farewell");
}

#[tokio::test]
async fn whoever_sets_a_box_chooses_among_their_groups() {
    let world = World::open(house(), with_guild).await;
    let [mut member] = enter(&world, [7]).await;
    ask(&mut member, 1942, &[]).await;
    let groups = member.until(GROUPS).await;
    let mut body = PacketReader::new(&groups);
    assert_eq!((body.read_i32(), body.read_i32()), (Ok(1), Ok(3)));
    assert_eq!(body.read_string().unwrap(), "Group");
}

#[tokio::test]
async fn a_click_on_somebody_reaches_boxes_and_what_they_say_of_it_the_client() {
    let tapped = r#"{"blockMenuOpen":true,"doNotRotate":false}"#;
    let tells = r#"{"message":"psst","userSource":11}"#;
    let world = World::with(|tables| {
        rooms(tables);
        let boxes = [
            ("wf_trg_click_user", tapped),
            ("wf_act_show_message", tells),
        ];
        stack(tables, FIRST, &boxes);
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    assert_eq!(one.until(SURROUNDINGS).await[0], 1, "it asks after clicks");
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    say(&mut two, SAYS, "here", 0).await;
    let unit = number(&one.until(TALK).await);

    ask(&mut one, 10020, &[unit]).await;
    assert_eq!(line(&mut two, WHISPER).await.0, "psst");
    let what = one.until(FOLLOW).await;
    assert_eq!(what[2..], *b"avatar-info/block-menu");
    ask(&mut one, 3122, &[unit]).await;
    let menu = one.until(MENU).await;
    assert_eq!((number(&menu), menu[4]), (unit, 0));
    assert!(!two.so_far().await.contains(&WHISPER), "it was one click");
}

#[tokio::test]
async fn somebody_chooses_what_boxes_have_put_into_a_menu() {
    let button = |menu: &str, text: &str| {
        let clauses = ["0,0,1,1,0,0,-10"; 6].join(",");
        format!(r#"{{"intParams":[{menu},{clauses},1,1,1,1,1,0,0],"text":"{text}"}}"#)
    };
    let world = World::with(|tables| {
        rooms(tables);
        let wave = button("1", "wave\\tWave to them");
        let open = button("0", "open\\tLook inside");
        let people = [
            (
                "wf_trg_click_context_menu",
                r#"{"intParams":[1],"text":"wave"}"#,
            ),
            ("wf_xtra_context_menu_item", &wave),
            ("wf_act_show_message", r#"{"message":"waved"}"#),
        ];
        let furniture = [
            (
                "wf_trg_click_context_menu",
                r#"{"intParams":[0],"text":"open"}"#,
            ),
            ("wf_xtra_context_menu_item", &open),
            ("wf_act_show_message", r#"{"message":"opened"}"#),
        ];
        stack(tables, FIRST, &people);
        stack(tables, SECOND, &furniture);
    })
    .await;
    let [mut one, _two] = together(&world).await;
    ask(&mut one, 3122, &[1]).await;
    let menu = one.until(MENU).await;
    let there = [(FIRST + 1, "Wave to them".to_owned(), true)];
    assert_eq!(rows(&mut PacketReader::new(&menu[5..])), there);
    let chooses = |about_somebody: bool, of: i32, button: i32| {
        move |body: &mut polaris_protocol::PacketWriter| {
            body.write_bool(about_somebody);
            body.write_i32(of);
            body.write_i32(button);
        }
    };
    one.say(1390, chooses(true, 1, FIRST + 1)).await;
    assert_eq!(line(&mut one, WHISPER).await.0, "waved");

    ask(&mut one, 6002, &[SECOND, 0]).await;
    let menu = one.until(FURNITURE_MENU).await;
    let there = [(SECOND + 1, "Look inside".to_owned(), true)];
    assert_eq!(rows(&mut PacketReader::new(&menu[4..])), there);
    tokio::time::sleep(Duration::from_millis(210)).await;
    one.say(1390, chooses(false, SECOND, SECOND + 1)).await;
    assert_eq!(line(&mut one, WHISPER).await.0, "opened");
}

#[tokio::test]
async fn a_key_somebody_presses_reaches_boxes() {
    let world = World::with(|tables| {
        rooms(tables);
        let boxes = [
            ("wf_trg_press_keybind", r#"{"keyCode":32}"#),
            ("wf_act_show_message", r#"{"message":"space"}"#),
        ];
        stack(tables, FIRST, &boxes);
    })
    .await;
    let [mut one, _two] = together(&world).await;
    ask(&mut one, KEY, &[33]).await;
    tokio::time::sleep(Duration::from_millis(210)).await;
    // The room has had its turn with the key once somebody is heard in it.
    say(&mut one, SAYS, "nothing", 0).await;
    let before = one.before(TALK).await;
    assert!(!before.contains(&WHISPER), "it was another key: {before:?}");
    ask(&mut one, KEY, &[32]).await;
    assert_eq!(line(&mut one, WHISPER).await.0, "space");
}

/// Has somebody press a key, which is no more than so often in a second.
async fn press(client: &mut Client) {
    tokio::time::sleep(Duration::from_millis(210)).await;
    ask(client, KEY, &[32]).await;
}

/// What a box has somebody say to the room whenever they press any key.
fn a_key_to_talk(tables: &mut Tables) {
    let has_talk = (
        "wf_act_make_user_say",
        r#"{"message":"hello","visibilitySelection":1}"#,
    );
    stack(tables, FIRST, &[("wf_trg_press_keybind", "{}"), has_talk]);
}

#[tokio::test]
async fn no_box_has_anybody_talk_whom_the_hotel_or_the_room_keeps_quiet() {
    let world = World::with(|tables| {
        rooms(tables);
        a_key_to_talk(tables);
        with(tables, 1, |account| {
            for command in ["cmd_mute", "cmd_unmute", "cmd_roommute"] {
                grant(account, command);
            }
            account.rank.id = 7;
        });
        let ranks = [1, 7].map(|id| Rank {
            id,
            ..Rank::default()
        });
        tables.ranks = Ranks::new(ranks, [(102, 7)].into());
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    press(&mut two).await;
    let theirs = number(&one.until(TALK).await);
    let quiet = [
        (":mute user-2 600", ":unmute user-2"),
        (":roommute", ":roommute"),
    ];
    for (hushes, lets_talk) in quiet {
        say(&mut one, SAYS, hushes, 0).await;
        line(&mut one, WHISPER).await;
        press(&mut two).await;
        // Whoever has rights is heard still, and is the first to be.
        press(&mut one).await;
        assert_ne!(number(&one.until(TALK).await), theirs, "{hushes}");
        say(&mut one, SAYS, lets_talk, 0).await;
        line(&mut one, WHISPER).await;
        press(&mut two).await;
        assert_eq!(number(&one.until(TALK).await), theirs, "{lets_talk}");
    }
}

#[tokio::test]
async fn whoever_is_muted_already_when_they_come_in_is_not_made_to_talk() {
    let world = World::with(|tables| {
        rooms(tables);
        a_key_to_talk(tables);
        with(tables, 2, |account| {
            account.chat.muted_until = now() + 1000;
        });
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    press(&mut two).await;
    say(&mut one, SAYS, "yes", 0).await;
    assert_eq!(line(&mut one, TALK).await.0, "yes");
}

#[tokio::test]
async fn a_box_that_has_somebody_go_away_has_them_come_back_the_next_time() {
    let world = World::with(|tables| {
        rooms(tables);
        let away = r#"{"command":":afk","userSource":0,"configuredByUserId":1}"#;
        let boxes = [("wf_trg_press_keybind", "{}"), ("wf_act_say_command", away)];
        with(tables, 1, |account| grant(account, "acc_superwired"));
        stack(tables, FIRST, &boxes);
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    for (is_asleep, answer) in [(1, "You are now away."), (0, "Welcome back!")] {
        press(&mut two).await;
        assert_eq!(one.until(ASLEEP).await[4], is_asleep);
        let told = line(&mut two, WHISPER).await.0;
        assert!(told.starts_with(answer), "{told}");
    }
}
