//! Typing something with a colon in front.

use std::collections::HashMap;
use std::time::Duration;

use octane_game::room::profile::Gender;
use octane_protocol::PacketReader;
use octane_server::account::{Grant, Rank, Ranks};
use octane_server::chat::{Bubble, Word};
use octane_server::room::{Access, Standing};
use octane_server::sample;

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World, number};

const HOTEL_VIEW: u16 = 122;
const FORWARD: u16 = 160;
const PERMISSIONS: u16 = 411;
const PREFERENCES: u16 = 513;
const SILENCED: u16 = 566;
const ROOM_DATA: u16 = 687;
const MUTED: u16 = 826;
const ROOM_ALERT: u16 = 934;
const CLOSING: u16 = 1050;
const EFFECT: u16 = 1167;
const HAND_ITEM: u16 = 1474;
const STAFF_CHAT: u16 = 1587;
const ERROR: u16 = 1600;
const ACTION: u16 = 1631;
const STATUS: u16 = 1640;
const TYPING: u16 = 1717;
const ASLEEP: u16 = 1797;
const HOTEL_ALERT: u16 = 2030;
const NOTE: u16 = 2035;
const DANCE: u16 = 2233;
const ALERT: u16 = 3801;
const DISMISSED: u16 = 4000;

/// The highest rank there is.
const HIGHEST: i32 = 7;

/// The usual rooms, and a user 1 who holds every permission named and those that keep them out of
/// trouble. What they type is written down. Of the others, 4 has their rank.
fn staff(permissions: &'static [&'static str]) -> impl FnOnce(&mut Tables) {
    |tables| {
        rooms(tables);
        tables.ranks = Ranks::new(
            [1, HIGHEST].map(|id| Rank {
                id,
                ..Rank::default()
            }),
            [(102, HIGHEST)].into(),
        );
        for user in [1, 4] {
            with(tables, user, |account| {
                account.rank.id = HIGHEST;
                "Boss".clone_into(&mut account.rank.name);
                account.rank.logs_commands = true;
                for permission in permissions.iter().chain(&["acc_chat_no_flood"]) {
                    grant(account, permission);
                }
            });
        }
    }
}

/// Two numbers, of which the first is mostly whom it is about.
async fn numbers(client: &mut Client, header: u16) -> (i32, i32) {
    let body = client.until(header).await;
    let mut body = PacketReader::new(&body);
    (body.read_i32().unwrap(), body.read_i32().unwrap())
}

/// The next status of everybody who has one to tell: the text of the first.
async fn status(client: &mut Client) -> String {
    let body = client.until(STATUS).await;
    let mut body = PacketReader::new(&body);
    for _ in 0..4 {
        body.read_i32().unwrap();
    }
    body.read_string().unwrap();
    body.read_i32().unwrap();
    body.read_i32().unwrap();
    body.read_string().unwrap().into_owned()
}

/// What was written down as typed, once there is as much of it as this.
async fn typed(world: &World, count: usize) -> Vec<(&'static str, String, bool)> {
    for _ in 0..500 {
        let commands = world.change(|tables| tables.commands.clone());
        if commands.len() >= count {
            let entries = commands.into_iter();
            return entries.map(|e| (e.command, e.line, e.is_done)).collect();
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("too little was written down");
}

#[tokio::test]
async fn a_command_is_done_and_not_said() {
    let world = World::open(careful(), |tables| {
        staff(&[])(tables);
        let words = [("commands.keys.cmd_sit".to_owned(), "siedi;sit".to_owned())];
        tables.texts.extend(words);
    })
    .await;
    let [mut one, mut two] = together(&world).await;

    say(&mut one, 1314, ":SIEDI  adesso", 0).await;
    assert_eq!(number(&two.until(TYPING).await), 0);
    assert!(status(&mut two).await.contains("/sit 0.55 1/"));

    // Nobody knows these words, so they are said.
    for line in [":siedo", ":", "::siedi", " :siedi"] {
        talk(&mut one, line).await;
        assert_eq!(heard(&mut two).await, line);
    }
    // Nor is anything done that is whispered.
    whisper(&mut one, "user-2 :sit").await;
    assert_eq!(line(&mut two, WHISPER).await.0, ":sit");
    // It may be shouted.
    say(&mut one, 2085, ":stand", 0).await;
    assert!(!status(&mut two).await.contains("/sit"));

    assert_eq!(
        typed(&world, 2).await,
        [
            ("SitCommand", "SIEDI  adesso".to_owned(), true),
            ("StandCommand", "stand".to_owned(), true),
        ]
    );
    let said = world.lines_kept(5).await;
    assert_eq!(said, 5, "what was done was not said");
}

#[tokio::test]
async fn a_permission_is_held_everywhere_or_with_rights() {
    let world = World::with(|tables| {
        rooms(tables);
        for user in [1, 2] {
            with(tables, user, |account| {
                let grants = [
                    ("cmd_roomitem", Grant::InOwnRooms),
                    ("cmd_dance", Grant::Denied),
                ];
                for (permission, grant) in grants {
                    account
                        .rank
                        .permissions
                        .insert(permission.to_owned(), grant);
                }
            });
        }
    })
    .await;
    let [mut owner, mut visitor] = together(&world).await;
    let refusal = "You do not have permission to use this command.";

    talk(&mut owner, ":roomitem 5").await;
    told(&mut owner, "Handitem 5 given!").await;
    talk(&mut visitor, ":roomitem 5").await;
    told(&mut visitor, refusal).await;
    talk(&mut owner, ":dance 1").await;
    told(&mut owner, refusal).await;
    talk(&mut visitor, ":ping").await;
    told(&mut visitor, refusal).await;

    // Whoever is not to be written down is not.
    talk(&mut owner, ":stand").await;
    owner.so_far().await;
    let (store, ..) = tokio::join!(world.close(), owner.farewell(), visitor.farewell());
    assert_eq!(store.tables.lock().unwrap().commands, []);
}

#[tokio::test]
async fn commands_count_as_much_as_what_is_said() {
    let world = World::with(rooms).await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    for _ in 0..4 {
        talk(&mut two, ":sit").await;
    }
    two.until(MUTED).await;
    talk(&mut two, ":stand").await;
    two.until(MUTED).await;
}

#[tokio::test]
async fn people_have_themselves_do_things() {
    let world = World::with(|tables| {
        staff(&[
            "cmd_dance",
            "cmd_hand_item",
            "cmd_teleport",
            "cmd_moonwalk",
            "cmd_fastwalk",
        ])(tables);
        tables.tickets.get_mut("a-ticket-for-4").unwrap().club.until = i64::MAX;
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;

    talk(&mut one, ":dance 3").await;
    assert_eq!(numbers(&mut one, DANCE).await.1, 3);
    told(&mut one, "You are now doing dance 3!").await;
    talk(&mut one, ":dance 67").await;
    assert_eq!(numbers(&mut one, DANCE).await.1, 0, "it would hide it");
    assert_eq!(numbers(&mut one, ACTION).await.1, 67);
    talk(&mut one, ":dance 0").await;
    told(&mut one, "You are now doing stop!").await;
    for (dance, answer) in [
        ("5", "Please use a number between 0 and 4"),
        ("-1", "Please use a number between 0 and 4"),
        ("x", "Please use a valid number!"),
        ("", "Please specify a dance from 0 to 4!"),
        ("1 2", "Please specify a dance from 0 to 4!"),
    ] {
        talk(&mut one, &format!(":dance {dance}")).await;
        told(&mut one, answer).await;
    }

    talk(&mut one, ":handitem x").await;
    talk(&mut one, ":handitem 7").await;
    assert_eq!(numbers(&mut one, HAND_ITEM).await.1, 7);
    talk(&mut one, ":tele").await;
    told(&mut one, "Teleporting enabled!").await;
    talk(&mut one, ":tele").await;
    told(&mut one, "Teleporting disabled!").await;

    talk(&mut one, ":away").await;
    let asleep = one.until(ASLEEP).await;
    assert_eq!(asleep.last(), Some(&1));
    let (away, _) = line(&mut one, WHISPER).await;
    assert!(away.starts_with("You are now away."));

    talk(&mut one, ":moonwalk").await;
    assert_eq!(heard(&mut one).await, ":moonwalk", "it is for the club");
    let mut club = world.log_in(4).await;
    club.go_to(1).await;
    talk(&mut club, ":moonwalk").await;
    assert_eq!(numbers(&mut club, EFFECT).await.1, 136);
    talk(&mut club, ":moonwalk").await;
    assert_eq!(numbers(&mut club, EFFECT).await.1, 0);

    let last = typed(&world, 16).await;
    assert!(last.contains(&("MoonwalkCommand", "moonwalk".to_owned(), false)));
}

#[tokio::test]
async fn an_effect_goes_along_from_room_to_room() {
    let world = World::with(|tables| {
        staff(&["cmd_enable"])(tables);
        with(tables, 2, |two| {
            grant(two, "cmd_enable");
            grant(two, "acc_enable_others");
        });
    })
    .await;
    let [mut one, mut two] = together(&world).await;

    talk(&mut two, ":enable 102").await;
    told(&mut two, "You do not have permission to set this effect!").await;
    talk(&mut one, ":enable 102 user-2").await;
    told(&mut one, "You cannot do that!").await;
    talk(&mut one, ":enable 5 user-9").await;
    told(&mut one, "user-9 not found.").await;
    for line in [":enable", ":enable much"] {
        talk(&mut one, line).await;
        told(&mut one, ":enable <effect id>").await;
    }
    talk(&mut two, ":enable 102 User-1").await;
    assert_eq!(
        numbers(&mut one, EFFECT).await.1,
        102,
        "it goes by who wears it"
    );

    one.go_to(2).await;
    let mut three = world.log_in(3).await;
    three.ask_for_room(2, "").await;
    three.until(1840).await;
    three.say(2300, |_| {}).await;
    assert_eq!(numbers(&mut three, EFFECT).await.1, 102);
}

#[tokio::test]
async fn nobody_hurries_on_in_the_next_room() {
    let world = World::with(|tables| {
        rooms(tables);
        with(tables, 1, |one| {
            let permissions = &mut one.rank.permissions;
            permissions.insert("cmd_fastwalk".to_owned(), Grant::Held);
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    talk(&mut one, ":fastwalk").await;
    one.walk(3, 1).await;
    assert!(status(&mut one).await.contains("/mv 2,1,"));

    // They might there as well, but have not asked for it.
    one.go_to(2).await;
    one.go_to(1).await;
    one.walk(3, 1).await;
    assert!(status(&mut one).await.contains("/mv 1,1,"));
}

#[tokio::test]
async fn whoever_asks_for_the_room_they_are_in_stays_where_they_are() {
    let world = World::with(rooms).await;
    let [mut one, mut two] = together(&world).await;
    one.walk(2, 1).await;
    while !status(&mut two).await.contains("/mv 2,1,") {}
    // The same is not heard twice within a second.
    tokio::time::sleep(Duration::from_millis(1100)).await;
    two.so_far().await;
    one.go_to(1).await;
    let body = two.until(STATUS).await;
    let mut body = PacketReader::new(&body);
    let [_, _, x, y] = [0; 4].map(|_| body.read_i32().unwrap());
    assert_eq!((x, y), (2, 1));

    // By way of another room they come in by the door.
    one.go_to(2).await;
    two.so_far().await;
    one.go_to(1).await;
    let body = two.until(STATUS).await;
    let mut body = PacketReader::new(&body);
    let [_, _, x, y] = [0; 4].map(|_| body.read_i32().unwrap());
    assert_eq!((x, y), (0, 1));
}

#[tokio::test]
async fn somebody_is_pushed_pulled_and_held() {
    let world = World::with(|tables| {
        staff(&["cmd_push", "cmd_pull", "cmd_superpull", "cmd_freeze"])(tables);
        tables.tickets.get_mut("a-ticket-for-1").unwrap().gender = Gender::Female;
        with(tables, 2, |two| grant(two, "cmd_freeze"));
    })
    .await;
    let [mut one, mut two] = together(&world).await;

    for (line, answer) in [
        (":push user-3", "User user-3 could not be found!"),
        (":push USER-1", "You cannot push yourself!"),
        (":pull user-3", "User user-3 could not be found!"),
        (":pull user-1", "You cannot pull yourself!"),
        (":spull user-3", "User user-3 could not be found!"),
        // They stand on the door, both of them.
        (":push user-2", "User user-2 is too far away!"),
        (":freeze", "User  could not be found."),
        (":freeze user-3", "User user-3 could not be found."),
    ] {
        talk(&mut one, line).await;
        told(&mut one, answer).await;
    }
    talk(&mut one, ":pull user-2").await;
    assert_eq!(heard(&mut two).await, "* Pulls user-2 towards her *");
    assert!(status(&mut two).await.contains("/mv "));

    talk(&mut two, ":freeze user-1").await;
    told(
        &mut two,
        "The Habbo you want to ban has a higher rank than you.",
    )
    .await;
    talk(&mut one, ":freeze user-2").await;
    told(&mut one, "User user-2 frozen!").await;
    told(&mut two, "You've been frozen!").await;
    talk(&mut one, ":freeze user-2").await;
    told(&mut one, "User user-2 unfrozen!").await;
    told(&mut two, "You've been unfrozen!").await;
}

#[tokio::test]
async fn words_are_put_in_somebodys_mouth() {
    let world = World::open(careful(), |tables| {
        staff(&["cmd_say", "cmd_shout", "cmd_say_all"])(tables);
        with(tables, 2, |two| {
            two.preferences.chat_bubble = 3;
            grant(two, "cmd_say");
        });
        tables.words.push(Word {
            text: "darn".to_owned(),
            replacement: "bobba".to_owned(),
            ..Word::default()
        });
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    let mut front = world.log_in(3).await;

    for (line, answer) in [
        (":say", "Please provide a username!"),
        (":say user-9 hi", "User not found."),
        (":say user-3 hi", "user-3 is not in a room!"),
        (":sayall", "Specify a message!"),
    ] {
        talk(&mut one, line).await;
        told(&mut one, answer).await;
    }

    talk(&mut two, ":say user-1 hi").await;
    told(
        &mut two,
        "The Habbo you want to ban has a higher rank than you.",
    )
    .await;
    // With nothing left to say they say nothing.
    talk(&mut one, ":say user-2").await;
    told(&mut one, "user-2 said ").await;
    talk(&mut one, ":say user-2 oh  darn").await;
    assert_eq!(line(&mut two, TALK).await, ("oh bobba ".to_owned(), 3));
    told(&mut one, "user-2 said oh darn ").await;
    talk(&mut one, ":makeshout user-2 hey").await;
    assert_eq!(line(&mut two, SHOUT).await, ("hey ".to_owned(), 3));
    told(&mut one, "user-2 shouted hey ").await;
    talk(&mut one, ":sayall hi").await;
    assert_eq!(line(&mut two, TALK).await, ("hi ".to_owned(), 0));
    assert_eq!(line(&mut two, TALK).await, ("hi ".to_owned(), 3));

    one.so_far().await;
    let (store, ..) = tokio::join!(
        world.close(),
        one.farewell(),
        two.farewell(),
        front.farewell()
    );
    let tables = store.tables.lock().unwrap();
    let said: Vec<_> = tables
        .chatlog
        .iter()
        .map(|entry| (entry.from, entry.text.as_str()))
        .collect();
    assert_eq!(
        said,
        [
            (2, " [:say user-1]"),
            (2, "oh darn  [:say user-1]"),
            (2, "hey  [:shout user-1]"),
        ]
    );
}

#[tokio::test]
async fn a_whole_room_does_as_it_is_told() {
    let world = World::with(staff(&[
        "cmd_danceall",
        "cmd_roomeffect",
        "cmd_roomitem",
        "cmd_sitdown",
    ]))
    .await;
    let [mut one, mut two] = together(&world).await;

    talk(&mut one, ":danceall 2").await;
    let dances = [
        numbers(&mut two, DANCE).await,
        numbers(&mut two, DANCE).await,
    ];
    assert_ne!(dances[0].0, dances[1].0);
    assert_eq!(dances.map(|(_, dance)| dance), [2, 2]);
    talk(&mut one, ":roomeffect 4").await;
    assert_eq!(numbers(&mut two, EFFECT).await.1, 4);
    assert_eq!(numbers(&mut two, EFFECT).await.1, 4);
    talk(&mut one, ":roomitem 9").await;
    assert_eq!(numbers(&mut two, HAND_ITEM).await.1, 9);
    talk(&mut one, ":danceall 0").await;
    talk(&mut one, ":sitall").await;
    assert!(status(&mut two).await.contains("/sit "));

    one.so_far().await;
    for (line, answer) in [
        (":danceall", "Please specify a dance from 0 to 4!"),
        (":danceall x", "Please use a valid number!"),
        (":danceall 9", "Please use a number between 0 and 4"),
        (":roomeffect", "No effect specified!"),
        (":roomeffect x", "Use numbers only!"),
        (":roomeffect -1", "Positive numbers only!"),
        (":roomitem x", "No item id specified!"),
        (":roomitem -1", "Positive numbers only!"),
        (":roomitem", "Handitems removed!"),
    ] {
        talk(&mut one, line).await;
        told(&mut one, answer).await;
    }
}

/// Has their rank be what those in the hotel have it as.
fn ranks_as_held(tables: &mut Tables) {
    let mut boss = None;
    with(tables, 4, |account| boss = Some(account.rank.clone()));
    tables.ranks = Ranks::new(boss, [].into());
}

#[tokio::test]
async fn a_client_knows_what_can_be_typed() {
    let world = World::with(|tables| {
        staff(&[
            "cmd_commands",
            "cmd_coords",
            "cmd_ping",
            "cmd_staffonline",
            "cmd_stalk",
        ])(tables);
        ranks_as_held(tables);
        for (name, text) in [
            ("commands.description.cmd_coords", ":coords <x> <y>"),
            ("commands.description.cmd_ping", "How far one is."),
        ] {
            tables.texts.insert(name.to_owned(), text.to_owned());
        }
    })
    .await;
    let mut boss = world.connect().await;
    boss.offer("a-ticket-for-4").await;
    let offered = boss.until(4050).await;
    let mut body = PacketReader::new(&offered);
    assert_eq!(body.read_i32().unwrap(), 5);
    let words: Vec<_> = (0..10).map(|_| body.read_string().unwrap()).collect();
    assert_eq!(
        words,
        [
            "commands",
            "cmd_commands",
            "coords",
            ":coords <x> <y>",
            "ping",
            "How far one is.",
            "staffonline",
            "cmd_staffonline",
            "stalk",
            "cmd_stalk"
        ]
    );
}

#[tokio::test]
async fn somebody_asks_what_there_is_to_know() {
    let world = World::with(|tables| {
        staff(&[
            "cmd_commands",
            "cmd_coords",
            "cmd_ping",
            "cmd_staffonline",
            "cmd_stalk",
        ])(tables);
        ranks_as_held(tables);
        tables.texts.extend(
            [
                ("commands.description.cmd_coords", ":coords <x> <y>"),
                ("commands.help.cmd_coords", "Where one is."),
                ("commands.description.cmd_ping", "How far one is."),
                ("commands.help.cmd_ping", "not told"),
            ]
            .map(|(name, text)| (name.to_owned(), text.to_owned())),
        );
    })
    .await;
    let [mut one, _two] = together(&world).await;
    let _boss = world.log_in(4).await;

    talk(&mut one, ":commands").await;
    let body = one.until(NOTE).await;
    let mut body = PacketReader::new(&body);
    assert_eq!(body.read_i32().unwrap(), 1);
    assert_eq!(
        body.read_string().unwrap(),
        "Your Commands(5):\r\n:commands\r:coords <x> <y>\rWhere one is.\r\
         :ping\rHow far one is.\r:staffonline\r:stalk\r"
    );

    talk(&mut one, ":about").await;
    let about = text(&mut one, ALERT).await;
    assert!(
        about.starts_with("[NITRO_INFO_V1]\r<b>Octane-Emulator "),
        "{about}"
    );
    assert!(
        about.contains("- Online Users: 3\r- Active Rooms: 1\r"),
        "{about}"
    );
    assert!(
        about.contains("- Uptime: 0 days, 0 hours, 0 minutes, "),
        "{about}"
    );

    talk(&mut one, ":coords").await;
    assert_eq!(
        text(&mut one, ALERT).await,
        "<b>Your current coords</b>\r\nx: 0\ry: 1\rz: 0.0\rHead Rotation: EAST-2\r\
         Body Rotation: EAST-2\rSitting: No\rTile State: OPEN\rTile Walkable: true\r\
         Tile relative height: 0\rTile stack height: 0.0"
    );
    talk(&mut one, ":coords 2 2").await;
    assert_eq!(
        text(&mut one, ALERT).await,
        "<b>Your current coords</b>\r\nx: 2\ry: 2\rz: 0\rTile State: OPEN\r\
         Tile Relative Height: 0\rTile Stack Height: 0.0\rTile Walkable: Yes\r"
    );
    talk(&mut one, ":coords 2 0").await;
    let nowhere = text(&mut one, ALERT).await;
    let expected = "Tile State: INVALID\rTile Relative Height: -1\rTile Stack Height: 32767.0\r";
    assert!(nowhere.contains(expected), "{nowhere}");
    for (line, answer) in [
        (":coords 99 0", "Tile does not exist!"),
        (":coords -1 0", "Tile does not exist!"),
        (":coords 1", "Something went wrong running that command."),
        (":coords a b", "Something went wrong running that command."),
        (
            ":ping",
            "Your ping has not been measured yet, please try again in a minute.",
        ),
        (":staffs 0", "Positive numbers only please!"),
        (":staffs x", "Numbers only please!"),
    ] {
        talk(&mut one, line).await;
        told(&mut one, answer).await;
    }
    talk(&mut one, ":staffs").await;
    assert_eq!(
        text(&mut one, ALERT).await,
        "<b>Staffs online:</b>\r\nuser-1: Boss\ruser-4: Boss\r"
    );
    talk(&mut one, ":staffs 1").await;
    let all = text(&mut one, ALERT).await;
    assert!(all.contains("\ruser-2: User\r"), "{all}");
    let failed = typed(&world, 8).await;
    assert!(failed.contains(&("CoordsCommand", "coords 1".to_owned(), false)));
}

#[tokio::test]
async fn a_bubble_is_chosen_by_typing_its_number() {
    let world = World::with(staff(&["cmd_chatcolor"])).await;
    let [mut one, mut two] = together(&world).await;

    for (line, answer) in [
        (":chatcolor x", "Positive numbers only please!"),
        (":chatcolor -1", "Positive numbers only please!"),
        (":chatcolor 2", "Sorry, that chatcolor is not allowed."),
    ] {
        talk(&mut one, line).await;
        told(&mut one, answer).await;
    }
    talk(&mut one, ":chatcolor 4").await;
    one.until(PREFERENCES).await;
    told(&mut one, "Your new chatcolor is: blue").await;
    talk(&mut one, ":chatcolor").await;
    one.until(PREFERENCES).await;
    told(&mut one, "Chat reset to normal").await;
    two.so_far().await;

    let book = world.book(4).await;
    let chosen: Vec<_> = book.iter().filter(|line| line.contains("talks")).collect();
    assert_eq!(chosen, ["1 talks in 4 at None", "1 talks in 0 at None"]);
}

#[tokio::test]
async fn those_who_run_the_hotel_are_read() {
    let world = World::with(|tables| {
        staff(&[
            "cmd_alert",
            "cmd_roomalert",
            "cmd_ha",
            "cmd_hal",
            "cmd_staffalert",
            "acc_staff_chat",
        ])(tables);
        with(tables, 2, |two| grant(two, "cmd_blockalert"));
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    let mut four = world.log_in(4).await;

    for (line, answer) in [
        (":alert", "Please provide a username!"),
        (":alert user-2", "Please provide a message!"),
        (
            ":alert user-9 hi",
            "Four Oh Four - \r user-9 doesn't seem to be online!",
        ),
        (":roomalert", "Please provide a message!"),
        (":ha", "Please provide a message!"),
        (":sa", "Please specify a message to send to staff."),
        (":alert user-2 hi  there", "Alert send to user-2"),
    ] {
        talk(&mut one, line).await;
        told(&mut one, answer).await;
    }
    assert_eq!(text(&mut two, ALERT).await, "hi there \r\n    -user-1");

    talk(&mut one, ":ra all of you").await;
    let body = two.until(ROOM_ALERT).await;
    let mut body = PacketReader::new(&body);
    assert_eq!(body.read_i32().unwrap(), 0);
    assert_eq!(body.read_string().unwrap(), "all of you ");
    assert!(!four.so_far().await.contains(&ROOM_ALERT));

    talk(&mut one, ":ha news").await;
    assert_eq!(text(&mut two, HOTEL_ALERT).await, "news \r\n-user-1");
    talk(&mut two, ":blockalert").await;
    told(&mut two, "Alerts are now turned on").await;
    assert_eq!(world.book(4).await[3], "2 blocks alerts: true");
    talk(&mut one, ":ha more").await;
    talk(&mut one, ":hal https://example.org").await;
    talk(&mut one, ":hal https://example.org look here").await;
    let body = two.until(HOTEL_ALERT).await;
    let mut body = PacketReader::new(&body);
    assert_eq!(body.read_string().unwrap(), "look here \r\r-<b>user-1</b>");
    assert_eq!(body.read_string().unwrap(), "https://example.org");
    talk(&mut two, ":blockalert").await;
    told(&mut two, "Alerts are now turned off").await;

    talk(&mut one, ":sa help").await;
    assert_eq!(
        text(&mut four, ALERT).await,
        "<b>Staff Alert:</b>\r\nhelp \r\n-user-1"
    );
    let body = four.until(STAFF_CHAT).await;
    let mut body = PacketReader::new(&body);
    assert_eq!(body.read_i32().unwrap(), -1);
    assert_eq!(body.read_string().unwrap(), "help ");
    assert_eq!(body.read_i32().unwrap(), 0);
    assert_eq!(body.read_string().unwrap(), "user-1/hd-180-1/1");
    assert!(!one.so_far().await.contains(&STAFF_CHAT));
    let others = two.so_far().await;
    assert!(!others.contains(&ALERT) && !others.contains(&STAFF_CHAT));
}

#[tokio::test]
async fn somebody_is_muted_and_unmuted() {
    let world = World::with(staff(&["cmd_mute", "cmd_unmute"])).await;
    let [mut one, mut two] = together(&world).await;
    let _boss = world.log_in(4).await;

    for (line, answer) in [
        (":mute", "Please specify an user to mute."),
        (":mute user-9", "Use user-9 could not be found."),
        (":mute user-1", "You cannot mute yourself. "),
        (":mute user-2 0", "Mute time must be atleast 1 second."),
        (":mute user-2 -5", "Mute time must be atleast 1 second."),
        (":mute user-2 soon", "Mute time must be atleast 1 second."),
        (":unmute", "No user specified to unmute!"),
        (":unmute user-9", "user-9 is not online!"),
        (":unmute user-2", "user-2 is not muted."),
        (
            ":unmute user-1",
            "The Habbo you want to ban has a higher rank than you.",
        ),
        (":mute user-2 600", "User user-2 is now muted."),
    ] {
        talk(&mut one, line).await;
        told(&mut one, answer).await;
    }
    assert_eq!(number(&two.until(SILENCED).await), 600);
    assert_eq!(number(&two.until(MUTED).await), 600);
    talk(&mut two, "hmpf").await;
    two.until(MUTED).await;

    talk(&mut one, ":unmute user-2").await;
    told(&mut one, "user-2 has been unmuted!").await;
    assert_eq!(number(&two.until(SILENCED).await), 3);
    talk(&mut two, "ah").await;
    assert_eq!(heard(&mut one).await, "ah");
    assert_eq!(world.book(5).await[4], "2 muted until 0");

    // The highest rank may do so to one another.
    talk(&mut one, ":mute user-4").await;
    told(&mut one, "User user-4 is now muted.").await;
}

#[tokio::test]
async fn a_muted_room_only_hears_those_with_rights() {
    let world = World::open(careful(), |tables| {
        staff(&["cmd_roommute"])(tables);
        with(tables, 3, |three| {
            grant(three, "acc_nomute");
            grant(three, "cmd_roommute");
        });
        let given = Standing {
            has_rights: true,
            ..Standing::default()
        };
        tables.standings.insert((1, 3), given);
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    let mut three = world.log_in(3).await;
    three.go_to(1).await;

    talk(&mut three, ":roommute").await;
    told(&mut three, "You cannot do that!").await;
    talk(&mut one, ":roommute").await;
    told(&mut one, "The room has been muted!").await;
    talk(&mut two, "anybody?").await;
    talk(&mut two, ":sit").await;
    whisper(&mut two, "user-1 psst").await;
    two.so_far().await;
    talk(&mut three, "me").await;
    assert_eq!(heard(&mut one).await, "me", "nobody else was heard");
    talk(&mut one, ":roommute").await;
    told(&mut one, "The room has been unmuted!").await;
    talk(&mut two, "at last").await;
    assert_eq!(heard(&mut one).await, "at last");

    let said = world.lines_kept(5).await;
    assert_eq!(said, 5, "all of it is written down");
}

#[tokio::test]
async fn somebody_is_cut_off() {
    let world = World::with(|tables| {
        staff(&["cmd_disconnect"])(tables);
        with(tables, 2, |two| grant(two, "cmd_disconnect"));
    })
    .await;
    let [mut one, mut two] = together(&world).await;

    talk(&mut two, ":dc user-1").await;
    told(
        &mut two,
        "The Habbo you wanted to disconnect is more important than you are.",
    )
    .await;
    for (line, answer) in [
        (":dc", "Please provide a username!"),
        (":dc user-9", "User not found."),
        (":dc USER-1", "You cannot disconnect yourself!"),
        (":dc user-2", "user-2 disconnected!"),
    ] {
        talk(&mut one, line).await;
        told(&mut one, answer).await;
    }
    let (headers, _) = two.farewell().await;
    assert!(headers.contains(&DISMISSED), "{headers:?}");
    talk(&mut one, ":dc user-2").await;
    told(&mut one, "User not found.").await;
    assert_eq!(world.book(3).await[2], "2 out");
}

#[tokio::test]
async fn people_are_shown_out() {
    let world = World::with(|tables| {
        staff(&["cmd_kickall", "cmd_softkick"])(tables);
        with(tables, 3, |three| grant(three, "acc_unkickable"));
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    let mut three = world.log_in(3).await;
    three.go_to(1).await;
    two.so_far().await;

    talk(&mut one, ":softkick user-9").await;
    told(&mut one, "user-9 not found").await;
    talk(&mut one, ":softkick user-1").await;
    told(&mut one, "You can not softkick yourself!").await;
    talk(&mut one, ":softkick user-3").await;
    talk(&mut one, ":softkick user-2").await;
    let mut before = Vec::new();
    while before.last() != Some(&HOTEL_VIEW) {
        before.extend(two.hear(1).await);
    }
    assert!(!before.contains(&ERROR), "{before:?}");

    two.go_to(1).await;
    talk(&mut one, ":kickall time to go").await;
    assert_eq!(text(&mut two, ALERT).await, "time to go \r\n-user-1");
    assert_eq!(number(&two.until(ERROR).await), 4008);
    two.until(HOTEL_VIEW).await;
    let still_there = three.so_far().await;
    assert!(still_there.contains(&ALERT));
    assert!(!still_there.contains(&HOTEL_VIEW));
}

#[tokio::test]
async fn somebody_is_followed_and_summoned() {
    let world = World::with(|tables| {
        staff(&["cmd_stalk", "cmd_summon"])(tables);
        // Nobody gets in there by themselves.
        tables.rooms.get_mut(&1).unwrap().access = Access::Friends;
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let mut two = world.log_in(2).await;
    two.go_to(2).await;
    let _front = world.log_in(3).await;
    let _boss = world.log_in(4).await;

    for (line, answer) in [
        (
            ":stalk",
            "Specify the username of the Habbo you want to follow!",
        ),
        (":stalk user-9", "user-9 seems to be offline."),
        (":stalk user-3", "user-3 seems to be outside of an room."),
        (":stalk user-1", "I tried something silly"),
        (
            ":summon",
            "Specify the username of the Habbo you want to summon!",
        ),
        (":summon user-9", "%% is not online!"),
        (":summon user-1", "I tried something silly."),
    ] {
        talk(&mut one, line).await;
        told(&mut one, answer).await;
    }
    talk(&mut one, ":stalk user-2").await;
    let data = one.until(ROOM_DATA).await;
    assert_eq!(number(&data[1..]), 2);

    talk(&mut one, ":summon user-2").await;
    told(&mut one, "user-2 summoned!").await;
    assert_eq!(number(&two.until(FORWARD).await), 1);
    assert_eq!(
        text(&mut two, ALERT).await,
        "You've been summoned by user-1!"
    );
    two.go_to(1).await;
    talk(&mut one, ":summon user-2").await;
    told(&mut one, "user-2 is in this room already!").await;
    talk(&mut one, ":stalk user-2").await;
    told(&mut one, "user-2 seems to be in this room already!").await;

    // It was for that one time.
    two.go_to(2).await;
    two.ask_for_room(1, "").await;
    two.until(899).await;
}

#[tokio::test]
async fn as_many_are_summoned_as_there_is_room_for() {
    let world = World::with(|tables| {
        staff(&["cmd_summonrank"])(tables);
        tables.rooms.get_mut(&1).unwrap().max_users = 3;
        with(tables, 2, |two| grant(two, "acc_unkickable"));
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let mut people = Vec::new();
    for user in [2, 3, 4, 5] {
        people.push(world.log_in(user).await);
    }

    talk(&mut one, ":summonrank").await;
    talk(&mut one, ":summonrank everybody").await;
    told(&mut one, "Potatohead!").await;
    talk(&mut one, ":summonrank 0").await;
    one.so_far().await;
    let mut summoned = Vec::new();
    for client in &mut people {
        summoned.push(client.so_far().await == [FORWARD]);
    }
    assert_eq!(summoned, [false, true, true, false]);
}

#[tokio::test]
async fn an_owner_changes_their_room() {
    let world = World::with(staff(&["cmd_setmax", "cmd_diagonal", "cmd_setspeed"])).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    for (line, answer) in [
        (":setmax", "No number specified. Dork."),
        (
            ":setmax 0",
            "Invalid number. Specify a number between 0 and 9999",
        ),
        (
            ":setmax 9999",
            "Invalid number. Specify a number between 0 and 9999",
        ),
        (
            ":setmax some",
            "Invalid number. Specify a number between 0 and 9999",
        ),
        (
            ":setmax 1",
            "Success! Maximum users in this room changed to 1.",
        ),
        (":diagonal", "You can no longer walk diagonally!"),
        (":setspeed fast", "Please use a valid number."),
        (":setspeed 101", "Please use a number between 0 and 100."),
        (":speed -1", "Succes! Old speed: 4. New Speed: -1."),
    ] {
        talk(&mut one, line).await;
        told(&mut one, answer).await;
    }
    let mut two = world.log_in(2).await;
    two.ask_for_room(1, "").await;
    // There is a line for the one place.
    two.until(2208).await;
    let rules = |tables: &Tables| {
        let room = &tables.rooms[&1];
        (room.max_users, room.allows_diagonals, room.roller_speed)
    };
    world.keeps(rules, (1, false, -1)).await;
    talk(&mut one, ":diagonal").await;
    told(&mut one, "You can now walk diagonally!").await;

    one.go_to(2).await;
    talk(&mut one, ":setmax 5").await;
    told(&mut one, "You cannot do that!").await;
    talk(&mut one, ":diagonal").await;
    assert_eq!(
        heard(&mut one).await,
        ":diagonal",
        "it is not theirs to say"
    );
}

#[tokio::test]
async fn a_room_is_cleared() {
    let world = World::with(|tables| {
        staff(&["cmd_pickall", "cmd_ejectall"])(tables);
        tables.catalogue.push(sample::article(1));
        for (id, owner, x) in [(1, 1, 1), (2, 1, 2), (3, 2, 3)] {
            let mut item = sample::stored(id, owner);
            (item.place.room, item.place.x, item.place.y) = (1, x, 3);
            tables.furniture.insert(id, item);
        }
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    two.so_far().await;

    talk(&mut one, ":ejectall").await;
    two.until(3151).await;
    assert_eq!(world.stored(3, 0).await.owner, 2);
    assert_eq!(world.change(|tables| tables.furniture[&1].place.room), 1);
    talk(&mut one, ":pickall").await;
    one.until(3151).await;
    world.stored(1, 0).await;
    world.stored(2, 0).await;
}

#[tokio::test]
async fn a_room_is_closed_and_opened_again() {
    let world = World::with(|tables| {
        staff(&["cmd_reload_room", "cmd_unload"])(tables);
        with(tables, 2, |two| {
            grant(two, "cmd_reload_room");
            grant(two, "cmd_unload");
        });
    })
    .await;
    let [mut one, mut two] = together(&world).await;

    talk(&mut two, ":reload").await;
    told(&mut two, "You cannot do that!").await;
    talk(&mut two, ":unload").await;
    told(&mut two, "You cannot do that!").await;
    talk(&mut one, ":reload").await;
    for client in [&mut one, &mut two] {
        assert_eq!(number(&client.until(FORWARD).await), 1);
        client.go_to(1).await;
    }
    talk(&mut one, ":reload").await;
    told(&mut one, "You cannot do that!").await;

    talk(&mut one, ":unload").await;
    one.until(HOTEL_VIEW).await;
    two.until(HOTEL_VIEW).await;
    one.go_to(1).await;
    assert!(!two.so_far().await.contains(&FORWARD));
    talk(&mut one, "echo").await;
    assert_eq!(heard(&mut one).await, "echo");
}

#[tokio::test]
async fn whoever_comes_while_a_room_closes_waits_for_it() {
    let world = World::with(|tables| {
        staff(&["cmd_unload"])(tables);
        tables.slow_to_furnish.insert(1, Duration::from_millis(50));
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    let mut three = world.log_in(3).await;
    three.ask_for_room(1, "").await;
    three.until(1840).await;

    talk(&mut one, ":unload").await;
    three.say(2300, |_| {}).await;
    three.until(ROOM_DATA).await;
    two.until(HOTEL_VIEW).await;
    talk(&mut three, "hello?").await;
    assert_eq!(heard(&mut three).await, "hello?");
}

#[tokio::test]
async fn the_hotel_learns_while_it_is_open() {
    let world = World::open(careful(), |tables| {
        staff(&[
            "cmd_update_texts",
            "cmd_update_wordfilter",
            "cmd_update_chat_bubbles",
            "cmd_update_permissions",
        ])(tables);
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    world.change(|tables| {
        let texts = [
            ("commands.keys.cmd_sit", "siedi"),
            ("commands.succes.cmd_update_texts", "Fatto!"),
        ];
        tables
            .texts
            .extend(texts.map(|(name, text)| (name.to_owned(), text.to_owned())));
        tables.words.push(Word {
            text: "darn".to_owned(),
            replacement: "bobba".to_owned(),
            ..Word::default()
        });
        tables.bubbles.push(Bubble {
            number: 4,
            permission: "acc_blue".to_owned(),
            sold_by: 0,
            stirs_furniture: true,
            gives_way: true,
        });
        let user = Rank {
            id: 1,
            permissions: [("cmd_dance".to_owned(), Grant::Held)].into(),
            ..Rank::default()
        };
        let boss = Rank {
            id: HIGHEST,
            permissions: tables.tickets["a-ticket-for-4"].rank.permissions.clone(),
            ..Rank::default()
        };
        tables.ranks = Ranks::new([user, boss], HashMap::new());
    });

    say(&mut two, 1314, "darn", 4).await;
    assert_eq!(line(&mut one, TALK).await, ("darn".to_owned(), 4));
    talk(&mut one, ":update_wordfilter").await;
    told(&mut one, "Wordfilter reloaded!").await;
    talk(&mut one, ":update_chat_bubbles").await;
    told(&mut one, "Successfully updated chat bubbles").await;
    say(&mut two, 1314, "darn", 4).await;
    assert_eq!(line(&mut one, TALK).await, ("bobba".to_owned(), 0));

    talk(&mut one, ":update_texts").await;
    told(&mut one, "Fatto!").await;
    talk(&mut one, ":sit").await;
    assert_eq!(heard(&mut one).await, ":sit");

    talk(&mut one, ":update_permissions").await;
    // Rank 7 had none in the table before, and has five now.
    told(
        &mut one,
        "Permissions have been refreshed! (2 online refreshed, 6 permission changes)",
    )
    .await;
    world
        .wait_for(|tables| {
            let mut deeds = tables.permission_deeds.iter();
            deeds.any(|deed| {
                deed.to_rank && deed.via == "update_permissions" && deed.after == "ALLOWED"
            })
        })
        .await;
    two.until(PERMISSIONS).await;
    talk(&mut two, ":dance 1").await;
    two.until(DANCE).await;

    world.change(|tables| tables.is_down = true);
    talk(&mut one, ":update_texts").await;
    told(&mut one, "Failed to update texts!").await;
    talk(&mut one, ":update_perms").await;
    told(&mut one, "Something went wrong running that command.").await;
}

#[tokio::test]
async fn the_hotel_closes_when_it_was_said_to() {
    let world = World::with(staff(&["cmd_shutdown"])).await;
    let [mut one, mut two] = together(&world).await;
    let usage = "Usage: :shutdown <minutes 1-1440> [reason], :shutdown now [reason] or :shutdown \
                 cancel";
    for (line, answer) in [
        (":shutdown", usage),
        (":shutdown soon", usage),
        (":shutdown 0", usage),
        (":shutdown 1441", usage),
        (
            ":shutdown cancel",
            "There is no pending shutdown to cancel.",
        ),
    ] {
        talk(&mut one, line).await;
        told(&mut one, answer).await;
    }
    talk(&mut one, ":shutdown 5").await;
    assert_eq!(number(&two.until(CLOSING).await), 5);
    talk(&mut one, ":shutdown CANCEL").await;
    told(&mut one, "The pending shutdown has been cancelled.").await;

    talk(&mut one, ":shutdown now new  floors").await;
    assert_eq!(
        text(&mut two, ALERT).await,
        "<b>WARNING!</b> \r\nThe server is shutting down. All changes made from now on may not \
         get saved!\r\nReason specified: <b>new floors</b>\r\r- user-1"
    );
    let store = world.store.clone();
    let (outcome, ..) = tokio::join!(world.outcome(), one.farewell(), two.farewell());
    outcome.unwrap();
    assert!(
        store
            .tables
            .lock()
            .unwrap()
            .book
            .contains(&"2 out".to_owned())
    );
}

/// What the hotel tells somebody in their ear.
async fn line_of(client: &mut Client) -> String {
    line(client, WHISPER).await.0
}

/// What an alert says.
async fn alerted(client: &mut Client) -> String {
    let body = client.until(ALERT).await;
    PacketReader::new(&body).read_string().unwrap().into_owned()
}

#[tokio::test]
async fn a_ban_is_typed_and_lifted_again() {
    let world = World::open(careful(), staff(&["cmd_ban", "cmd_unban"])).await;
    let [mut one, mut two] = together(&world).await;
    let mut said = async |line: &str| {
        talk(&mut one, line).await;
        line_of(&mut one).await
    };

    assert_eq!(said(":ban").await, "Please provide a username!");
    assert_eq!(
        said(":ban user-2").await,
        "Please provide a time in seconds!"
    );
    assert_eq!(said(":ban user-2 long").await, "Please use a valid number.");
    let short = "Ban time must be more than 600 seconds (Which equals 10 minutes.)";
    assert_eq!(said(":ban user-2 599").await, short);
    assert_eq!(said(":ban USER-1 600").await, "You cannot ban yourself.");
    assert_eq!(said(":ban nobody 600").await, "Target could not be found.");

    let done = "user-2 banned for 600 seconds with reason be nice ";
    assert_eq!(said(":ban user-2 600 be  nice").await, done);
    assert_eq!(number(&two.until(DISMISSED).await), 1);
    // Nobody has to be here for it.
    said(":ban user-3 700").await;

    assert_eq!(said(":unban").await, "No username specified!");
    assert_eq!(said(":unban user-2").await, "No bans found for user-2.");
    assert_eq!(said(":unban user-3").await, "user-3 has been unbanned.");
    world
        .wait_for(|tables| {
            let book = &tables.watch_book;
            [
                "2 banned by account by 1 for 600, be nice ",
                "3 banned by account by 1 for 700, ",
                "user-3 unbanned by 1 of 7",
            ]
            .iter()
            .all(|wanted| book.iter().any(|noted| noted == wanted))
        })
        .await;
}

#[tokio::test]
async fn a_ban_of_an_address_reaches_whoever_is_there() {
    let world = World::open(careful(), |tables| {
        staff(&["cmd_ip_ban", "cmd_machine_ban"])(tables);
        tables.ranks_of.insert(4, HIGHEST + 1);
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    let mut three = world.log_in(3).await;

    talk(&mut one, ":ipban user-1").await;
    assert_eq!(line_of(&mut one).await, "You cannot IP Ban yourself!");
    talk(&mut one, ":ipban user-4").await;
    let refusal = "The Habbo you want to ban has a higher rank than you.";
    assert_eq!(line_of(&mut one).await, refusal);
    talk(&mut one, ":macban").await;
    assert_eq!(line_of(&mut one).await, "Target could not be found.");

    // Everybody here comes from one address. No machine is known, so it is the address that counts.
    talk(&mut one, ":macban user-2 bots").await;
    let done = "2 accounts have been MAC banned!";
    assert_eq!(line_of(&mut one).await, done);
    assert_eq!(number(&two.until(DISMISSED).await), 1);
    assert_eq!(number(&three.until(DISMISSED).await), 1);
    world
        .wait_for(|tables| {
            let book = &tables.watch_book;
            let of = |user| format!("{user} banned by ip by 1 for 315569260, bots ");
            [2, 3].iter().all(|user| book.contains(&of(*user)))
        })
        .await;
}

#[tokio::test]
async fn whoever_is_asked_about_is_told_of() {
    let world = World::open(careful(), staff(&["cmd_userinfo"])).await;
    let [mut one, _two] = together(&world).await;

    talk(&mut one, ":userinfo").await;
    assert_eq!(line_of(&mut one).await, "Please provide an username!");
    talk(&mut one, ":userinfo nobody").await;
    assert_eq!(line_of(&mut one).await, "User nobody not found!");

    talk(&mut one, ":userinfo user-3").await;
    let told = alerted(&mut one).await;
    let start = "Userinfo:  <b>user-3</b> (<b>3</b>)\rID: 3\rUsername: user-3\rMotto: [hi]\r";
    assert!(told.starts_with(start), "{told:?}");
    assert!(told.contains("\rOnline: No\r") && !told.contains("Current IP"));
    let end = "\r\r<b>Latest name changes:<b><br/>1970-01-01 00:00:00 : before<br/>";
    assert!(told.ends_with(end), "{told:?}");

    talk(&mut one, ":userinfo user-2").await;
    let told = alerted(&mut one).await;
    assert!(
        told.contains("\r\r<b>Current Activity</b>\rRoom: "),
        "{told:?}"
    );
    assert!(told.contains("Allow Trade: "), "{told:?}");
    assert!(told.contains("\r<b>Other accounts (0):</b>\r"), "{told:?}");
}
