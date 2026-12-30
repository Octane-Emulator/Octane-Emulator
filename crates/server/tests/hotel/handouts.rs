//! What boxes give people.

use std::sync::Arc;

use octane_game::Definition;
use octane_game::furniture::Kind;
use octane_protocol::PacketReader;
use octane_server::purse::Purse;
use octane_server::sample;
use octane_server::shop::{Assortment, StoredOffer, StoredPage};
use octane_server::wired::Masks;
use serde_json::json;

use crate::achievements::count;
use crate::memory::Tables;
use crate::people::*;
use crate::wired::set;
use crate::world::{Client, World, number};

pub(crate) const SAYS: i32 = 10;
pub(crate) const GIVES: i32 = 11;
const ASKS: i32 = 12;

const NOT_SET: u16 = 156;
const OUTCOME: u16 = 178;
const ALL_BADGES: u16 = 717;
const WORN: u16 = 1087;
const SET: u16 = 1155;
const NEW_BADGE: u16 = 2493;
const CREDITS: u16 = 3475;
const CHANGED: u16 = 2275;
const NEW_THINGS: u16 = 2103;

/// The usual rooms. On a square of room 1 lie a box that waits for "hi", one like this that is set to this, and, if there
/// is any, a condition.
pub(crate) fn boxes(
    gives: (&'static str, String),
    asks: Option<(&'static str, String)>,
) -> impl FnOnce(&mut Tables) {
    move |tables| {
        rooms(tables);
        tables.catalogue.push(sample::article(7));
        let says = ("wf_trg_says_something", r#"{"key":"hi"}"#.to_owned());
        let boxes = [(SAYS, Some(says)), (GIVES, Some(gives)), (ASKS, asks)];
        for (id, lies) in boxes {
            if let Some((behaviour, setup)) = lies {
                lay(tables, id, behaviour, setup, 2);
            }
        }
    }
}

/// Lays a box in room 1, on this column.
pub(crate) fn lay(tables: &mut Tables, id: i32, behaviour: &str, setup: String, x: i32) {
    let mut article = sample::article(id);
    article.definition = Arc::new(Definition {
        kind: Kind::named(behaviour),
        service: octane_game::furniture::Service::default(),
        height: 0.5,
        allows_walking: true,
        ..(*article.definition).clone()
    });
    tables.catalogue.push(article);
    let mut item = sample::stored(id, 1);
    (item.article, item.setup, item.place.room) = (id, setup, 1);
    (item.place.x, item.place.y) = (x, 2);
    item.place.z = f64::from(id - SAYS) * 0.5;
    tables.furniture.insert(id, item);
}

fn raffle(spacing: i32, limit: i32, is_each_once: bool, prizes: &[(&str, i32)]) -> String {
    let prizes = (1..).zip(prizes).map(|(id, (what, odds))| {
        let badge = !what.contains('#');
        format!(r#"{{"id":{id},"badge":{badge},"data":"{what}","probability":{odds}}}"#)
    });
    let prizes: Vec<String> = prizes.collect();
    format!(
        r#"{{"limit":{limit},"given":0,"reward_time":{spacing},"unique_rewards":{is_each_once},
            "limit_interval":1,"rewards":[{}],"delay":0,"userSource":0}}"#,
        prizes.join(",")
    )
}

/// Says "hi", and what somebody is told of their luck then.
async fn try_luck(client: &mut Client) -> i32 {
    talk(client, "hi").await;
    number(&client.until(OUTCOME).await)
}

#[tokio::test]
async fn everybody_wins_each_prize_once() {
    let prizes = [
        ("credits#50", 0),
        ("furni#7", 0),
        ("ADM", 0),
        ("respect#3", 0),
    ];
    let setup = raffle(9, 0, true, &prizes);
    let world = World::with(boxes(("wf_act_give_reward", setup), None)).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;

    talk(&mut one, "hi").await;
    one.until(CREDITS).await;
    assert_eq!(number(&one.until(OUTCOME).await), 6);
    talk(&mut one, "hi").await;
    one.until(NEW_THINGS).await;
    assert_eq!(number(&one.until(OUTCOME).await), 6);
    talk(&mut one, "hi").await;
    let badge = one.until(NEW_BADGE).await;
    let mut badge = PacketReader::new(&badge);
    badge.read_i32().unwrap();
    assert_eq!(badge.read_string().unwrap(), "ADM");
    assert_eq!(number(&one.until(OUTCOME).await), 7);
    assert_eq!(try_luck(&mut one).await, 6);
    assert_eq!(try_luck(&mut one).await, 5, "they have won everything");

    world.change(|tables| {
        assert_eq!(tables.has(1, -1), 50);
        assert_eq!(tables.badges, [(1, "ADM".to_owned())]);
        assert_eq!(tables.praise, [(1, 3, 0)]);
        let mut furniture = tables.furniture.values();
        assert!(furniture.any(|item| (item.owner, item.article) == (1, 7)));
        let won: Vec<i32> = tables.won.iter().map(|(_, _, claim)| claim.prize).collect();
        assert_eq!(won, [1, 2, 3, 4]);
    });
}

#[tokio::test]
async fn a_website_has_a_box_give_somebody_its_prize_wherever_they_are() {
    let setup = raffle(0, 1, false, &[("credits#50", 100)]);
    let lie = boxes(("wf_act_give_reward", setup), None);
    let world = World::with(|tables| {
        lie(tables);
        tables.ranks_of = (1..=3).map(|user| (user, 1)).collect();
        let nothing = raffle(0, 0, false, &[]);
        lay(tables, ASKS, "wf_act_give_reward", nothing, 3);
        let never = raffle(9, 0, false, &[("credits#50", 0)]);
        lay(tables, 13, "wf_act_give_reward", never, 4);
        // Somebody has this one with them.
        lay(
            tables,
            14,
            "wf_act_give_reward",
            raffle(0, 0, false, &[]),
            5,
        );
        tables.furniture.get_mut(&14).unwrap().place.room = 0;
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    let give = |user: i32, item: i32| {
        let data = json!({"user_id": user, "wired_item_id": item});
        world.order("givewiredreward", data)
    };
    let refused = |why: &str| (1, why.to_owned());
    assert_eq!(give(3, GIVES).await, refused("user is offline"));
    assert_eq!(give(99, GIVES).await, (2, "user not found".to_owned()));
    for other in [SAYS, 14, 99] {
        assert_eq!(
            give(1, other).await,
            refused("wired reward box not found"),
            "{other}"
        );
    }
    let empty = refused("wired reward box has no prizes");
    assert_eq!(give(1, ASKS).await, empty);

    // Nobody is in the room, nor has been.
    assert_eq!(give(1, GIVES).await, (0, String::new()));
    one.until(CREDITS).await;
    assert_eq!(number(&one.until(OUTCOME).await), 6);
    assert_eq!(world.change(|tables| tables.has(1, -1)), 50);
    let none = refused("no reward given");
    assert_eq!(give(2, GIVES).await, none);
    assert_eq!(number(&two.until(OUTCOME).await), 0, "there was only one");
    assert_eq!(give(2, 13).await, none);
    assert_eq!(number(&two.until(OUTCOME).await), 4, "nothing was drawn");
    world
        .wait_for(|tables| tables.furniture[&GIVES].setup.contains("\"given\":1"))
        .await;

    // The same while the room is open.
    one.go_to(1).await;
    assert_eq!(give(1, 13).await, none);
    assert_eq!(number(&one.until(OUTCOME).await), 4);
}

#[tokio::test]
async fn there_is_only_so_much_to_win() {
    let setup = raffle(9, 1, false, &[("points5#4", 100)]);
    let world = World::with(boxes(("wf_act_give_reward", setup), None)).await;
    let mut one = world.log_in(1).await;
    let mut other = world.log_in(2).await;
    one.go_to(1).await;
    other.go_to(1).await;
    assert_eq!(try_luck(&mut one).await, 6);
    assert_eq!(try_luck(&mut other).await, 0);
    world
        .wait_for(|tables| tables.furniture[&GIVES].setup.contains("\"given\":1"))
        .await;
    assert_eq!(world.change(|tables| tables.has(1, 5)), 4);
}

/// Chairs that the shop sells, as offer 3.
fn chairs(tables: &mut Tables) {
    tables.assortment = Assortment {
        pages: vec![StoredPage {
            id: 1,
            parent: -1,
            layout: "default_3x3".to_owned(),
            min_rank: 1,
            is_visible: true,
            is_enabled: true,
            ..StoredPage::default()
        }],
        offers: vec![StoredOffer {
            id: 3,
            contents: "7".to_owned(),
            page: 1,
            name: "chair".to_owned(),
            credits: 3,
            amount: 1,
            finds: -1,
            ..StoredOffer::default()
        }],
        ..Assortment::default()
    };
}

#[tokio::test]
async fn a_prize_can_be_something_out_of_the_shop() {
    let setup = raffle(0, 0, false, &[("cata#3", 100)]);
    let lie = boxes(("wf_act_give_reward", setup.clone()), None);
    let world = World::with(|tables| {
        lie(tables);
        chairs(tables);
        // The other box on the square has the same, and neither keeps the other from giving it.
        lay(tables, ASKS, "wf_act_give_reward", setup, 2);
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    talk(&mut one, "hi").await;
    for _ in 0..2 {
        one.until(NEW_THINGS).await;
        assert_eq!(number(&one.until(OUTCOME).await), 6);
    }
    assert_eq!(try_luck(&mut one).await, 1, "once is enough");
    assert_eq!(number(&one.until(OUTCOME).await), 1);
    world.change(|tables| {
        assert_eq!(tables.orders.len(), 2);
        assert!(tables.orders.iter().all(|order| order.is_free));
    });
}

#[tokio::test]
async fn a_badge_opens_the_way_and_is_taken_away_again() {
    let gives = ("wf_act_remove_badge", r#"{"badge":"ADM"}"#.to_owned());
    let asks = ("wf_cnd_wearing_badge", r#"{"badge":"adm"}"#.to_owned());
    let lie = boxes(gives, Some(asks));
    let world = World::with(|tables| {
        lie(tables);
        tables.badge(1, "ADM");
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    // They do not wear it yet.
    talk(&mut one, "hi").await;
    heard(&mut one).await;
    one.say(644, |body| {
        for slot in 1..=5 {
            body.write_i32(slot);
            body.write_string("ADM").unwrap();
        }
    })
    .await;
    assert_eq!(number(&one.until(WORN).await), 1);
    assert_eq!(world.change(|tables| tables.badges[0].0), 1);
    talk(&mut one, "hi").await;
    assert_eq!(number(&one.until(ALL_BADGES).await), 0);
    let worn = one.until(WORN).await;
    assert_eq!(worn[4..], [0; 4], "and wear none");
    assert_eq!(world.change(|tables| tables.badges[0].0), 0);
}

#[tokio::test]
async fn boxes_give_people_money_and_ask_how_much_they_have() {
    let gives = ("wf_act_give_diamonds", r#"{"amount":7}"#.to_owned());
    let asks = (
        "wf_cnd_not_habbo_has_diamonds",
        r#"{"amount":14,"operator":5}"#.to_owned(),
    );
    let world = World::with(boxes(gives, Some(asks))).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    for has in [7, 14] {
        talk(&mut one, "hi").await;
        assert_eq!(number(&one.until(CHANGED).await), has);
    }
    // They have enough now.
    talk(&mut one, "hi").await;
    heard(&mut one).await;
    one.so_far().await;
    assert_eq!(world.change(|tables| tables.has(1, 5)), 14);
    let why = world.change(|tables| tables.bookings[0].reason.clone());
    assert_eq!(why, "economy.api.currency");
}

#[tokio::test]
async fn a_box_gets_people_nearer_to_the_rare_thing_at_the_front() {
    const BONUS: u16 = 1533;
    let kind = "wf_act_give_hotelview_bonus_rare_points";
    let gives = (kind, r#"{"delay":0,"amount":7,"userSource":0}"#.to_owned());
    let world = World::with(boxes(gives, None)).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    for has in [7, 14] {
        talk(&mut one, "hi").await;
        assert_eq!(number(&one.until(CHANGED).await), has);
        one.until(BONUS).await;
    }
    assert_eq!(world.change(|tables| tables.has(1, 5)), 14);
}

#[tokio::test]
async fn only_some_may_have_boxes_give_people_things() {
    let prizes = [("credits#50", 100)];
    let lie = boxes(("wf_act_give_reward", raffle(0, 0, false, &prizes)), None);
    let world = World::with(|tables| {
        lie(tables);
        with(tables, 1, |account| grant(account, "acc_superwired"));
        tables.standing(1, 2).has_rights = true;
        tables.rooms.get_mut(&1).unwrap().wired = Some(Masks {
            inspect: 2,
            modify: 2,
        });
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    assert_eq!(try_luck(&mut one).await, 6);
    assert_eq!(try_luck(&mut one).await, 1);

    // What could be won before counts for as long as the same can be won.
    set(&mut one, 2281, GIVES, &[0, 0, 0, 1], "1,credits#50,100").await;
    one.until(SET).await;
    assert_eq!(try_luck(&mut one).await, 1);
    set(&mut two, 2281, GIVES, &[0, 0, 0, 1], "1,credits#99,100").await;
    two.until(NOT_SET).await;
    set(&mut one, 2281, GIVES, &[0, 0, 0, 1], "1,credits#51,100").await;
    one.until(SET).await;
    assert_eq!(try_luck(&mut one).await, 6);
    assert_eq!(world.change(|tables| tables.has(1, -1)), 101);
}

#[tokio::test]
async fn a_badge_that_is_taken_and_given_back_is_still_theirs() {
    let badge = || r#"{"badge":"ADM"}"#.to_owned();
    let in_order = ("wf_xtra_execute_in_order", "{}".to_owned());
    let lie = boxes(("wf_act_remove_badge", badge()), Some(in_order));
    let world = World::with(|tables| {
        lie(tables);
        lay(tables, 13, "wf_act_give_badge", badge(), 2);
        tables.badge(1, "ADM");
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    for given in 2..4 {
        talk(&mut one, "hi").await;
        one.until(NEW_BADGE).await;
        let badges = world.change(|tables| tables.badges.clone());
        assert_eq!(badges.len(), given, "it is a new one");
        assert_eq!(badges.last().unwrap(), &(1, "ADM".to_owned()));
    }
}

#[tokio::test]
async fn what_a_box_gives_counts_for_the_next_at_once() {
    // Two stacks give fifty credits to whoever has none.
    let gives = || ("wf_act_give_credits", r#"{"amount":50}"#.to_owned());
    let asks = || {
        let setup = r#"{"score":1,"operator":5}"#.to_owned();
        ("wf_cnd_not_habbo_has_credits", setup)
    };
    let lie = boxes(gives(), Some(asks()));
    let world = World::with(|tables| {
        lie(tables);
        with(tables, 1, |account| account.purse = Purse::default());
        let says = r#"{"key":"hi"}"#.to_owned();
        for (id, (behaviour, setup)) in [
            (20, ("wf_trg_says_something", says)),
            (21, gives()),
            (22, asks()),
        ] {
            lay(tables, id, behaviour, setup, 3);
        }
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    talk(&mut one, "hi").await;
    one.until(CREDITS).await;
    talk(&mut one, "hi").await;
    heard(&mut one).await;
    one.so_far().await;
    assert_eq!(world.change(|tables| tables.has(1, -1)), 50);
}

#[tokio::test]
async fn whatever_boxes_give_is_written_down_before_the_hotel_closes() {
    let gives = ("wf_act_give_respect", r#"{"amount":1}"#.to_owned());
    let world = World::with(boxes(gives, None)).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    for _ in 0..4 {
        talk(&mut one, "hi").await;
        heard(&mut one).await;
    }
    let (memory, _) = tokio::join!(world.close(), one.farewell());
    let tables = memory.tables.lock().unwrap();
    let respect: i32 = tables.praise.iter().map(|(_, respect, _)| respect).sum();
    assert_eq!(respect, 4);
}

#[tokio::test]
async fn respect_that_boxes_give_counts_as_if_people_had_given_it() {
    let gives = ("wf_act_give_respect", r#"{"amount":3}"#.to_owned());
    let world = World::with(|tables| {
        boxes(gives, None)(tables);
        count(tables, &["RespectEarned"]);
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    talk(&mut one, "hi").await;
    world
        .wait_for(|tables| tables.achieved.of(1, "RespectEarned") == 3)
        .await;
}
