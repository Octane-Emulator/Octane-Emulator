//! Saying something, and not wanting to hear it.

use std::time::{SystemTime, UNIX_EPOCH};

use polaris_protocol::PacketReader;
use polaris_server::account::{Account, Grant};
use polaris_server::chat::{Bubble, Entry, Word};
use polaris_server::{House, sample};

use crate::memory::Tables;
use crate::world::{Client, World, number};

const IGNORED: u16 = 126;
const IGNORING: u16 = 207;
const SILENCED: u16 = 566;
const SHOUT: u16 = 1036;
const TALK: u16 = 1446;
const TYPING: u16 = 1717;
const MUTED: u16 = 826;
const NAMED: u16 = 2182;
const WHISPER: u16 = 2704;

/// The bubble the hotel tells somebody something in.
const NOTICE: i32 = 1;

/// Room 1 belongs to user 1, and room 2 to nobody who is here. Both take three lines in a row.
fn rooms(tables: &mut Tables) {
    for (id, owner) in [(1, 1), (2, 9)] {
        let mut room = sample::room(id);
        room.owner_id = owner;
        room.chat.distance = 50;
        tables.rooms.insert(id, room);
    }
}

/// A user with something about them.
fn with(tables: &mut Tables, user: i32, change: impl FnOnce(&mut Account)) {
    let mut account = sample::account(user);
    change(&mut account);
    tables
        .tickets
        .insert(format!("a-ticket-for-{user}"), account);
}

fn grant(account: &mut Account, permission: &str) {
    account
        .rank
        .permissions
        .insert(permission.to_owned(), Grant::Held);
}

/// A hotel that writes down what is said, and filters it.
fn careful() -> House {
    let mut house = House {
        releases: "TEST".to_owned(),
        ..House::default()
    };
    house.chat.keeps_log = true;
    house.chat.filters_rooms = true;
    house.chat.mute_for_reported = 600;
    house
}

fn now() -> i64 {
    let since_1970 = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    since_1970.as_secs().try_into().unwrap()
}

async fn say(client: &mut Client, how: u16, text: &str, bubble: i32) {
    client
        .say(how, |body| {
            body.write_string(text).unwrap();
            body.write_i32(bubble);
            body.write_string("").unwrap();
        })
        .await;
}

async fn talk(client: &mut Client, text: &str) {
    say(client, 1314, text, 0).await;
}

async fn whisper(client: &mut Client, text: &str) {
    say(client, 1543, text, 0).await;
}

/// The next line somebody hears that is said this way: its words, and the bubble.
async fn line(client: &mut Client, how: u16) -> (String, i32) {
    let line = client.until(how).await;
    let mut body = PacketReader::new(&line);
    body.read_i32().unwrap();
    let text = body.read_string().unwrap().into_owned();
    body.read_i32().unwrap();
    (text, body.read_i32().unwrap())
}

async fn heard(client: &mut Client) -> String {
    line(client, TALK).await.0
}

async fn ask_about(client: &mut Client, header: u16, user: i32) {
    client.say(header, |body| body.write_i32(user)).await;
}

/// Whom of each other they ignore: the user, and what became of it.
async fn ignoring(client: &mut Client) -> (i32, i32) {
    let told = client.until(IGNORING).await;
    let mut body = PacketReader::new(&told);
    let result = body.read_i32().unwrap();
    (body.read_i32().unwrap(), result)
}

/// Users 1 and 2 in room 1.
async fn together(world: &World) -> [Client; 2] {
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    [one, two]
}

#[tokio::test]
async fn what_somebody_says_is_heard_and_written_down() {
    let world = World::open(careful(), |tables| {
        rooms(tables);
        with(tables, 2, |two| two.club_until = i64::MAX);
    })
    .await;
    let [mut one, mut two] = together(&world).await;

    talk(&mut one, "hello @red@:)").await;
    assert_eq!(heard(&mut one).await, "hello :)");
    assert_eq!(heard(&mut two).await, "hello :)");
    talk(&mut two, "@red@hello").await;
    assert_eq!(heard(&mut one).await, "@red@hello", "the club has colours");
    whisper(&mut one, "USER-2 psst").await;
    assert_eq!(line(&mut two, WHISPER).await.0, "psst");

    let (store, ..) = tokio::join!(world.close(), one.farewell(), two.farewell());
    let tables = store.tables.lock().unwrap();
    let written: Vec<_> = tables
        .chatlog
        .iter()
        .map(|entry| (entry.room, entry.from, entry.to, entry.text.as_str()))
        .collect();
    assert_eq!(
        written,
        [
            (1, 1, None, "hello @red@:)"),
            (1, 2, None, "@red@hello"),
            (1, 1, Some(2), "psst"),
        ]
    );
    assert!(tables.chatlog.iter().all(|e| (now() - e.at).abs() < 60));
}

#[tokio::test]
async fn nothing_is_written_down_in_a_hotel_that_does_not_ask_for_it() {
    let world = World::with(rooms).await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut one, "hello").await;
    heard(&mut two).await;
    let (store, ..) = tokio::join!(world.close(), one.farewell(), two.farewell());
    assert_eq!(store.tables.lock().unwrap().chatlog, []);
}

#[tokio::test]
async fn a_whisper_to_nobody_in_the_room_is_not_said() {
    let world = World::open(careful(), rooms).await;
    let [mut one, _two] = together(&world).await;
    let mut three = world.log_in(3).await;
    three.go_to(2).await;
    one.so_far().await;

    for nobody in ["user-3 psst", "user-4 psst", "psst", ""] {
        whisper(&mut one, nobody).await;
    }
    assert_eq!(one.so_far().await, [0; 0]);
    assert_eq!(world.change(|tables| tables.chatlog.len()), 0);
}

#[tokio::test]
async fn how_far_somebody_is_heard_is_for_the_room_to_say() {
    let world = World::with(|tables| {
        rooms(tables);
        tables.rooms.get_mut(&2).unwrap().chat.distance = 1;
    })
    .await;
    let mut near = world.log_in(3).await;
    near.go_to(2).await;
    let mut far = world.log_in(2).await;
    far.go_to(2).await;
    far.walk(3, 3).await;
    // Four squares and a half away, one step at a time.
    while !String::from_utf8_lossy(&near.until(1640).await).contains("/mv 3,3,") {}
    near.until(1640).await;
    far.so_far().await;

    talk(&mut near, "quietly").await;
    assert_eq!(heard(&mut near).await, "quietly");
    talk(&mut near, "to nobody").await;
    say(&mut near, 2085, "loudly", 0).await;
    let mut told = Vec::new();
    while told.last() != Some(&SHOUT) {
        told.extend(far.hear(1).await);
    }
    assert!(!told.contains(&TALK), "{told:?}");
}

#[tokio::test]
async fn nobody_is_heard_from_the_front_of_the_hotel() {
    let world = World::open(careful(), rooms).await;
    let mut client = world.log_in(1).await;
    talk(&mut client, "anybody?").await;
    client.say(1597, |_| {}).await;
    assert_eq!(client.so_far().await, [0; 0]);
}

#[tokio::test]
async fn the_others_see_that_somebody_is_typing() {
    let world = World::with(rooms).await;
    let [mut one, mut two] = together(&world).await;
    for (header, is_typing) in [(1597, 1), (1474, 0)] {
        two.say(header, |_| {}).await;
        assert_eq!(one.until(TYPING).await[4..], [0, 0, 0, is_typing]);
    }
}

#[tokio::test]
async fn too_much_at_once_is_muted_and_stays_so_in_the_next_room() {
    let world = World::open(careful(), rooms).await;
    let [mut one, mut two] = together(&world).await;
    for text in ["1", "2", "3", "4", "5"] {
        talk(&mut two, text).await;
    }
    for text in ["1", "2", "3"] {
        assert_eq!(heard(&mut one).await, text);
    }
    assert_eq!(number(&two.until(SILENCED).await), 60);
    assert_eq!(number(&two.until(MUTED).await), 60);
    let left = number(&two.until(MUTED).await);
    assert!((58..=60).contains(&left), "{left}: for the fifth");
    assert!(!one.so_far().await.contains(&TALK));

    two.go_to(2).await;
    for told in [SILENCED, MUTED] {
        let left = number(&two.until(told).await);
        assert!((55..=60).contains(&left), "{left}");
    }

    let (store, ..) = tokio::join!(world.close(), one.farewell(), two.farewell());
    let tables = store.tables.lock().unwrap();
    // Whoever is muted is not listened to. The line that was too much is.
    assert_eq!(tables.chatlog.len(), 4);
    let muted = tables.book.iter().find(|entry| entry.contains("muted"));
    let until: i64 = muted.unwrap().rsplit(' ').next().unwrap().parse().unwrap();
    assert!((now() + 40..=now() + 60).contains(&until), "{muted:?}");
}

#[tokio::test]
async fn whoever_may_say_as_much_as_they_like_does() {
    let world = World::with(|tables| {
        rooms(tables);
        with(tables, 2, |two| grant(two, "acc_chat_no_flood"));
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    // The owner has rights in the room, which is as good.
    for (client, last) in [(&mut one, "so there"), (&mut two, "and there")] {
        for text in ["1", "2", "3", "4", "5", last] {
            talk(client, text).await;
        }
        while heard(client).await != last {}
    }
}

#[tokio::test]
async fn whoever_is_never_muted_is_only_not_heard() {
    let world = World::with(|tables| {
        rooms(tables);
        with(tables, 2, |two| grant(two, "acc_nomute"));
    })
    .await;
    let [_one, mut two] = together(&world).await;
    for text in ["1", "2", "3", "4", "5"] {
        talk(&mut two, text).await;
    }
    // The fourth is too much. What was said before counts no more after that.
    let mut told = Vec::new();
    for _ in 0..4 {
        while told.last() != Some(&TALK) {
            told.extend(two.hear(1).await);
        }
        told.push(0);
    }
    assert!(
        !told.contains(&SILENCED) && !told.contains(&MUTED),
        "{told:?}"
    );
}

#[tokio::test]
async fn words_are_replaced_hidden_or_answered_for() {
    let world = World::open(careful(), |tables| {
        rooms(tables);
        let word = |text: &str| Word {
            text: text.to_owned(),
            replacement: "bobba".to_owned(),
            ..Word::default()
        };
        tables.words = vec![
            word("Darn"),
            Word {
                hides: true,
                ..word("secret")
            },
            Word {
                is_reported: true,
                ..word("scam")
            },
        ];
        with(tables, 1, |one| grant(one, "acc_chat_no_filter"));
    })
    .await;
    let [mut one, mut two] = together(&world).await;

    talk(&mut one, "darn").await;
    assert_eq!(heard(&mut two).await, "darn", "they may use any word");
    talk(&mut two, "DARN it").await;
    assert_eq!(heard(&mut one).await, "darn", "their own");
    assert_eq!(heard(&mut one).await, "bobba it");

    talk(&mut two, "a secret").await;
    talk(&mut two, "a scam").await;
    assert_eq!(number(&two.until(SILENCED).await), 600);
    talk(&mut two, "sorry").await;
    two.until(MUTED).await;
    talk(&mut one, "so?").await;
    assert_eq!(heard(&mut one).await, "so?", "and nothing before that");

    let log = |tables: &mut Tables| {
        let entries: Vec<Entry> = tables.chatlog.clone();
        entries.into_iter().map(|e| e.text).collect::<Vec<_>>()
    };
    let (store, ..) = tokio::join!(world.close(), one.farewell(), two.farewell());
    assert_eq!(
        log(&mut store.tables.lock().unwrap()),
        ["darn", "DARN it", "a secret", "a scam", "so?"]
    );
}

#[tokio::test]
async fn a_room_and_everybody_in_it_have_words_of_their_own() {
    let world = World::with(|tables| {
        rooms(tables);
        tables.banned_words.insert(1, vec!["cheese".to_owned()]);
        with(tables, 1, |one| {
            one.chat.masked_words = vec!["wine".to_owned()];
        });
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut two, "Cheese and wine").await;
    assert_eq!(heard(&mut two).await, "bobba and wine");
    assert_eq!(heard(&mut one).await, "bobba and bobba");
}

#[tokio::test]
async fn somebody_ignored_is_not_heard_until_they_are_again() {
    let world = World::with(rooms).await;
    let [mut one, mut two] = together(&world).await;

    ask_about(&mut one, 1117, 2).await;
    assert_eq!(ignoring(&mut one).await, (2, 1));
    ask_about(&mut one, 3314, 77).await;
    assert_eq!(ignoring(&mut one).await, (77, 1), "they are not even in");
    ask_about(&mut one, 3314, 77).await;
    assert_eq!(ignoring(&mut one).await, (77, 1));
    one.say(3878, |_| {}).await;
    assert_eq!(
        one.until(IGNORED).await,
        [0, 0, 0, 2, 0, 0, 0, 2, 0, 0, 0, 77]
    );

    talk(&mut two, "can you hear me?").await;
    heard(&mut two).await;
    ask_about(&mut one, 2061, 2).await;
    assert_eq!(ignoring(&mut one).await, (2, 3));
    talk(&mut two, "and now?").await;
    assert_eq!(heard(&mut one).await, "and now?");

    // Themselves, and nobody there can be.
    for nobody in [1, 0, -4] {
        ask_about(&mut one, 1117, nobody).await;
    }
    assert!(!one.so_far().await.contains(&IGNORING));

    let (store, ..) = tokio::join!(world.close(), one.farewell(), two.farewell());
    let mut book = store.tables.lock().unwrap().book.clone();
    book.retain(|entry| entry.starts_with("1 ignores") || entry.starts_with("1 hears"));
    assert_eq!(
        book,
        ["1 ignores 2 for None", "1 ignores 77 for None", "1 hears 2"]
    );
}

#[tokio::test]
async fn staff_are_only_ignored_where_the_hotel_lets_them_be() {
    for may_be in [false, true] {
        let mut house = careful();
        house.chat.staff_may_be_ignored = may_be;
        let world = World::open(house, |tables| {
            rooms(tables);
            with(tables, 2, |two| grant(two, "acc_unignorable"));
            tables.texts.insert(
                "generic.error.ignore_higher_rank".to_owned(),
                "Not them.".to_owned(),
            );
        })
        .await;
        let [mut one, _two] = together(&world).await;
        ask_about(&mut one, 1117, 2).await;
        if may_be {
            assert_eq!(ignoring(&mut one).await, (2, 1));
        } else {
            let notice = line(&mut one, WHISPER).await;
            assert_eq!(notice, ("Not them.".to_owned(), NOTICE));
        }
    }
}

#[tokio::test]
async fn a_bubble_is_worn_by_those_who_may() {
    let world = World::with(|tables| {
        rooms(tables);
        tables.bubbles = vec![Bubble {
            number: 2000,
            permission: String::new(),
            is_sold: true,
        }];
        with(tables, 2, |two| {
            two.chat.owned_bubbles = [2000].into();
        });
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    // Everybody's, the club's, and one that is sold.
    for (bubble, theirs) in [(7, 7), (9, 0), (2000, 2000)] {
        say(&mut two, 1314, "hello", bubble).await;
        assert_eq!(line(&mut two, TALK).await.1, theirs, "{bubble}");
    }
    say(&mut one, 1314, "hello", 2000).await;
    while heard(&mut one).await != "hello" {}

    let mut choose = async |bubble, size| {
        two.say(1030, |body| {
            body.write_i32(bubble);
            body.write_i32(size);
        })
        .await;
    };
    choose(2000, 3).await;
    choose(9, 9).await;
    two.so_far().await;
    let (store, ..) = tokio::join!(world.close(), one.farewell(), two.farewell());
    let mut book = store.tables.lock().unwrap().book.clone();
    book.retain(|entry| entry.contains("talks"));
    assert_eq!(
        book,
        [
            "2 talks in 2000 at Some(3)",
            // They may not have the club's, and nobody reads that large.
            "2 talks in 2000 at None"
        ]
    );
}

#[tokio::test]
async fn a_rank_is_shown_while_somebody_talks() {
    let world = World::with(|tables| {
        rooms(tables);
        with(tables, 2, |two| {
            two.rank.prefix = "ADM".to_owned();
            two.rank.prefix_colour = "#a1a1a1".to_owned();
        });
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut two, "hello").await;
    let name = |body: Vec<u8>| {
        let mut body = PacketReader::new(&body);
        // The user, and which unit they are.
        body.read_i32().unwrap();
        body.read_i32().unwrap();
        body.read_string().unwrap().into_owned()
    };
    assert_eq!(
        name(one.until(NAMED).await),
        "[<font color=\"#a1a1a1\">ADM</font>] user-2"
    );
    heard(&mut one).await;
    assert_eq!(name(one.until(NAMED).await), "user-2");
}

#[tokio::test]
async fn a_hotel_may_ask_for_a_pause_between_lines() {
    let mut house = careful();
    house.chat.flood.asks_for_a_pause = true;
    let world = World::open(house, rooms).await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut one, "one").await;
    talk(&mut one, "two").await;
    assert_eq!(heard(&mut two).await, "one");
    one.so_far().await;
    tokio::time::sleep(std::time::Duration::from_millis(760)).await;
    talk(&mut one, "three").await;
    assert_eq!(heard(&mut two).await, "three");
}
