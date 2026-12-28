//! What friends write to each other, in lines and in conversations.

use std::time::Duration;

use polaris_protocol::PacketReader;
use polaris_server::House;
use polaris_server::account::Account;
use polaris_server::chat::Word;
use polaris_server::friend::FriendCare;

use crate::friends::{grant, nothing, numbers, people};
use crate::memory::Tables;
use crate::world::{Client, World, number};

const NOT_INVITED: u16 = 462;
const WRITTEN: u16 = 1587;
const UNDELIVERED: u16 = 3359;
const INVITED: u16 = 3870;
const HAS_READ: u16 = 4086;
const TYPES: u16 = 4088;
const CONVERSATIONS: u16 = 4900;
const PAGE: u16 = 4901;
const NOTED: u16 = 4902;
const UNSENT: u16 = 4903;
const LETTER: u16 = 4904;
const READ_UP_TO: u16 = 4905;

/// Users 1 to 3, who are all friends.
fn three(tables: &mut Tables) {
    people(&[(1, &[2, 3]), (2, &[1, 3]), (3, &[1, 2])], nothing)(tables);
}

/// A hotel that takes out words, and keeps a log.
fn strict() -> House {
    House {
        friends: FriendCare {
            filters: true,
            keeps_log: true,
            ..World::house().friends
        },
        ..World::house()
    }
}

async fn write(client: &mut Client, to: i32, text: &str) {
    client
        .say(3567, |body| {
            body.write_i32(to);
            body.write_string(text).unwrap();
        })
        .await;
}

async fn send(client: &mut Client, to: (i32, i32), what: (i32, i32), text: &str, extra: &str) {
    client
        .say(4902, |body| {
            for number in [to.0, to.1, what.0, what.1] {
                body.write_i32(number);
            }
            body.write_string(text).unwrap();
            body.write_string(extra).unwrap();
        })
        .await;
}

/// The next line somebody hears: from whom, what, and whether there is anything about it.
async fn line(client: &mut Client) -> (i32, String, String) {
    let body = client.until(WRITTEN).await;
    let mut body = PacketReader::new(&body);
    let from = body.read_i32().unwrap();
    let text = body.read_string().unwrap().into_owned();
    body.read_i32().unwrap();
    let about = body
        .read_string()
        .map_or(String::new(), std::borrow::Cow::into_owned);
    (from, text, about)
}

fn said(from: i32, text: &str, about: &str) -> (i32, String, String) {
    (from, text.to_owned(), about.to_owned())
}

/// A letter: its number, who wrote it, and what it says.
fn letter(body: &mut PacketReader<'_>) -> (i32, i32, String, String) {
    let (id, from) = (body.read_i32().unwrap(), body.read_i32().unwrap());
    assert_eq!(body.read_i32().unwrap(), 0);
    let text = body.read_string().unwrap().into_owned();
    let extra = body.read_string().unwrap().into_owned();
    body.read_i32().unwrap();
    (id, from, text, extra)
}

async fn pause() {
    tokio::time::sleep(Duration::from_millis(800)).await;
}

#[tokio::test]
async fn a_line_reaches_a_friend_or_waits_for_them() {
    let world = World::with(three).await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    write(&mut one, 2, "  hello  ").await;
    assert_eq!(line(&mut two).await, said(1, "hello", ""));

    write(&mut one, 2, "again").await;
    assert_eq!(numbers(&one.until(UNDELIVERED).await)[..2], [10, 2]);
    pause().await;
    write(&mut one, 9, "who").await;
    assert_eq!(numbers(&one.until(UNDELIVERED).await)[..2], [6, 9]);
    // Neither is anybody.
    write(&mut one, -1, "staff").await;
    write(&mut one, 2, "  ").await;
    pause().await;
    write(&mut one, 3, "are you there").await;
    assert_eq!(line(&mut one).await, said(3, "", "offline-sent"));

    let mut three = world.log_in(3).await;
    three.say(9416, |_| {}).await;
    assert_eq!(line(&mut three).await, said(1, "are you there", "offline"));
    three.say(9416, |_| {}).await;
    three.so_far().await;
    let written = world.change(|tables| tables.letters.len());
    assert_eq!(written, 2, "both are in conversations");
}

#[tokio::test]
async fn whoever_hides_is_written_to_as_if_they_were_away() {
    let hides = |account: &mut Account| {
        account.preferences.privacy.hides_online = account.id == 2;
    };
    let world = World::with(people(&[(1, &[2]), (2, &[1])], hides)).await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    write(&mut one, 2, "hello").await;
    assert_eq!(line(&mut two).await, said(1, "hello", ""));
    assert_eq!(line(&mut one).await, said(2, "", "offline-sent"));
}

#[tokio::test]
async fn words_are_taken_out_and_may_mute_whoever_writes_them() {
    let world = World::open(strict(), |tables| {
        three(tables);
        tables.words.push(Word {
            text: "darn".to_owned(),
            replacement: "bobba".to_owned(),
            mute_for: 60,
            ..Word::default()
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    write(&mut one, 2, "Oh DARN it").await;
    let worded = one.until(NOTED).await;
    let mut worded = PacketReader::new(&worded);
    let about = [(); 5].map(|()| worded.read_i32().unwrap());
    assert_eq!((about[0], about[1], about[2], about[4]), (0, 0, 0, 2));
    assert_eq!(worded.read_string().unwrap(), "Oh DARN it");
    assert_eq!(worded.read_string().unwrap(), "Oh bobba it");
    assert_eq!(line(&mut two).await, said(1, "Oh bobba it", ""));
    assert_eq!(
        world.change(|tables| tables.letter_book.clone()),
        ["1 to 2: Oh bobba it"]
    );

    write(&mut one, 2, "sorry").await;
    assert_eq!(numbers(&one.until(UNDELIVERED).await)[..2], [4, 2]);
    send(&mut one, (0, 2), (8, 0), "sorry", "").await;
    assert_eq!(numbers(&one.until(UNSENT).await), [8, 7]);
    one.say(1276, |body| {
        body.write_i32(1);
        body.write_i32(2);
        body.write_string("come").unwrap();
    })
    .await;
    one.so_far().await;
    assert!(!two.so_far().await.contains(&INVITED));
}

#[tokio::test]
async fn the_staff_write_to_each_other_as_to_a_friend() {
    let staff = |account: &mut Account| {
        if account.id != 3 {
            grant(account, "acc_staff_chat");
        }
    };
    let world = World::with(people(&[(1, &[]), (2, &[]), (3, &[])], staff)).await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    let mut three = world.log_in(3).await;
    write(&mut one, -1, "tea?").await;
    let (from, text, about) = line(&mut two).await;
    assert_eq!((from, text.as_str()), (-1, "tea?"));
    assert!(about.starts_with("user-1/") && about.ends_with("/1"));
    pause().await;
    // Commands are for the hotel, and there is no such one.
    write(&mut one, -1, ":tea").await;
    pause().await;
    send(&mut one, (0, -1), (5, 0), "coffee?", "").await;
    assert_eq!(number(&one.until(NOTED).await), 5);
    assert_eq!(line(&mut two).await.1, "coffee?");
    pause().await;
    send(&mut one, (0, -1), (6, 0), "coffee?", "more").await;
    assert_eq!(numbers(&one.until(UNSENT).await), [6, 1]);
    write(&mut three, -1, "me too").await;
    assert!(!three.so_far().await.contains(&WRITTEN));
    assert!(!two.so_far().await.contains(&WRITTEN));
    assert_eq!(world.change(|tables| tables.letters.len()), 0);
}

#[tokio::test]
async fn friends_are_asked_to_come_once_each() {
    let change = |account: &mut Account| {
        account.preferences.privacy.blocks_room_invites = account.id == 3;
    };
    let world = World::with(people(&[(1, &[2, 3, 4]), (2, &[]), (3, &[])], change)).await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    let mut three = world.log_in(3).await;
    one.say(1276, |body| {
        let friends = [2, 2, 3, 4, 9, -1];
        body.write_i32(i32::try_from(friends.len()).unwrap());
        for friend in friends {
            body.write_i32(friend);
        }
        body.write_string(" come ").unwrap();
    })
    .await;
    let asked = two.until(INVITED).await;
    let mut asked = PacketReader::new(&asked);
    assert_eq!(asked.read_i32().unwrap(), 1);
    assert_eq!(asked.read_string().unwrap(), "come");
    assert_eq!(numbers(&one.until(NOT_INVITED).await), [0, 2, 3, 4]);
    assert!(!two.so_far().await.contains(&INVITED));
    assert!(!three.so_far().await.contains(&INVITED));
}

#[tokio::test]
async fn a_conversation_is_begun_and_read_again() {
    let world = World::with(three).await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    two.say(4087, |body| {
        body.write_i32(1);
        body.write_bool(true);
    })
    .await;
    assert_eq!(one.until(TYPES).await[..], [0, 0, 0, 2, 1]);

    send(&mut one, (0, 2), (77, 0), " hello ", "extra").await;
    assert_eq!(numbers(&one.until(NOTED).await)[..3], [77, 1, 1]);
    let body = two.until(LETTER).await;
    let mut body = PacketReader::new(&body);
    assert_eq!(body.read_i32().unwrap(), 1);
    let first = (1, 1, "hello".to_owned(), "extra".to_owned());
    assert_eq!(letter(&mut body), first);
    send(&mut two, (1, 0), (3, 0), "you too", "").await;
    assert_eq!(numbers(&two.until(NOTED).await)[..3], [3, 1, 2]);
    assert_eq!(number(&one.until(LETTER).await), 1);

    let page = async |client: &mut Client, before: i32, most: i32| {
        client
            .say(4901, |body| {
                for number in [1, before, most] {
                    body.write_i32(number);
                }
            })
            .await;
        let body = client.until(PAGE).await;
        let mut body = PacketReader::new(&body);
        assert_eq!(body.read_i32().unwrap(), 1);
        let has_more = body.read_bool().unwrap();
        let count = body.read_i32().unwrap();
        let texts: Vec<String> = (0..count).map(|_| letter(&mut body).2).collect();
        (has_more, texts)
    };
    let texts = |texts: &[&str]| texts.iter().map(|&text| text.to_owned()).collect();
    assert_eq!(
        page(&mut one, 0, 50).await,
        (false, texts(&["hello", "you too"]))
    );
    pause().await;
    assert_eq!(page(&mut one, 0, -4).await, (true, texts(&["you too"])));
    pause().await;
    assert_eq!(page(&mut one, 2, 1).await, (false, texts(&["hello"])));

    for _ in 0..2 {
        one.say(4900, |_| {}).await;
        let all = one.until(CONVERSATIONS).await;
        assert_eq!(numbers(&all)[..4], [1, 1, 0, 2]);
        tokio::time::sleep(Duration::from_millis(1_010)).await;
    }
    one.say(4085, |body| body.write_i32(2)).await;
    assert_eq!(numbers(&two.until(READ_UP_TO).await), [1, 1, 2]);
    assert_eq!(number(&two.until(HAS_READ).await), 1);
    assert_eq!(numbers(&one.until(READ_UP_TO).await), [1, 1, 2]);
    two.say(4903, |body| {
        body.write_i32(1);
        body.write_i32(1);
    })
    .await;
    assert_eq!(numbers(&one.until(READ_UP_TO).await), [1, 2, 1]);
    assert!(!one.so_far().await.contains(&HAS_READ));
    assert_eq!(
        world.change(|tables| tables.letter_book.clone()),
        ["the log of 1", "1 has read 2", "2 has read 1"]
    );
}

#[tokio::test]
async fn nobody_reads_or_writes_where_they_are_not() {
    let world = World::with(|tables| {
        three(tables);
        tables.conversations.insert(1, vec![2, 3]);
        tables.conversations.insert(2, vec![1, 9]);
        tables.conversations.insert(3, vec![1, 2, 3]);
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    one.say(4901, |body| {
        for number in [1, 0, 10] {
            body.write_i32(number);
        }
    })
    .await;
    // They are not in it, are no friend of somebody who is, or send what cannot be sent.
    let attempts = [
        ((1, 0), 0, "hi", 6),
        ((2, 0), 0, "hi", 6),
        ((0, 9), 0, "hi", 6),
        ((0, 0), 0, "hi", 1),
        ((3, 0), 0, " ", 1),
        ((3, 0), 1, "hi", 1),
        ((3, 0), 4, "12", 1),
        ((3, 0), 4, "x", 1),
        ((1, 0), 4, "x", 6),
    ];
    for (number, (to, kind, text, why)) in (1..).zip(attempts) {
        send(&mut one, to, (number, kind), text, "").await;
        assert_eq!(numbers(&one.until(UNSENT).await), [number, why], "{to:?}");
        pause().await;
    }
    send(&mut one, (3, 0), (20, 0), "hi", "").await;
    assert_eq!(numbers(&one.until(NOTED).await)[..3], [20, 3, 1]);
    assert_eq!(number(&two.until(LETTER).await), 3);
    send(&mut one, (3, 0), (21, 0), "hi", "").await;
    assert_eq!(numbers(&one.until(UNSENT).await), [21, 7]);
    assert!(!one.so_far().await.contains(&PAGE));
}
