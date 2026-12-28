//! What names are dressed up with, over a connection.

use polaris_protocol::PacketReader;
use polaris_server::House;
use polaris_server::finery::{IconOffer, Offers, Prefix};
use polaris_server::purse::{Currency, MoneyCare, Purse};
use serde_json::json;

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World, number};

const LOOKS: u16 = 3920;
const CREDITS: u16 = 3475;
const POINTS: u16 = 2018;
const NOTICE: u16 = 1992;
const PREFIXES: u16 = 7001;
const RECEIVED: u16 = 7002;
const WORN: u16 = 7003;
const ALL: u16 = 7004;
const NOT_BOUGHT: u16 = 7005;

fn house() -> House {
    House {
        money: MoneyCare {
            shown: ["0", "5"].map(str::to_owned).into(),
            ..MoneyCare::default()
        },
        ..World::house()
    }
}

fn hotel(tables: &mut Tables) {
    rooms(tables);
    tables.ranks_of = (1..=3).map(|user| (user, 1)).collect();
    tables.money.insert((1, -1), 20);
    tables.money.insert((1, 5), 9);
    let vip = Prefix {
        text: "VIP".to_owned(),
        colour: "#FFD700".to_owned(),
        offer: 7,
        points: 3,
        currency: 5,
        ..Prefix::default()
    };
    let one = Prefix {
        text: "One".to_owned(),
        offer: 8,
        points: 0,
        ..vip.clone()
    };
    tables.finery_offers = Offers {
        icons: vec![IconOffer {
            key: "star".to_owned(),
            name: "Star".to_owned(),
            points: 4,
            currency: 5,
        }],
        prefixes: vec![vip, one],
        reserved: vec!["staff".to_owned()],
        ..Offers::default()
    };
    with(tables, 1, |account| {
        account.purse = sample_purse();
        account.rank.id = 7;
        for command in [
            "acc_chat_no_flood",
            "cmd_give_prefix",
            "cmd_list_prefixes",
            "cmd_remove_prefix",
        ] {
            grant(account, command);
        }
    });
}

fn sample_purse() -> Purse {
    Purse::new([(Currency::CREDITS, 20), (Currency::DIAMONDS, 9)])
}

async fn make_up(client: &mut Client, text: &str) {
    client
        .say(7014, |body| {
            for part in [text, "#ff0000", "", "Glow", ""] {
                body.write_string(part).unwrap();
            }
        })
        .await;
}

async fn ask(client: &mut Client, header: u16, what: i32) {
    client.say(header, |body| body.write_i32(what)).await;
}

/// The words of somebody's text and their icon, as others see them.
async fn seen(client: &mut Client) -> (String, String, String) {
    let told = client.until(LOOKS).await;
    let mut body = PacketReader::new(&told);
    body.read_i32().unwrap();
    for _ in 0..3 {
        body.read_string().unwrap();
    }
    for _ in 0..5 {
        body.read_i32().unwrap();
    }
    let mut parts = Vec::new();
    for _ in 0..7 {
        parts.push(body.read_string().unwrap().into_owned());
    }
    let order = parts.pop().unwrap();
    (parts.swap_remove(1), parts.swap_remove(0), order)
}

async fn text(client: &mut Client, header: u16) -> String {
    let told = client.until(header).await;
    PacketReader::new(&told).read_string().unwrap().into_owned()
}

async fn pause() {
    tokio::time::sleep(std::time::Duration::from_millis(1_020)).await;
}

#[tokio::test]
async fn everybody_there_sees_what_somebody_buys_for_their_name() {
    let world = World::open(house(), hotel).await;
    let [mut one, mut two] = together(&world).await;
    make_up(&mut one, " Hero ").await;
    one.until(CREDITS).await;
    let made = number(&one.until(RECEIVED).await);
    assert_eq!(number(&one.until(WORN).await), made);
    one.until(ALL).await;
    let bare = || String::new();
    let usual = || "icon-prefix-name".to_owned();
    assert_eq!(seen(&mut two).await, ("Hero".to_owned(), bare(), usual()));

    pause().await;
    make_up(&mut one, "Staff").await;
    one.until(NOTICE).await;
    assert_eq!(
        text(&mut one, NOT_BOUGHT).await,
        "This prefix contains a blocked word."
    );

    ask(&mut one, 7018, 7).await;
    one.until(POINTS).await;
    let bought = number(&one.until(RECEIVED).await);
    assert_eq!(seen(&mut two).await.0, "VIP");
    pause().await;
    // Once is enough.
    ask(&mut one, 7018, 7).await;
    one.until(ALL).await;

    one.say(7016, |body| body.write_string(" STAR.gif ").unwrap())
        .await;
    one.until(POINTS).await;
    one.until(ALL).await;
    let icon = world.change(|tables| tables.finery[&1].icons[0].id);
    ask(&mut one, 7017, icon).await;
    assert_eq!(seen(&mut two).await.1, "star");
    one.say(7019, |body| body.write_string("name-icon-prefix").unwrap())
        .await;
    assert_eq!(seen(&mut two).await.2, "name-icon-prefix");

    ask(&mut one, 7012, made).await;
    assert_eq!(number(&one.until(WORN).await), made);
    assert_eq!(seen(&mut two).await.0, "Hero");
    ask(&mut one, 7013, made).await;
    assert_eq!(number(&one.until(WORN).await), 0);
    assert_eq!(number(&one.until(PREFIXES).await), 1);
    assert_eq!(seen(&mut two).await.0, "");
    ask(&mut one, 7011, 0).await;
    let left = one.until(PREFIXES).await;
    assert_eq!(left[4..8], bought.to_be_bytes());
    assert_eq!(
        world.change(|tables| (tables.has(1, -1), tables.has(1, 5))),
        (15, 2)
    );
}

#[tokio::test]
async fn staff_and_websites_give_texts_for_names() {
    let world = World::open(house(), hotel).await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut one, ":giveprefix user-2 STAFF #ff0000 * GLOW").await;
    let given = number(&two.until(RECEIVED).await);
    assert_eq!(number(&two.until(PREFIXES).await), 1);
    assert_eq!(
        line(&mut one, WHISPER).await.0,
        "Prefix {STAFF} successfully given to user-2!"
    );
    talk(&mut one, ":listprefixes user-2").await;
    assert_eq!(
        line(&mut one, WHISPER).await.0,
        format!(
            "Prefixes of user-2:\rID: {given} | {{STAFF}} | Color: #ff0000 | Icon: * | Effect: glow\r"
        )
    );
    for (typed, answer) in [
        (
            ":giveprefix user-2 x red",
            "Invalid color format. Use hex format (#FF0000).",
        ),
        (
            ":giveprefix nobody x #ff0000",
            "User not found or not online.",
        ),
        (
            ":giveprefix user-2 x #ff0000 * none",
            "Invalid prefix effect.",
        ),
        (
            ":removeprefix user-2",
            "Usage: :removeprefix <username> <id|all>",
        ),
        (
            ":removeprefix user-2 x",
            "Invalid prefix ID. Must be a number or \"all\".",
        ),
        (":removeprefix user-2 99", "Prefix not found for this user."),
        (
            ":removeprefix user-2 ALL",
            "All prefixes removed from user-2.",
        ),
        (":listprefixes user-2", "user-2 has no prefixes."),
    ] {
        talk(&mut one, typed).await;
        assert_eq!(line(&mut one, WHISPER).await.0, answer);
    }
    assert_eq!(number(&two.until(PREFIXES).await), 0);

    let told = |status: u8, message: &str| (status, message.to_owned());
    let offer = |user: i32, prefix: i32| json!({"user_id": user, "prefix_id": prefix});
    assert_eq!(world.order("giveprefix", offer(2, 8)).await, told(0, ""));
    two.until(RECEIVED).await;
    assert_eq!(number(&two.until(PREFIXES).await), 1);
    assert_eq!(
        world.order("giveprefix", offer(3, 7)).await,
        told(0, "offline")
    );
    for (order, answer) in [
        (offer(2, 8), "prefix already owned"),
        (offer(2, 9), "prefix not available"),
    ] {
        assert_eq!(world.order("giveprefix", order).await, told(1, answer));
    }
    let icon = |key: &str| json!({"user_id": 2, "icon_key": key});
    assert_eq!(
        world.order("givenickicon", icon("Star.GIF")).await,
        told(0, "")
    );
    two.until(ALL).await;
    for (key, answer) in [
        ("star", "nick icon already owned"),
        ("moon", "unknown nick icon"),
        ("a b", "invalid nick icon"),
    ] {
        assert_eq!(
            world.order("givenickicon", icon(key)).await,
            told(1, answer)
        );
    }
}
