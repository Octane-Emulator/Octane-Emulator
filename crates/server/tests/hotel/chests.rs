//! Chests, from putting something in to being told of it.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use polaris_game::Definition;
use polaris_game::furniture::Kind;
use polaris_protocol::{PacketReader, PacketWriter};
use polaris_server::chest::{ChestCare, StoredChest, StoredPiece};
use polaris_server::purse::{Currency, Purse};
use polaris_server::{House, Settings, sample};

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World, number};

/// The chests of user 1 in room 1: one for coins, and one for furniture.
pub(crate) const COINS: i32 = 20;
pub(crate) const FURNITURE: i32 = 21;

const OBJECTION: u16 = 156;
pub(crate) const REMOVED: u16 = 159;
pub(crate) const OUT_OF_DATE: u16 = 3151;
const PIECES: u16 = 9322;
const MOVED: u16 = 9323;
const OPENED: u16 = 9327;
const LOG: u16 = 9328;
const DETAILS: u16 = 9330;
pub(crate) const COUNTER_OPENED: u16 = 9331;
pub(crate) const COUNTER: u16 = 9332;
pub(crate) const COUNTER_CLOSED: u16 = 9333;
pub(crate) const DONE: u16 = 9334;
const UPGRADED: u16 = 9335;
const NOTICE_OF_CHEST: u16 = 9336;
const COINS_IN_IT: u16 = 9337;
const NEWS: u16 = 1753;
pub(crate) const SETTLED: u16 = 9339;
pub(crate) const REFUSED: u16 = 9346;
pub(crate) const CREDITS: u16 = 3475;

/// What everybody may do with a chest that is for everybody.
const FOR_ALL: &str = r#"{"accessOpen":true,"accessDonate":true,"notifyDonation":true,
    "notifyWithdraw":true,"notifyWired":true,"name":"box"}"#;

/// What a chest is set to that only wired may do something with.
const FOR_WIRED: &str = r#"{"wiredEnabled":true,"notifyWired":true,"name":"box"}"#;

pub(crate) fn piece(id: i32, article: i32) -> StoredPiece {
    StoredPiece {
        id,
        batch: 7,
        article,
        state: "0".to_owned(),
        limited: None,
    }
}

pub(crate) fn article(tables: &mut Tables, id: i32, name: &str) {
    let mut article = sample::article(id);
    article.definition = Arc::new(Definition {
        kind: Kind::named(if name.starts_with("wf_") {
            name
        } else {
            "default"
        }),
        name: name.to_owned(),
        allows_walking: true,
        ..(*article.definition).clone()
    });
    tables.catalogue.push(article);
}

/// The usual rooms, with both chests set like this in the first. There are 300 coins in the one, and furniture 31 to 33 in
/// the other. Users 1 and 2 have some to put in, and so many credits.
pub(crate) fn chests(settings: &'static str) -> impl FnOnce(&mut Tables) {
    move |tables| {
        rooms(tables);
        article(tables, 1, "chair");
        article(tables, 2, "CF_50_bar");
        article(tables, 3, "wf_storage_coins1");
        article(tables, 4, "wf_storage_furni1");
        for (id, article, x) in [(COINS, 3, 1), (FURNITURE, 4, 2)] {
            let mut item = sample::stored(id, 1);
            (item.article, item.place.room) = (article, 1);
            (item.place.x, item.place.y) = (x, 1);
            let mut chest = StoredChest {
                settings: settings.to_owned(),
                ..StoredChest::default()
            };
            if id == COINS {
                chest.coins = 300;
            } else {
                chest.furniture = vec![piece(31, 1), piece(32, 1), piece(33, 2)];
            }
            item.chest = Some(chest);
            tables.furniture.insert(id, item);
        }
        for (id, owner, article) in [(1, 1, 1), (2, 1, 2), (11, 2, 1), (12, 2, 2), (13, 2, 1)] {
            let mut item = sample::stored(id, owner);
            item.article = article;
            tables.furniture.insert(id, item);
        }
        for user in 1..=2 {
            tables.money.extend([((user, -1), 100), ((user, 5), 4)]);
            with(tables, user, |account| {
                account.purse = Purse::new([(Currency::CREDITS, 100), (Currency::new(5), 4)]);
            });
        }
    }
}

pub(crate) fn house() -> House {
    House {
        chests: ChestCare {
            needs_trading_owner: false,
            is_for_its_owner: true,
            price: (30, 1),
        },
        ..World::house()
    }
}

/// Asks something of a chest, once it is long enough after the last time.
pub(crate) async fn ask(client: &mut Client, header: u16, numbers: &[i32]) {
    client
        .say(header, |body| {
            for &number in numbers {
                body.write_i32(number);
            }
        })
        .await;
}

pub(crate) async fn offer(client: &mut Client, items: &[i32]) {
    client
        .say(9335, |body| {
            body.write_bool(false);
            body.write_i32(i32::try_from(items.len()).unwrap());
            for &item in items {
                body.write_i32(item);
            }
        })
        .await;
}

pub(crate) async fn agree(client: &mut Client, is_for_good: bool) {
    client.say(9336, |body| body.write_bool(is_for_good)).await;
}

/// Has a client know what they have, without which nothing can be done with it.
pub(crate) async fn look_through(client: &mut Client) {
    client.say(3150, |_| {}).await;
    client.until(994).await;
}

/// Puts these before a chest and has them put in, as far as saying so for the second time.
async fn put_in(client: &mut Client, chest: i32, items: &[i32]) {
    look_through(client).await;
    ask(client, 9324, &[chest]).await;
    client.until(COUNTER_OPENED).await;
    client.until(COUNTER).await;
    offer(client, items).await;
    client.until(COUNTER).await;
    agree(client, false).await;
    client.until(COUNTER).await;
    tokio::time::sleep(Duration::from_millis(2_550)).await;
    agree(client, true).await;
}

/// What the next packet of this kind has at its start.
pub(crate) async fn numbers<const N: usize>(client: &mut Client, header: u16) -> [i32; N] {
    let body = client.until(header).await;
    let mut body = PacketReader::new(&body);
    std::array::from_fn(|_| body.read_i32().unwrap())
}

/// Which chest somebody is told of, why, whom by, how much it is about, and the room it is in.
async fn notice(client: &mut Client) -> (i32, i32, String, i32, i32) {
    read_notice(&client.until(NOTICE_OF_CHEST).await)
}

fn read_notice(body: &[u8]) -> (i32, i32, String, i32, i32) {
    let mut body = PacketReader::new(body);
    let (chest, why) = (body.read_i32().unwrap(), body.read_i32().unwrap());
    assert_eq!(body.read_string().unwrap(), "box");
    let by = body.read_string().unwrap().into_owned();
    (
        chest,
        why,
        by,
        body.read_i32().unwrap(),
        body.read_i32().unwrap(),
    )
}

pub(crate) fn pieces_in(tables: &Tables) -> Vec<i32> {
    let chest = tables.furniture[&FURNITURE].chest.as_ref().unwrap();
    chest.furniture.iter().map(|piece| piece.id).collect()
}

pub(crate) fn coins_in(tables: &Tables) -> i32 {
    tables.furniture[&COINS].chest.as_ref().unwrap().coins
}

#[tokio::test]
async fn what_somebody_gives_to_a_chest_is_in_there() {
    let world = World::open(house(), chests(FOR_ALL)).await;
    let [mut one, mut two] = together(&world).await;
    // The owner looks into it meanwhile.
    ask(&mut one, 9327, &[FURNITURE]).await;
    assert_eq!(numbers(&mut one, PIECES).await, [FURNITURE, 1, 0, 3]);

    put_in(&mut two, FURNITURE, &[11, 13]).await;
    let mut gone = [
        number(&two.until(REMOVED).await),
        number(&two.until(REMOVED).await),
    ];
    gone.sort_unstable();
    assert_eq!(gone, [11, 13]);
    two.until(OUT_OF_DATE).await;
    two.until(DONE).await;
    assert_eq!(number(&two.until(SETTLED).await), 0);

    // Nothing came out, and two came in. That they are told of it may come before or after.
    let mut news = HashMap::new();
    while news.len() < 2 {
        let (header, body) = one.next().await.unwrap();
        if [MOVED, NOTICE_OF_CHEST].contains(&header) {
            news.insert(header, body);
        }
    }
    let mut moved = PacketReader::new(&news[&MOVED]);
    let moved = [(); 4].map(|()| moved.read_i32().unwrap());
    assert_eq!(moved, [FURNITURE, 0, 2, 11]);
    let told = read_notice(&news[&NOTICE_OF_CHEST]);
    assert_eq!(told, (FURNITURE, 1, "user-2".to_owned(), 2, 1));
    world.keeps(pieces_in, vec![31, 32, 33, 11, 13]).await;

    let line = |tables: &Tables| {
        let line = tables.chests.lines.first()?;
        Some((line.chest.get(), line.user, line.amount, line.goods.clone()))
    };
    let goods = Some((FURNITURE, 2, 2, "1001:2".to_owned()));
    world.keeps(line, goods).await;
}

#[tokio::test]
async fn coins_go_in_for_what_they_are_worth_and_come_out_as_credits() {
    let world = World::open(house(), chests(FOR_ALL)).await;
    let [mut one, mut two] = together(&world).await;
    ask(&mut one, 9327, &[COINS]).await;
    assert_eq!(numbers(&mut one, COINS_IN_IT).await, [COINS, 300]);

    look_through(&mut two).await;
    ask(&mut two, 9324, &[COINS]).await;
    two.until(COUNTER).await;
    // A chair is worth nothing to it.
    offer(&mut two, &[13]).await;
    assert_eq!(number(&two.until(9347).await), 0);
    tokio::time::sleep(Duration::from_millis(510)).await;
    put_in(&mut two, COINS, &[12]).await;
    assert_eq!(number(&two.until(SETTLED).await), 0);
    assert_eq!(numbers(&mut one, COINS_IN_IT).await, [COINS, 350]);
    world.keeps(coins_in, 350).await;

    // Whoever may give something may not take it for that.
    ask(&mut two, 9314, &[COINS, 10]).await;
    assert_eq!(number(&two.until(REFUSED).await), 15);
    ask(&mut one, 9314, &[COINS, 340]).await;
    assert_eq!(text(&mut one, CREDITS).await, "440.0");
    assert_eq!(number(&one.until(SETTLED).await), 1);
    // No more comes out than there is.
    tokio::time::sleep(Duration::from_millis(260)).await;
    ask(&mut one, 9314, &[COINS, 340]).await;
    assert_eq!(text(&mut one, CREDITS).await, "450.0");
    world.keeps(coins_in, 0).await;
    world.keeps(|tables| tables.has(1, -1), 450).await;
}

#[tokio::test]
async fn what_the_books_do_not_have_stays_in_the_chest() {
    let world = World::open(house(), chests(FOR_ALL)).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    ask(&mut one, 9327, &[FURNITURE]).await;
    one.until(PIECES).await;
    // Something else has taken one of them.
    world.change(|tables| {
        let chest = tables.furniture.get_mut(&FURNITURE).unwrap().chest.as_mut();
        chest.unwrap().furniture.remove(0);
    });
    ask(&mut one, 9326, &[FURNITURE]).await;
    // They are told that it is all in there still.
    assert_eq!(
        numbers(&mut one, MOVED).await,
        [FURNITURE, 3, 31, 32, 33, 3]
    );
    world.change(|tables| {
        let chest = tables.furniture.get_mut(&FURNITURE).unwrap().chest.as_mut();
        chest.unwrap().furniture.insert(0, piece(31, 1));
    });
    tokio::time::sleep(Duration::from_millis(510)).await;
    ask(&mut one, 9326, &[FURNITURE]).await;
    assert_eq!(
        numbers(&mut one, MOVED).await,
        [FURNITURE, 3, 31, 32, 33, 0]
    );
    let owners = |tables: &Tables| {
        let item = |id| tables.furniture.get(&id).map(|item| item.owner);
        [item(31), item(32), item(33)]
    };
    world.keeps(owners, [Some(1); 3]).await;
}

#[tokio::test]
async fn whoever_leaves_or_calls_it_off_has_everything_again() {
    let world = World::open(house(), chests(FOR_ALL)).await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    look_through(&mut two).await;
    ask(&mut two, 9324, &[FURNITURE]).await;
    two.until(COUNTER).await;
    offer(&mut two, &[11, 12]).await;
    two.until(OUT_OF_DATE).await;
    two.until(COUNTER).await;
    // They mean it before they had time to look.
    agree(&mut two, false).await;
    two.until(COUNTER).await;
    tokio::time::sleep(Duration::from_millis(260)).await;
    agree(&mut two, true).await;
    assert_eq!(number(&two.until(COUNTER_CLOSED).await), 18);
    ask(&mut two, 9337, &[]).await;

    tokio::time::sleep(Duration::from_millis(260)).await;
    ask(&mut two, 9324, &[FURNITURE]).await;
    two.until(COUNTER).await;
    offer(&mut two, &[11]).await;
    two.until(COUNTER).await;
    tokio::time::sleep(Duration::from_millis(260)).await;
    ask(&mut two, 9337, &[]).await;
    assert_eq!(number(&two.until(COUNTER_CLOSED).await), 0);

    ask(&mut two, 9324, &[FURNITURE]).await;
    two.until(COUNTER).await;
    offer(&mut two, &[11]).await;
    two.until(COUNTER).await;
    two.go_to(2).await;
    two.say(3150, |_| {}).await;
    let items = two.until(994).await;
    let mut items = PacketReader::new(&items);
    let has = [(); 3].map(|()| items.read_i32().unwrap());
    assert_eq!(has[2], 3, "they have all three");
    world.keeps(pieces_in, vec![31, 32, 33]).await;
}

#[tokio::test]
async fn nobody_fills_a_chest_from_outside() {
    let world = World::open(house(), chests(FOR_ALL)).await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    look_through(&mut two).await;
    // They leave before the room has answered.
    ask(&mut two, 9324, &[FURNITURE]).await;
    two.say(105, |_| {}).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    offer(&mut two, &[11]).await;
    let heard = two.so_far().await;
    let last = heard.iter().rposition(|told| *told == COUNTER);
    let closed = heard.iter().rposition(|told| *told == COUNTER_CLOSED);
    assert!(last <= closed, "{heard:?}");
    world.keeps(pieces_in, vec![31, 32, 33]).await;
}

#[tokio::test]
async fn a_chest_that_has_been_moved_away_takes_nothing() {
    let world = World::open(house(), |tables| {
        chests(FOR_ALL)(tables);
        let mut room = sample::room(3);
        room.owner_id = 1;
        tables.rooms.insert(3, room);
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    look_through(&mut two).await;
    ask(&mut two, 9324, &[FURNITURE]).await;
    two.until(COUNTER).await;
    offer(&mut two, &[11]).await;
    two.until(COUNTER).await;
    agree(&mut two, false).await;
    two.until(COUNTER).await;

    one.say(3456, |body| {
        body.write_i32(2);
        body.write_i32(FURNITURE);
    })
    .await;
    world.stored(FURNITURE, 0).await;
    one.go_to(3).await;
    let spot = |body: &mut PacketWriter| body.write_string("21 1 2 0").unwrap();
    one.say(1258, spot).await;
    world.stored(FURNITURE, 3).await;
    tokio::time::sleep(Duration::from_millis(2_550)).await;
    agree(&mut two, true).await;
    assert_eq!(number(&two.until(COUNTER_CLOSED).await), 13);
    world.keeps(pieces_in, vec![31, 32, 33]).await;
}

#[tokio::test]
async fn whoever_gives_something_and_is_gone_has_a_name() {
    let world = World::open(house(), chests(FOR_ALL)).await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    put_in(&mut two, FURNITURE, &[11]).await;
    world
        .wait_for(|tables| !tables.furniture.contains_key(&11))
        .await;
    // They are gone, and the hotel closes, before anybody has said that it is in there.
    drop(two);
    let store = world.close().await;
    let tables = store.tables.lock().unwrap();
    assert_eq!(pieces_in(&tables), [31, 32, 33, 11]);
    let lines: Vec<(&str, i32)> = tables
        .chests
        .lines
        .iter()
        .map(|line| (line.name.as_str(), line.amount))
        .collect();
    assert_eq!(lines, [("user-2", 1)]);
    let told: Vec<(i32, &str)> = tables
        .chests
        .notices
        .iter()
        .map(|(owner, notice)| (*owner, notice.by.as_str()))
        .collect();
    assert_eq!(told, [(1, "user-2")]);
}

#[tokio::test]
async fn a_chest_is_made_larger_for_money() {
    let world = World::open(house(), chests("{}")).await;
    let [mut one, mut two] = together(&world).await;
    ask(&mut two, 9317, &[COINS, 1]).await;
    assert_eq!(numbers(&mut two, UPGRADED).await, [COINS, 7]);
    ask(&mut one, 9317, &[COINS, 2]).await;
    assert_eq!(text(&mut one, CREDITS).await, "40.0");
    assert_eq!(numbers(&mut one, UPGRADED).await, [COINS, 0]);
    let level = |tables: &Tables| tables.furniture[&COINS].chest.as_ref().unwrap().level;
    world.keeps(level, 2).await;
    world.keeps(|tables| tables.has(1, 5), 2).await;

    tokio::time::sleep(Duration::from_millis(510)).await;
    ask(&mut one, 9317, &[COINS, 2]).await;
    assert_eq!(
        numbers(&mut one, UPGRADED).await,
        [COINS, 5],
        "too few credits"
    );
    tokio::time::sleep(Duration::from_millis(510)).await;
    ask(&mut one, 9317, &[COINS, 1_000]).await;
    assert_eq!(numbers(&mut one, UPGRADED).await, [COINS, 2]);
    world.keeps(level, 2).await;
}

#[tokio::test]
async fn a_chest_that_is_shut_is_its_owners() {
    let world = World::open(house(), chests(r#"{"accessOpen":false}"#)).await;
    let [mut one, mut two] = together(&world).await;
    ask(&mut two, 99, &[COINS, 0]).await;
    let objection = text(&mut two, OBJECTION).await;
    assert_eq!(objection, "wiredfurni.error.can_not_open_chest");
    ask(&mut two, 9324, &[COINS]).await;
    assert_eq!(number(&two.until(REFUSED).await), 15);
    ask(&mut two, 9326, &[FURNITURE]).await;
    assert_eq!(number(&two.until(REFUSED).await), 15);
    ask(&mut two, 9324, &[99]).await;
    assert_eq!(number(&two.until(REFUSED).await), 12);

    ask(&mut one, 99, &[COINS, 0]).await;
    assert_eq!(number(&one.until(OPENED).await), COINS);
    world.keeps(coins_in, 300).await;
}

/// Lays a box in room 1 beside the chests.
pub(crate) fn lay(tables: &mut Tables, id: i32, behaviour: &str, setup: &str) {
    article(tables, id, behaviour);
    let mut item = sample::stored(id, 1);
    (item.article, item.place.room) = (id, 1);
    setup.clone_into(&mut item.setup);
    (item.place.x, item.place.y) = (2, 2);
    item.place.z = f64::from(id - 50);
    tables.furniture.insert(id, item);
}

#[tokio::test]
async fn wired_gives_people_what_is_in_chests() {
    let gives = |chest: i32, amount: i32| {
        format!(
            r#"{{"chestIds":[{chest}],"amount":{amount},"userSource":0,"furniSource":100,
                "popupText":"well done","showPopupByDefault":true}}"#
        )
    };
    let world = World::open(house(), |tables| {
        chests(FOR_WIRED)(tables);
        lay(tables, 50, "wf_trg_says_something", r#"{"key":"coins"}"#);
        lay(tables, 51, "wf_act_give_currency", &gives(COINS, 120));
        lay(tables, 52, "wf_trg_says_something", r#"{"key":"things"}"#);
        lay(tables, 53, "wf_act_give_furni", &gives(FURNITURE, 2));
        for (id, x) in [(52, 3), (53, 3)] {
            tables.furniture.get_mut(&id).unwrap().place.x = x;
        }
    })
    .await;
    // The owner is not here.
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    talk(&mut two, "coins").await;
    assert_eq!(text(&mut two, CREDITS).await, "220.0");
    let settled = two.until(SETTLED).await;
    let mut settled = PacketReader::new(&settled);
    assert_eq!(settled.read_i32().unwrap(), 2);
    world.keeps(coins_in, 180).await;

    talk(&mut two, "things").await;
    assert_eq!(numbers(&mut two, 2103).await, [1, 1, 2]);
    two.until(SETTLED).await;
    world.keeps(|tables| pieces_in(tables).len(), 1).await;
    let of = |tables: &Tables| {
        let lines = tables.chests.lines.iter();
        let lines = lines.map(|line| (line.amount, line.is_by_wired, line.part_of.is_some()));
        lines.collect::<Vec<_>>()
    };
    world
        .keeps(of, vec![(-120, true, true), (-2, true, true)])
        .await;

    // They hear of it once they are back.
    let mut one = world.let_in(1).await;
    let nobody = String::new();
    let told = notice(&mut one).await;
    assert_eq!(told, (COINS, 4, nobody.clone(), 120, 1));
    let told = notice(&mut one).await;
    assert_eq!(told, (FURNITURE, 4, nobody, 2, 1));
    world.keeps(|tables| tables.chests.notices.len(), 0).await;
}

#[tokio::test]
async fn coins_from_wired_wait_to_be_collected_where_there_is_a_window_for_that() {
    let settings = [("earnings.enabled".to_owned(), "1".to_owned())];
    let house = House {
        earnings: House::new(&Settings::new(settings.into())).earnings,
        ..house()
    };
    let world = World::open(house, |tables| {
        chests(FOR_WIRED)(tables);
        lay(tables, 50, "wf_trg_says_something", r#"{"key":"coins"}"#);
        let gives = format!(
            r#"{{"chestIds":[{COINS}],"amount":120,"userSource":0,"furniSource":100,"earningsCategory":13}}"#
        );
        lay(tables, 51, "wf_act_give_currency", &gives);
    })
    .await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    talk(&mut two, "coins").await;
    assert_eq!(two.until(NEWS).await, [13]);
    two.until(SETTLED).await;
    let waits = world.change(|tables| tables.earnings.wired.clone());
    assert_eq!(waits, [(2, "agency", 120)]);
    assert_eq!(world.change(|tables| tables.money[&(2, -1)]), 100);
}

#[tokio::test]
async fn an_owner_hears_once_that_a_chest_is_empty() {
    let world = World::open(house(), |tables| {
        chests(r#"{"wiredEnabled":true,"notifyEmpty":true,"name":"box"}"#)(tables);
        lay(tables, 50, "wf_trg_says_something", r#"{"key":"coins"}"#);
        lay(
            tables,
            51,
            "wf_slc_users_area",
            r#"{"rootX":0,"rootY":0,"width":20,"height":20}"#,
        );
        let gives = r#"{"chestIds":[20],"amount":150,"userSource":200,"furniSource":100}"#;
        lay(tables, 52, "wf_act_give_currency", gives);
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut two, "coins").await;
    for client in [&mut one, &mut two] {
        assert_eq!(text(client, CREDITS).await, "250.0");
    }
    world.keeps(coins_in, 0).await;
    assert_eq!(notice(&mut one).await, (COINS, 3, String::new(), 0, 1));
    assert!(!one.so_far().await.contains(&NOTICE_OF_CHEST));
}

#[tokio::test]
async fn what_was_done_is_there_to_be_read() {
    let world = World::open(house(), chests("{}")).await;
    let [mut one, mut two] = together(&world).await;
    ask(&mut one, 9314, &[COINS, 5]).await;
    one.until(SETTLED).await;
    ask(&mut one, 9326, &[FURNITURE]).await;
    one.until(SETTLED).await;
    world.keeps(|tables| tables.chests.lines.len(), 2).await;

    // The room is told of, two things, on the first page.
    ask(&mut one, 9328, &[10, 1, 0]).await;
    assert_eq!(numbers(&mut one, LOG).await, [1, 1, 2, 1, 10, 2]);
    ask(&mut one, 9334, &[1]).await;
    assert_eq!(number(&one.until(DETAILS).await), 1);
    // Somebody who can see nothing of the boxes in the room can see nothing of this.
    ask(&mut two, 9328, &[10, 1, 0, COINS]).await;
    ask(&mut two, 9334, &[1]).await;
    let heard = two.so_far().await;
    assert!(!heard.contains(&LOG) && !heard.contains(&DETAILS));
}

#[tokio::test]
async fn a_chest_that_is_picked_up_keeps_what_is_in_it() {
    let world = World::open(house(), chests("{}")).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    one.say(3456, |body| {
        body.write_i32(2);
        body.write_i32(FURNITURE);
    })
    .await;
    world.stored(FURNITURE, 0).await;
    one.say(1258, |body| body.write_string("21 1 2 0").unwrap())
        .await;
    world.stored(FURNITURE, 1).await;
    ask(&mut one, 9327, &[FURNITURE]).await;
    assert_eq!(numbers(&mut one, PIECES).await, [FURNITURE, 1, 0, 3]);
}
