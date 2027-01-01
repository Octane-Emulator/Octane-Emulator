//! What the hotel's own website has done to people who are in it.

use std::time::Duration;

use octane_protocol::PacketReader;
use octane_server::account::{Rank, Ranks};
use octane_server::chat::Word;
use octane_server::purse::Currency;
use octane_server::rcon::RconCare;
use octane_server::rcon::care::Pace;
use octane_server::{House, sample};
use serde_json::json;

use crate::memory::Tables;
use crate::people::{SHOUT, TALK, WHISPER, grant, line, rooms, text, together, with};
use crate::world::{World, number};

const HOTEL_VIEW: u16 = 122;
const FORWARD: u16 = 160;
const PREFERENCES: u16 = 513;
const SILENCED: u16 = 566;
const RIGHTS: u16 = 780;
const BUBBLE: u16 = 1992;
const HOTEL_ALERT: u16 = 2030;
const ASKS: u16 = 2219;
const CHANGED: u16 = 2275;
const LOOKS_LIKE: u16 = 2429;
const USER_DATA: u16 = 2725;
const CREDITS: u16 = 3475;
const TICKET: u16 = 3609;
const ALERT: u16 = 3801;
const LOOKS: u16 = 3920;
const POPUP: u16 = 3945;
const DISMISSED: u16 = 4000;

/// Two rooms, and a rank 7. There are users 1 to 5, of whom 4 is of the staff.
fn hotel(tables: &mut Tables) {
    rooms(tables);
    tables.ranks_of = (1..=5).map(|user| (user, 1)).collect();
    tables.ranks = Ranks::new(
        [1, 7].map(|id| Rank {
            id,
            ..sample::account(1).rank
        }),
        [].into(),
    );
    with(tables, 4, |account| {
        for permission in [
            "cmd_staffalert",
            "acc_unignorable",
            "acc_modtool_ticket_q",
            "acc_supporttool",
        ] {
            grant(account, permission);
        }
    });
    for (name, says) in [
        ("commands.generic.cmd_staffalert.title", "Staff"),
        (
            "commands.succes.cmd_disconnect.disconnected",
            "%user% is out",
        ),
        ("commands.error.cmd_disconnect.user_offline", "Not here"),
        ("commands.error.cmd_stalk.not_found", "%user% finds nobody"),
        ("commands.error.cmd_stalk.not_room", "In no room"),
        ("commands.generic.cmd_stalk.self", "Yourself"),
        ("commands.generic.cmd_stalk.same_room", "Here"),
        ("rcon.alert.user.change_username", "Choose a name"),
        ("unbanned", "Lifted"),
    ] {
        tables.texts.insert(name.to_owned(), says.to_owned());
    }
}

fn told(status: u8, message: &str) -> (u8, String) {
    (status, message.to_owned())
}

#[tokio::test]
async fn people_are_told_what_the_website_has_to_say() {
    let world = World::with(|tables| {
        hotel(tables);
        with(tables, 2, |account| {
            account.preferences.blocks_alerts = true;
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut deaf = world.log_in(2).await;
    let mut staff = world.log_in(4).await;
    let say = json!({"user_id": "2", "message": "Hello"});
    assert_eq!(world.order("alertuser", say).await, told(0, ""));
    assert_eq!(text(&mut deaf, ALERT).await, "Hello");
    let say = json!({"user_id": 3, "message": "Hello"});
    assert_eq!(world.order("alertuser", say).await, told(2, ""));

    let say = json!({"message": "All"});
    assert_eq!(world.order("hotel_alert", say).await, told(0, ""));
    assert_eq!(text(&mut one, ALERT).await, "All");
    let say = json!({"message": "All", "url": "https://x"});
    assert_eq!(world.order("hotelalert", say).await, told(0, ""));
    let body = one.until(HOTEL_ALERT).await;
    let mut body = PacketReader::new(&body);
    assert_eq!(body.read_string().unwrap(), "All");
    assert_eq!(body.read_string().unwrap(), "https://x");

    let say = json!({"message": "Us"});
    assert_eq!(world.order("staffalert", say).await, told(0, ""));
    assert_eq!(text(&mut staff, ALERT).await, "All");
    assert_eq!(text(&mut staff, ALERT).await, "Staff\r\nUs");
    assert!(!one.so_far().await.contains(&ALERT));
    let heard = deaf.so_far().await;
    assert!(!heard.contains(&ALERT) && !heard.contains(&HOTEL_ALERT));
}

#[tokio::test]
async fn a_bubble_and_a_picture_are_shown() {
    let world = World::with(hotel).await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    let bubble = json!({
        "bubble_key": "admin", "message": "m", "title": "t", "image": "i", "url": "http://u",
        "url_message": "l", "display_type": "BUBBLE",
    });
    assert_eq!(world.order("imagehotelalert", bubble).await, told(0, ""));
    let body = one.until(BUBBLE).await;
    let mut body = PacketReader::new(&body);
    assert_eq!(body.read_string().unwrap(), "admin");
    let count = body.read_i32().unwrap();
    let details: Vec<(String, String)> = (0..count)
        .map(|_| {
            let name = body.read_string().unwrap().into_owned();
            (name, body.read_string().unwrap().into_owned())
        })
        .collect();
    let right = [
        ("linkTitle", "l"),
        ("image", "i"),
        ("display", "BUBBLE"),
        ("linkUrl", "http://u"),
        ("message", "m"),
        ("title", "t"),
    ];
    let right = right.map(|(name, detail)| (name.to_owned(), detail.to_owned()));
    assert_eq!(details, right);

    let picture = json!({"image": "cake"});
    assert_eq!(world.order("epicpopup", picture).await, told(0, "2"));
    let shown = "${image.library.url}notifications/cake.png";
    assert_eq!(text(&mut one, POPUP).await, shown);
    let picture = json!({"image": "https://x/y", "user_id": 2});
    assert_eq!(world.order("epicpopup", picture).await, told(0, "1"));
    assert_eq!(text(&mut two, POPUP).await, shown);
    assert_eq!(text(&mut two, POPUP).await, "https://x/y");
    assert!(!one.so_far().await.contains(&POPUP));
}

#[tokio::test]
async fn people_are_shown_out_and_brought_to_rooms() {
    let world = World::with(hotel).await;
    let [mut one, mut two] = together(&world).await;
    let go = |user, room| json!({"user_id": user, "room_id": room});
    let follow = |user, other| json!({"user_id": user, "follow_id": other});
    assert_eq!(world.order("forwarduser", go(1, 9)).await, told(3, ""));
    assert_eq!(world.order("forwarduser", go(3, 2)).await, told(2, ""));
    for (who, whom, answer) in [
        (1, 3, told(1, "1 finds nobody")),
        (1, 1, told(1, "Yourself")),
        (1, 2, told(1, "Here")),
        (3, 1, told(2, "offline")),
    ] {
        assert_eq!(world.order("stalkuser", follow(who, whom)).await, answer);
    }
    assert_eq!(world.order("forwarduser", go(2, 2)).await, told(0, ""));
    assert_eq!(number(&two.until(FORWARD).await), 2);
    world.people_in(1, 1).await;
    two.go_to(2).await;
    assert_eq!(world.order("stalkuser", follow(1, 2)).await, told(0, ""));
    assert_eq!(number(&one.until(FORWARD).await), 2);

    let out = json!({"username": "USER-2"});
    let answer = told(0, "user-2 is out");
    assert_eq!(world.order("disconnect", out.clone()).await, answer);
    assert!(two.farewell().await.0.contains(&DISMISSED));
    assert_eq!(world.order("disconnect", out).await, told(1, "Not here"));
}

#[tokio::test]
async fn somebody_is_made_to_say_something() {
    let world = World::with(|tables| {
        hotel(tables);
        tables.words = vec![Word {
            text: "Hello".to_owned(),
            replacement: "bobba".to_owned(),
            ..Word::default()
        }];
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    let say = |how: &str, text: &str, bubble| json!({"user_id": 1, "type": how, "message": text, "bubble_id": bubble});
    let talk = say("Talk", "Hello", 23);
    assert_eq!(world.order("talkuser", talk).await, told(0, ""));
    assert_eq!(line(&mut two, TALK).await, ("Hello".to_owned(), 23));
    let shout = say("shout", ":about", -1);
    assert_eq!(world.order("talkuser", shout).await, told(0, ""));
    assert_eq!(line(&mut two, SHOUT).await, (":about".to_owned(), 0));
    let whisper = say("whisper", "psst", 1001);
    assert_eq!(world.order("talkuser", whisper).await, told(0, ""));
    assert_eq!(line(&mut one, WHISPER).await, ("psst".to_owned(), 0));
    assert!(!two.so_far().await.contains(&WHISPER));
    let sing = say("sing", "la", -1);
    let answer = "Talk type: sing not found! Use talk, whisper or shout!";
    assert_eq!(world.order("talkuser", sing).await, told(1, answer));
}

#[tokio::test]
async fn somebody_gets_money_and_loses_it() {
    let world = World::with(|tables| {
        hotel(tables);
        tables.money.insert((1, -1), 100);
    })
    .await;
    let mut one = world.log_in(1).await;
    let give = json!({"user_id": 1, "credits": 50});
    assert_eq!(world.order("givecredits", give).await, told(0, ""));
    let credits = |world: &World| world.change(|tables| tables.bookings.last().cloned());
    one.until(CREDITS).await;
    let booking = credits(&world).unwrap();
    assert_eq!((booking.by, booking.amount), (None, 50));
    assert_eq!(booking.currency, Currency::CREDITS);
    assert_eq!(
        (booking.what, &*booking.reason),
        ("credit_grant", "rcon.givecredits")
    );

    let give = json!({"user_id": 1, "points": 8, "type": 5});
    assert_eq!(world.order("givepoints", give).await, told(0, ""));
    assert_eq!(number(&one.until(CHANGED).await), 8);
    let take = |amount| json!({"user_id": 1, "points": amount, "type": 5});
    assert_eq!(world.order("takepoints", take(3)).await, told(0, ""));
    let body = one.until(CHANGED).await;
    let mut body = PacketReader::new(&body);
    let read: Vec<i32> = (0..3).map(|_| body.read_i32().unwrap()).collect();
    assert_eq!(read, [5, -3, 5]);
    let answer = told(5, "insufficient funds");
    assert_eq!(world.order("takepoints", take(6)).await, answer);
    let give = json!({"user_id": 9, "pixels": 1});
    assert_eq!(
        world.order("givepixels", give).await,
        told(2, "user not found")
    );
    let give = json!({"user_id": 2, "pixels": 1});
    assert_eq!(world.order("givepixels", give).await, told(0, "offline"));
}

#[tokio::test]
async fn a_website_hears_that_somebody_who_is_there_got_no_money() {
    let world = World::with(|tables| {
        hotel(tables);
        tables.money.insert((1, -1), i32::MAX);
    })
    .await;
    let mut one = world.log_in(1).await;
    let failed = told(4, "economy ledger failed");
    let give = json!({"user_id": 1, "credits": 1});
    assert_eq!(world.order("givecredits", give).await, failed, "too much");
    assert!(!one.so_far().await.contains(&CREDITS));
    world.change(|tables| tables.is_down = true);
    let give = json!({"user_id": 1, "points": 8, "type": 5});
    assert_eq!(world.order("givepoints", give).await, failed, "no database");
    world.change(|tables| tables.is_down = false);
    let booked = world.change(|tables| tables.bookings.len());
    assert_eq!(booked, 0);
}

#[tokio::test]
async fn what_changes_about_somebody_is_seen_at_once() {
    let world = World::with(hotel).await;
    let [mut one, mut two] = together(&world).await;
    let motto = json!({"user_id": 1, "motto": "Hi"});
    assert_eq!(world.order("setmotto", motto).await, told(0, ""));
    let body = two.until(LOOKS).await;
    let mut body = PacketReader::new(&body);
    body.read_i32().unwrap();
    let mut read = || body.read_string().unwrap().into_owned();
    assert_eq!([read(), read(), read()], ["hd-180-1", "M", "Hi"]);

    let change = json!({"user_id": 1, "look": "hd-9", "achievement_score": 7, "old_chat": 1});
    assert_eq!(world.order("updateuser", change).await, told(0, ""));
    assert_eq!(text(&mut one, LOOKS_LIKE).await, "hd-9");
    one.until(PREFERENCES).await;
    let body = two.until(LOOKS).await;
    let mut body = PacketReader::new(&body);
    body.read_i32().unwrap();
    assert_eq!(body.read_string().unwrap(), "hd-9");

    let name = json!({"user_id": 1, "canChange": true});
    let answer = told(0, "Sent successfully.");
    assert_eq!(world.order("changeusername", name).await, answer);
    assert_eq!(text(&mut one, ALERT).await, "Choose a name");
    one.until(USER_DATA).await;
    let respect = json!({"user_id": 1, "respect_received": 2, "daily_respects": 3});
    assert_eq!(world.order("giverespect", respect).await, told(0, ""));
    one.until(USER_DATA).await;
    let book = world.change(|tables| tables.book.clone());
    assert!(book.contains(&"1 respects 0 2 3".to_owned()), "{book:?}");
}

#[tokio::test]
async fn somebody_is_muted_and_may_talk_again() {
    let world = World::with(hotel).await;
    let [mut one, mut two] = together(&world).await;
    let mute = |seconds| json!({"user_id": 1, "duration": seconds});
    assert_eq!(world.order("muteuser", mute(60)).await, told(0, ""));
    assert_eq!(number(&one.until(SILENCED).await), 60);
    crate::people::talk(&mut one, "Can you hear me").await;
    assert_eq!(world.order("muteuser", mute(0)).await, told(0, ""));
    assert_eq!(number(&one.until(SILENCED).await), 3);
    crate::people::talk(&mut one, "And now").await;
    assert_eq!(line(&mut two, TALK).await.0, "And now");
}

#[tokio::test]
async fn people_are_made_to_know_each_other_or_not() {
    let world = World::with(hotel).await;
    let [mut one, mut two] = together(&world).await;
    let _staff = world.log_in(4).await;
    let pair = |user, other| json!({"user_id": user, "target_id": other});
    for (user, other, answer) in [
        (3, 1, told(0, "")),
        (3, 1, told(0, "")),
        (1, 3, told(0, "offline")),
        (1, 9, told(2, "user not found")),
        (1, 1, told(1, "cannot friend self")),
    ] {
        let asked = world.order("friendrequest", pair(user, other)).await;
        assert_eq!(asked, answer);
    }
    assert_eq!(number(&one.until(ASKS).await), 3);
    assert!(!one.so_far().await.contains(&ASKS), "asked only once");

    for (user, other, answer) in [
        (1, 2, told(0, "")),
        (3, 2, told(0, "offline")),
        (1, 4, told(1, "user cannot be ignored")),
        (1, 9, told(2, "user not found")),
    ] {
        let asked = world.order("ignoreuser", pair(user, other)).await;
        assert_eq!(asked, answer);
    }
    crate::people::talk(&mut two, "Hey").await;
    line(&mut two, TALK).await;
    assert!(!one.so_far().await.contains(&TALK));
}

#[tokio::test]
async fn rooms_get_other_owners_and_people_with_rights() {
    let world = World::with(hotel).await;
    let [mut one, mut two] = together(&world).await;
    let of = |user, room| json!({"user_id": user, "room_id": room});
    for (user, room, answer) in [
        (2, 1, told(0, "")),
        (2, 1, told(1, "user already has rights")),
        (1, 1, told(1, "user owns the room")),
        (3, 1, told(0, "offline")),
        (3, 9, told(3, "room not found")),
        (9, 1, told(2, "user not found")),
    ] {
        let asked = world.order("giveroomrights", of(user, room)).await;
        assert_eq!(asked, answer);
    }
    two.until(RIGHTS).await;
    let answer = told(0, "updated room owner");
    assert_eq!(world.order("changeroomowner", of(2, 1)).await, answer);
    one.until(HOTEL_VIEW).await;
    two.until(HOTEL_VIEW).await;
    let owner = world.change(|tables| tables.rooms[&1].owner_id);
    assert_eq!(owner, 2);
    two.go_to(1).await;
}

#[tokio::test]
async fn somebody_is_banned_pardoned_and_reported() {
    let world = World::with(hotel).await;
    let mut one = world.log_in(1).await;
    let mut staff = world.log_in(4).await;
    let call = json!({
        "sender_id": 1, "sender_username": "user-1", "reported_id": 3, "reported_username": "user-3",
        "message": "Look at them",
    });
    assert_eq!(world.order("modticket", call.clone()).await, told(0, ""));
    staff.until(TICKET).await;
    let mut call = call;
    call["reported_room_id"] = json!(9);
    let answer = told(3, "room not found");
    assert_eq!(world.order("modticket", call).await, answer);

    let ban = json!({"user_id": 1, "duration": 60, "reason": " Not\nnice ", "type": "super"});
    assert_eq!(world.order("banuser", ban).await, told(0, ""));
    assert!(one.farewell().await.0.contains(&DISMISSED));
    let pardon = |user| json!({"user_id": user});
    assert_eq!(world.order("unbanuser", pardon(3)).await, told(0, ""));
    let answer = told(1, "no active ban");
    assert_eq!(world.order("unbanuser", pardon(2)).await, answer);
    let written = |tables: &Tables| tables.watch_book.clone();
    world
        .wait_for(|tables| {
            let book = written(tables);
            let is_in = |line: &str| book.iter().any(|entry| entry == line);
            let ban =
                "All-in-1 Manager user.ban: seconds=60 type=ip accounts=2 reason=Not nice ip=rcon";
            is_in(ban) && is_in("All-in-1 Manager user.unban: username=user-3 ip=rcon")
        })
        .await;
}

#[tokio::test]
async fn somebody_gets_another_rank() {
    let world = World::with(hotel).await;
    let mut one = world.log_in(1).await;
    let set = |user, rank| json!({"user_id": user, "rank": rank});
    let answer = told(0, "updated online user");
    assert_eq!(world.order("setrank", set(1, 7)).await, answer);
    one.until(411).await;
    let answer = told(0, "updated offline user");
    assert_eq!(world.order("setrank", set(2, 7)).await, answer);
    for (user, rank, answer) in [
        (2, 6, told(1, "invalid rank")),
        (2, 13, told(1, "rank exceeds rcon ceiling")),
        (9, 7, told(2, "user not found")),
    ] {
        assert_eq!(world.order("setrank", set(user, rank)).await, answer);
    }
    let ranks = world.change(|tables| [tables.ranks_of[&1], tables.ranks_of[&2]]);
    assert_eq!(ranks, [7, 7]);
    let deed = "rcon user.set_rank: fromRankId=1 rankId=7 via=rcon";
    world
        .wait_for(|tables| tables.watch_book.iter().any(|entry| entry == deed))
        .await;
}

#[tokio::test]
async fn a_website_that_asks_too_often_is_told_so() {
    let pace = Pace {
        most: 2,
        every: Duration::from_secs(60),
        patience: Duration::ZERO,
    };
    let rcon = RconCare {
        pace: Some(pace),
        ..RconCare::default()
    };
    let house = House {
        rcon: Box::new(rcon),
        ..World::house()
    };
    let world = World::open(house, hotel).await;
    let mut answers = Vec::new();
    for _ in 0..3 {
        let say = json!({"message": "Hello"});
        answers.push(world.order("hotelalert", say).await);
    }
    assert_eq!(answers, [told(0, ""), told(0, ""), told(1, "rate limited")]);
}

#[tokio::test]
async fn whoever_is_not_listened_to_is_told_nothing() {
    let rcon = RconCare {
        allowed: vec!["10.0.0.1".to_owned()],
        ..RconCare::default()
    };
    let house = House {
        rcon: Box::new(rcon),
        ..World::house()
    };
    let world = World::open(house, hotel).await;
    assert_eq!(world.answer("{}").await, "");
}
