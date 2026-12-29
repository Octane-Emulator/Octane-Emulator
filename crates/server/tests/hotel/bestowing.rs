//! What the staff give people by typing it, over a connection.

use std::sync::Arc;

use octane_server::account::{Grant, Rank, Ranks};
use octane_server::sample;
use octane_server::shop::{Assortment, Wrapping};

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World, number};

const REWARDED: u16 = 178;
const BUBBLE: u16 = 1992;
const FX: u16 = 2163;
const BADGE: u16 = 2493;
const NEW: u16 = 2103;
const OUT_OF_DATE: u16 = 3151;
const POPUP: u16 = 3945;
const ALERT: u16 = 3801;
const BADGES: u16 = 717;
const STANDING: u16 = 954;

const BOSS: i32 = 7;

/// The usual rooms, chairs (1) and presents (6), and user 1 may type anything.
fn hotel(tables: &mut Tables) {
    rooms(tables);
    tables.ranks_of = (1..=3).map(|user| (user, 1)).collect();
    tables.ranks_of.insert(1, BOSS);
    tables.catalogue = [(1, "chair"), (6, "present"), (7, "wf_xtra_var_web_api")]
        .map(|(id, name)| {
            let mut article = sample::article(id);
            name.clone_into(&mut Arc::make_mut(&mut article.definition).name);
            article
        })
        .into();
    tables.assortment = Assortment {
        wrapping: Wrapping {
            paper: vec![(50, 1)],
            boxes: vec![(60, 6)],
        },
        ..Assortment::default()
    };
    let rank = |id, name: &str| Rank {
        id,
        name: name.to_owned(),
        ..Rank::default()
    };
    let mut boss = rank(BOSS, "Boss");
    for command in [
        "acc_chat_no_flood",
        "acc_modtool_room_info",
        "cmd_badge",
        "cmd_take_badge",
        "cmd_massbadge",
        "cmd_roombadge",
        "cmd_give_rank",
        "cmd_gift",
        "cmd_massgift",
        "cmd_roomgift",
        "cmd_event",
        "cmd_epic_popup",
        "cmd_happyhour",
        "cmd_roomfx",
        "cmd_filterword",
        "cmd_subscription",
        "cmd_plugins",
    ] {
        boss.permissions.insert(command.to_owned(), Grant::Held);
    }
    with(tables, 1, |account| account.rank = boss.clone());
    tables.ranks = Ranks::new([rank(1, "User"), rank(4, "Helper"), boss], [].into());
}

/// Users 1 and 2 in room 1, where user 1 types these and hears that.
async fn typed(one: &mut Client, exchange: &[(&str, &str)]) {
    for (line, answer) in exchange {
        talk(one, line).await;
        told(one, answer).await;
    }
}

#[tokio::test]
async fn badges_are_given_and_taken() {
    let world = World::with(hotel).await;
    let [mut one, mut two] = together(&world).await;
    typed(
        &mut one,
        &[
            (":badge", "Please specify an user to give a badge to."),
            (
                ":badge user-2",
                "Please specify an badge to give to user-2.",
            ),
            (":badge nobody X", "Target Habbo does not exist."),
            (":badge user-2 VIP", "Given VIP to user-2!"),
            (":badge user-2 VIP", "user-2 already owns VIP"),
            (":givebadge user-3 VIP", "Given VIP to user-3!"),
            (":badge user-3 VIP", "User user-3 already owns VIP."),
            (":takebadge", "No username specified!"),
            (":takebadge user-2", "No badge specified!"),
            (":takebadge user-2 GONE", "user-2 does not have GONE!"),
        ],
    )
    .await;
    two.until(BADGE).await;
    two.until(NEW).await;
    two.until(BUBBLE).await;
    world.change(|tables| tables.badges.push((2, "GONE".to_owned())));
    typed(
        &mut one,
        &[(":takebadge user-2 gone", "Badge has been taken!")],
    )
    .await;
    assert_eq!(number(&two.until(BADGES).await), 0);
    assert!(world.change(|tables| tables.badges.is_empty()));
}

#[tokio::test]
async fn many_get_a_badge_or_a_present_at_once() {
    let world = World::with(hotel).await;
    let [mut one, mut two] = together(&world).await;
    let mut three = world.log_in(3).await;
    let odd = "A badge code is 1 to 32 letters, digits or underscores.";
    let lines = [
        (":massbadge", "No badge specified!"),
        (":roombadge a-b", odd),
        (":massgift x", "Only positive numbers"),
        (":massgift 9", "9 not found!"),
    ];
    typed(&mut one, &lines).await;
    talk(&mut one, ":roombadge ROOM").await;
    two.until(BADGE).await;
    talk(&mut one, ":massbadge ALL").await;
    three.until(BUBBLE).await;
    talk(&mut one, ":roomgift 1 for you").await;
    two.until(OUT_OF_DATE).await;
    assert_eq!(number(&two.until(REWARDED).await), 6);
    talk(&mut one, ":massgift 1").await;
    three.until(OUT_OF_DATE).await;
    three.until(BUBBLE).await;
    let got = |tables: &Tables| {
        let badge = |line: &&String| line.contains("gets ");
        let presents = tables.furniture.values().filter(|it| it.article == 6);
        (tables.book.iter().filter(badge).count(), presents.count())
    };
    world.keeps(got, (5, 5)).await;
}

#[tokio::test]
async fn somebody_gets_a_present_or_money_in_one() {
    let world = World::with(hotel).await;
    let [mut one, mut two] = together(&world).await;
    typed(
        &mut one,
        &[
            (":gift user-2", ":gift <username> <itemid>"),
            (":gift user-2 credits:0", "Only positive numbers"),
            (":gift nobody 1", "nobody not found online."),
            (":gift user-2 1 well done", "Send chair to user-2!"),
            (
                ":gift user-2 points:5:20",
                "Send 20 ActivityPoints_5 to user-2!",
            ),
        ],
    )
    .await;
    two.until(OUT_OF_DATE).await;
    let notice = two.until(BUBBLE).await;
    assert!(String::from_utf8_lossy(&notice).contains("You've received a gift!"));
}

#[tokio::test]
async fn nobody_is_given_the_box_that_lets_programs_in() {
    let world = World::with(hotel).await;
    let [mut one, _two] = together(&world).await;
    for line in [":gift user-2 7", ":massgift 7", ":roomgift 7"] {
        talk(&mut one, line).await;
        let notice = one.until(BUBBLE).await;
        let notice = String::from_utf8_lossy(&notice).into_owned();
        assert!(notice.contains("web_api.error.not_transferable"), "{line}");
    }
    assert!(world.change(|tables| tables.furniture.is_empty()));
}

#[tokio::test]
async fn ranks_are_given_to_those_below() {
    let world = World::with(hotel).await;
    let [mut one, mut two] = together(&world).await;
    let usage = "Usage: :giverank <username> <rank>";
    typed(
        &mut one,
        &[
            (":giverank", &format!("Missing username. {usage}")),
            (":giverank user-2", &format!("Missing rank. {usage}")),
            (
                ":giverank user-2 5",
                "Rank 5 could not be given to user-2 as it does not exist!",
            ),
            (
                ":giverank user-1 user",
                "user-1 has an higher rank than you and thus cannot change it!",
            ),
            (":giverank nobody 4", "nobody is not online!"),
            (
                ":giverank user-2 helper",
                "user-2 has been given the rank Helper",
            ),
        ],
    )
    .await;
    two.until(ALERT).await;
    let rank = |tables: &Tables| tables.ranks_of[&2];
    world.keeps(rank, 4).await;
}

#[tokio::test]
async fn time_in_a_club_is_typed_in_words() {
    let world = World::with(hotel).await;
    let [mut one, mut two] = together(&world).await;
    typed(
        &mut one,
        &[
            (":sub user-2 habbo_club", "Invalid command format"),
            (":sub nobody habbo_club add 1 day", "nobody was not found"),
            (
                ":sub user-2 vip add 1 day",
                "VIP is not a valid subscription type",
            ),
            (
                ":sub user-2 habbo_club keep",
                "Invalid action specified. Must be add, +, remove or -",
            ),
            (
                ":sub user-2 habbo_club + soon",
                "Invalid time span, try: x minutes/days/weeks/months",
            ),
            (
                ":sub user-2 habbo_club -",
                "user-2 does not have the HABBO_CLUB subscription",
            ),
            (
                ":sub user-2 habbo_club add 1 week 2 days",
                "Successfully added 777600 seconds to HABBO_CLUB on user-2",
            ),
            (
                ":sub user-2 habbo_club remove 2 days",
                "Successfully removed 172800 seconds from HABBO_CLUB on user-2",
            ),
            (
                ":sub user-2 habbo_club r",
                "Successfully removed HABBO_CLUB sub from user-2",
            ),
        ],
    )
    .await;
    for _ in 0..3 {
        two.until(STANDING).await;
    }
}

#[tokio::test]
async fn the_staff_call_out_to_the_hotel() {
    let world = World::with(hotel).await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut one, ":event Come  and see").await;
    let event = String::from_utf8_lossy(&two.until(BUBBLE).await).into_owned();
    for part in ["hotel.event", "Come and see", "navigator/goto/1", "user-1"] {
        assert!(event.contains(part), "{event:?} has {part}");
    }
    one.until(WHISPER).await;
    talk(&mut one, ":event OFF").await;
    let over = String::from_utf8_lossy(&two.until(BUBBLE).await).into_owned();
    assert!(over.contains("hotel.event.ended") && !over.contains("linkUrl"));
    one.until(WHISPER).await;

    let lines = [
        (":epic", "Usage: :epicpopup <image> [user]"),
        (":epic ../x", "That is not a usable image name or URL."),
        (":epic x user-9", "user-9 is not online."),
        (":epic x", "Epic popup shown to 2 users."),
        (":roomfx", "Effects: rotate, shake, zoom, disco."),
        (
            ":emustats",
            "Emulator stats are available in the Nitro stats window.",
        ),
    ];
    typed(&mut one, &lines).await;
    let picture = "${image.library.url}notifications/x.png";
    assert_eq!(text(&mut two, POPUP).await, picture);
    talk(&mut one, ":roomfx Zoom").await;
    assert_eq!(number(&two.until(FX).await), 2);
    talk(&mut one, ":happyhour").await;
    assert_eq!(text(&mut two, ALERT).await, "Happy Hour!");
    talk(&mut one, ":plugins").await;
    assert_eq!(text(&mut one, ALERT).await, "Happy Hour!");
    assert_eq!(text(&mut one, ALERT).await, "Plugins (0)\r");
}

#[tokio::test]
async fn the_hotel_learns_not_to_read_a_word() {
    let world = World::with(hotel).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let again = "Failed to add the word to the wordfilter. Possible duplicate?";
    let added = "Wordfilter word pest has been added with replacement";
    typed(
        &mut one,
        &[
            (
                ":filter",
                "Please specify the word to filter, with an optional replacement.",
            ),
            (":filter known", again),
            (":filter pest dear", &format!("{added} dear!")),
            (
                ":filter pest bobba prefix",
                &format!("{added} bobba! [prefix-only]"),
            ),
        ],
    )
    .await;
    let words = |tables: &Tables| tables.watch_book.clone();
    let kept = ["pest is dear, false", "pest is bobba, true"].map(str::to_owned);
    world.keeps(words, kept.to_vec()).await;
}
