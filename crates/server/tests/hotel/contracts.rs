//! People dealing by contracts, from what sets it off to what they have then.

use std::time::Duration;

use polaris_protocol::PacketReader;
use polaris_server::House;
use polaris_server::chest::ChestCare;

use crate::chests::*;
use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World, number};

const MISTAKE: u16 = 9347;
const EDIT: u16 = 9348;
const CONTENTS: u16 = 9349;
const DRAFTED: u16 = 9352;
const WHISPER: u16 = 2704;
const EARNED: u16 = 1992;
const TROUBLES: u16 = 15;

/// Has wired deal with both chests, which tell nobody.
const FOR_DEALS: &str = r#"{"wiredEnabled":true,"name":"box"}"#;

/// So many coins, or pieces of an article, that somebody gives or gets.
fn coins(way: i32, amount: i32) -> String {
    format!(r#"{{"direction":{way},"currencyType":-1,"amount":{amount},"kind":0}}"#)
}

fn things(way: i32, article: i32, amount: i32) -> String {
    format!(
        r#"{{"direction":{way},"currencyType":0,"amount":{amount},"kind":1,"baseItemId":{article},"posterId":""}}"#
    )
}

fn contract(price: &[String], reward: &[String], rest: &str) -> String {
    let (price, reward) = (price.join(","), reward.join(","));
    format!(r#"{{"terms":[],"chestIds":[],"giveRules":[[{price}]],"getRule":[{reward}]{rest}}}"#)
}

/// Two stacks: somebody who says "deal" is to deal by contract 60, and says something once it is done or nothing comes of it.
fn deals(
    settings: &'static str,
    kind: &'static str,
    contract: String,
    how: &'static str,
) -> impl FnOnce(&mut Tables) {
    move |tables| {
        chests(settings)(tables);
        lay(tables, 50, "wf_trg_says_something", r#"{"key":"deal"}"#);
        let begins = format!(
            r#"{{"delay":0,"contractIds":[60],"chestIds":[20,21],"timeoutEnabled":true,"timeoutSeconds":300{how}}}"#
        );
        lay(tables, 51, "wf_act_init_transaction", &begins);
        lay(tables, 60, kind, &contract);
        lay(
            tables,
            52,
            "wf_trg_transaction_complete",
            r#"{"itemIds":[60]}"#,
        );
        lay(tables, 53, "wf_act_show_message", r#"{"message":"done"}"#);
        lay(tables, 54, "wf_trg_transaction_fail", r#"{"itemIds":[60]}"#);
        lay(
            tables,
            55,
            "wf_act_show_message",
            r#"{"message":"nothing"}"#,
        );
        for (id, x) in [(52, 3), (53, 3), (54, 4), (55, 4), (60, 5)] {
            tables.furniture.get_mut(&id).unwrap().place.x = x;
        }
    }
}

/// What a box makes somebody whisper.
async fn whispered(client: &mut Client) -> String {
    let body = client.until(WHISPER).await;
    let mut body = PacketReader::new(&body);
    body.read_i32().unwrap();
    body.read_string().unwrap().into_owned()
}

/// What there is on the counter: how many pieces, whether they can agree, and how many times it is enough.
async fn state(client: &mut Client) -> (i32, bool, i32) {
    let body = client.until(COUNTER).await;
    let mut start = PacketReader::new(&body);
    start.read_i32().unwrap();
    let count = start.read_i32().unwrap();
    let mut end = PacketReader::new(&body[body.len() - 5..]);
    (count, end.read_bool().unwrap(), end.read_i32().unwrap())
}

/// Agrees to what is on the counter, and means it.
async fn settle(client: &mut Client) {
    tokio::time::sleep(Duration::from_millis(260)).await;
    agree(client, false).await;
    state(client).await;
    tokio::time::sleep(Duration::from_millis(2_550)).await;
    agree(client, true).await;
}

/// User 2 in the room with the chests, who knows what they have, and says "deal".
async fn dealer(world: &World) -> Client {
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    look_through(&mut two).await;
    talk(&mut two, "deal").await;
    two
}

fn owners(tables: &Tables, ids: &[i32]) -> Vec<Option<i32>> {
    let owner = |id: &i32| tables.furniture.get(id).map(|item| item.owner);
    ids.iter().map(owner).collect()
}

/// What was written down: how much went in, whether wired gave it, and what was done.
fn log(tables: &Tables) -> Vec<(i32, i32, bool, i32, String)> {
    let lines = tables.chests.lines.iter().map(|line| {
        let deed = line.part_of.clone().unwrap();
        (
            line.chest.get(),
            line.amount,
            line.is_by_wired,
            deed.method,
            deed.about,
        )
    });
    lines.collect()
}

#[tokio::test]
async fn somebody_gives_what_is_asked_for_and_gets_what_is_said() {
    let trade = contract(
        &[things(0, 1, 1), coins(0, 50)],
        &[things(1, 1, 2), coins(1, 30)],
        "",
    );
    let world = World::open(house(), deals(FOR_DEALS, "wf_contract_trade", trade, "")).await;
    let mut two = dealer(&world).await;
    let opened = two.until(COUNTER_OPENED).await;
    assert_eq!(number(&opened), 4, "it is what a contract says");
    assert_eq!(state(&mut two).await, (0, false, 0));

    // They cannot agree to it yet, and that keeps them from nothing.
    agree(&mut two, false).await;
    assert_eq!(state(&mut two).await, (0, false, 0));
    // What is asked for goes on the counter, and nothing else.
    offer(&mut two, &[11, 13]).await;
    assert_eq!(number(&two.until(MISTAKE).await), 5);
    assert_eq!(state(&mut two).await, (1, false, 0));
    tokio::time::sleep(Duration::from_millis(110)).await;
    offer(&mut two, &[12]).await;
    assert_eq!(state(&mut two).await, (2, true, 1));
    settle(&mut two).await;

    assert_eq!(number(&two.until(REMOVED).await), 11);
    assert_eq!(text(&mut two, CREDITS).await, "130.0");
    assert_eq!(numbers(&mut two, 2103).await, [1, 1, 2]);
    two.until(DONE).await;
    assert_eq!(number(&two.until(SETTLED).await), 4);
    assert_eq!(whispered(&mut two).await, "done");

    world.keeps(pieces_in, vec![33, 11]).await;
    world.keeps(coins_in, 320).await;
    let of = |tables: &Tables| owners(tables, &[31, 32, 12, 13]);
    world.keeps(of, vec![Some(2), Some(2), None, Some(2)]).await;
    let about = "60, x1".to_owned();
    let lines = vec![
        (FURNITURE, 1, false, 4, about.clone()),
        (COINS, 50, false, 4, about.clone()),
        (COINS, -30, true, 4, about.clone()),
        (FURNITURE, -2, true, 4, about),
    ];
    world.keeps(log, lines).await;
}

#[tokio::test]
async fn nobody_agrees_to_what_the_chests_do_not_have() {
    let trade = contract(&[things(0, 1, 1)], &[coins(1, 200)], "");
    let how = r#","mode":2,"multiplier":2"#;
    let world = World::open(house(), deals(FOR_DEALS, "wf_contract_trade", trade, how)).await;
    let mut two = dealer(&world).await;
    two.until(COUNTER).await;
    offer(&mut two, &[11]).await;
    assert_eq!(state(&mut two).await, (1, true, 1));
    tokio::time::sleep(Duration::from_millis(110)).await;
    // For two there would have to be 400 coins.
    offer(&mut two, &[13]).await;
    assert_eq!(number(&two.until(MISTAKE).await), 6);
    assert_eq!(state(&mut two).await, (2, false, 2));
    settle(&mut two).await;
    assert_eq!(number(&two.until(COUNTER_CLOSED).await), 0);
    assert_eq!(whispered(&mut two).await, "nothing");
    world.keeps(coins_in, 300).await;
}

#[tokio::test]
async fn somebody_deals_by_one_contract_at_a_time() {
    let price = contract(&[coins(0, 50)], &[], "");
    let world = World::open(house(), |tables| {
        deals(FOR_DEALS, "wf_contract_payment", price, "")(tables);
        lay(tables, 56, "wf_trg_says_something", r#"{"key":"stop"}"#);
        lay(
            tables,
            57,
            "wf_act_cancel_transaction",
            r#"{"delay":0,"matchCriteria":0,"contractIds":[60]}"#,
        );
        lay(tables, 58, "wf_trg_says_something", r#"{"key":"again"}"#);
        lay(
            tables,
            59,
            "wf_act_cancel_transaction",
            r#"{"delay":0,"matchCriteria":1,"contractIds":[]}"#,
        );
        lay(
            tables,
            61,
            "wf_act_init_transaction",
            r#"{"delay":0,"contractIds":[60],"chestIds":[20],"timeoutEnabled":false,"timeoutSeconds":300}"#,
        );
        for (id, x, y) in [(56, 6, 1), (57, 6, 1), (58, 7, 1), (59, 7, 1), (61, 7, 1)] {
            let place = &mut tables.furniture.get_mut(&id).unwrap().place;
            (place.x, place.y) = (x, y);
        }
    })
    .await;
    let mut two = dealer(&world).await;
    two.until(COUNTER).await;
    talk(&mut two, "deal").await;
    assert_eq!(number(&two.until(REFUSED).await), 4);
    assert_eq!(whispered(&mut two).await, "nothing");

    // Another in its place: the client is told so, and not that the first is off.
    offer(&mut two, &[12]).await;
    assert_eq!(state(&mut two).await, (1, true, 1));
    talk(&mut two, "again").await;
    let opened = two.until(COUNTER_OPENED).await;
    assert_eq!(opened[opened.len() - 5..], [1, 0, 0, 0, 0]);
    assert_eq!(state(&mut two).await, (0, false, 0), "they have it back");

    // Too much at once would not be heard.
    tokio::time::sleep(Duration::from_secs(4)).await;
    talk(&mut two, "stop").await;
    assert_eq!(number(&two.until(COUNTER_CLOSED).await), 3);
    assert_eq!(whispered(&mut two).await, "nothing");
    let of = |tables: &Tables| owners(tables, &[12]);
    world.keeps(of, vec![Some(2)]).await;
}

#[tokio::test]
async fn whoever_gives_nothing_gets_it_at_once() {
    let rest = r#","showDialog":true,"rewardText":"well done""#;
    let reward = contract(&[], &[coins(1, 40), things(1, 1, 1)], rest);
    let how = r#","mode":1,"multiplier":2"#;
    let world = World::open(house(), deals(FOR_DEALS, "wf_contract_reward", reward, how)).await;
    let mut two = dealer(&world).await;
    assert_eq!(text(&mut two, CREDITS).await, "180.0");
    assert_eq!(number(&two.until(SETTLED).await), 2);
    assert_eq!(whispered(&mut two).await, "done");
    world.keeps(coins_in, 220).await;
    // There is but one chair left, and half of it is not given.
    world.keeps(pieces_in, vec![33]).await;
    talk(&mut two, "deal").await;
    assert_eq!(number(&two.until(REFUSED).await), 7);
    assert_eq!(whispered(&mut two).await, "nothing");
    let about = "60, x2".to_owned();
    let lines = vec![
        (COINS, -80, true, 3, about.clone()),
        (FURNITURE, -2, true, 3, about),
    ];
    world.keeps(log, lines).await;
}

#[tokio::test]
async fn what_there_is_no_room_for_is_the_owners() {
    const FULL: &str = r#"{"wiredEnabled":true,"name":"box","capacity":-1}"#;
    let donation = contract(&[], &[], r#","paymentMode":0,"receiveText":"give""#);
    let world = World::open(house(), deals(FULL, "wf_contract_payment", donation, "")).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let mut two = dealer(&world).await;
    let opened = two.until(COUNTER_OPENED).await;
    let mut opened = PacketReader::new(&opened);
    assert_eq!(opened.read_i32().unwrap(), 2, "they give what they like");
    assert_eq!(opened.read_string().unwrap(), "give");
    two.until(COUNTER).await;
    offer(&mut two, &[11, 12]).await;
    assert_eq!(state(&mut two).await, (2, true, 1));
    settle(&mut two).await;
    assert_eq!(number(&two.until(SETTLED).await), 3);

    assert_eq!(numbers(&mut one, 2103).await, [1, 1, 1]);
    assert_eq!(text(&mut one, CREDITS).await, "150.0");
    let earned = one.until(EARNED).await;
    let mut earned = PacketReader::new(&earned);
    assert_eq!(earned.read_string().unwrap(), "wired_chests.earnings");
    // What was in there stays.
    world.keeps(coins_in, 300).await;
    world.keeps(pieces_in, vec![31, 32, 33]).await;
    let of = |tables: &Tables| owners(tables, &[11, 12]);
    world.keeps(of, vec![Some(1), None]).await;
    let methods = |tables: &Tables| {
        let log = log(tables).into_iter();
        log.map(|(chest, amount, _, method, _)| (chest, amount, method))
            .collect::<Vec<_>>()
    };
    let lines = vec![
        (FURNITURE, 1, 2),
        (COINS, 50, 2),
        (FURNITURE, -1, 5),
        (COINS, -50, 5),
    ];
    world.keeps(methods, lines).await;
}

#[tokio::test]
async fn nothing_changes_hands_if_the_database_does_not_have_it() {
    let trade = contract(&[things(0, 1, 1)], &[coins(1, 100)], "");
    let world = World::open(house(), deals(FOR_DEALS, "wf_contract_trade", trade, "")).await;
    let mut two = dealer(&world).await;
    two.until(COUNTER).await;
    offer(&mut two, &[11]).await;
    two.until(COUNTER).await;
    world.change(|tables| {
        let chest = tables.furniture.get_mut(&COINS).unwrap().chest.as_mut();
        chest.unwrap().coins = 10;
    });
    settle(&mut two).await;
    assert_eq!(number(&two.until(COUNTER_CLOSED).await), 7);
    assert_eq!(whispered(&mut two).await, "nothing");
    let of = |tables: &Tables| owners(tables, &[11]);
    world.keeps(of, vec![Some(2)]).await;
    world.keeps(coins_in, 10).await;
    world.keeps(|tables| tables.chests.lines.len(), 0).await;
}

#[tokio::test]
async fn owners_have_to_be_allowed_to_trade_where_a_hotel_says_so() {
    let house = House {
        chests: ChestCare {
            needs_trading_owner: true,
            ..house().chests
        },
        ..house()
    };
    let trade = contract(&[things(0, 1, 1)], &[coins(1, 100)], "");
    let world = World::open(house, |tables| {
        deals(FOR_DEALS, "wf_contract_trade", trade, "")(tables);
        tables.chests.kept_from_trading.push(1);
    })
    .await;
    // The owner is not here, so it only comes out in the end.
    let mut two = dealer(&world).await;
    two.until(COUNTER).await;
    offer(&mut two, &[11]).await;
    two.until(COUNTER).await;
    settle(&mut two).await;
    assert_eq!(number(&two.until(COUNTER_CLOSED).await), 9);
    world.keeps(coins_in, 300).await;

    // Whoever builds here can read in the monitor why.
    let mut one = world.log_in(1).await;
    one.settle_in(1).await;
    one.say(1132, |_| {}).await;
    let troubles = one.until(TROUBLES).await;
    let name = b"TRANSACTION_FAILURE";
    let place = troubles.windows(name.len()).position(|part| part == name);
    let rest = &troubles[place.unwrap() + name.len()..];
    let mut rest = PacketReader::new(rest);
    rest.read_string().unwrap();
    assert_eq!(rest.read_i32().unwrap(), 1);
}

#[tokio::test]
async fn whoever_leaves_deals_no_more() {
    let price = contract(&[coins(0, 100)], &[], "");
    let world = World::open(house(), deals(FOR_DEALS, "wf_contract_payment", price, "")).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let mut two = dealer(&world).await;
    two.until(COUNTER).await;
    offer(&mut two, &[12]).await;
    two.until(COUNTER).await;
    two.say(105, |_| {}).await;
    two.until(OUT_OF_DATE).await;
    assert_eq!(number(&two.until(COUNTER_CLOSED).await), 3);
}

#[tokio::test]
async fn an_owner_changes_a_contract_in_the_window_for_it() {
    let price = contract(&[coins(0, 5)], &[], "");
    let world = World::open(house(), deals(FOR_DEALS, "wf_contract_payment", price, "")).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    ask(&mut one, 99, &[60, 0]).await;
    assert_eq!(number(&one.until(EDIT).await), 60);
    ask(&mut one, 9346, &[60]).await;
    let contents = one.until(CONTENTS).await;
    assert_eq!(number(&contents), 60);

    // What it is told is what it sends, with another price.
    let mut sent = contents.clone();
    let place = sent.windows(5).position(|bytes| bytes == [0, 0, 0, 0, 5]);
    sent[place.unwrap() + 4] = 9;
    one.say(9347, |body| body.write_raw(&sent)).await;
    let answer = one.until(DRAFTED).await;
    assert_eq!(answer, [0, 0, 0, 60, 1, 0, 0]);
    let setup = |tables: &Tables| tables.furniture[&60].setup.contains(r#""amount":9"#);
    world.keeps(setup, true).await;

    // Whoever may not set wired does not get that far.
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    ask(&mut two, 9346, &[60]).await;
    two.say(9347, |body| body.write_raw(&sent)).await;
    let heard = two.so_far().await;
    assert!(!heard.contains(&CONTENTS) && !heard.contains(&DRAFTED));
}

#[tokio::test]
async fn what_somebody_has_at_a_fixed_number_of_times_costs_that_much() {
    let trade = contract(&[things(0, 1, 1)], &[coins(1, 10)], "");
    let how = r#","mode":1,"multiplier":2"#;
    let world = World::open(house(), deals(FOR_DEALS, "wf_contract_trade", trade, how)).await;
    let mut two = dealer(&world).await;
    assert_eq!(state(&mut two).await, (0, false, 0));
    offer(&mut two, &[11]).await;
    assert_eq!(state(&mut two).await, (1, false, 1), "it is there once");
    tokio::time::sleep(Duration::from_millis(110)).await;
    offer(&mut two, &[13]).await;
    assert_eq!(state(&mut two).await, (2, true, 2));
    settle(&mut two).await;
    assert_eq!(text(&mut two, CREDITS).await, "120.0");
    assert_eq!(whispered(&mut two).await, "done");
    world
        .keeps(
            |tables| log(tables).first().map(|line| line.4.clone()),
            Some("60, x2".to_owned()),
        )
        .await;
}

#[tokio::test]
async fn another_deal_waits_until_the_last_is_settled() {
    let trade = contract(&[things(0, 1, 1)], &[coins(1, 10)], "");
    let world = World::open(house(), |tables| {
        deals(FOR_DEALS, "wf_contract_trade", trade, "")(tables);
        tables.chests.slow_to_settle = Duration::from_millis(400);
    })
    .await;
    let mut two = dealer(&world).await;
    two.until(COUNTER).await;
    offer(&mut two, &[11]).await;
    two.until(COUNTER).await;
    settle(&mut two).await;
    talk(&mut two, "deal").await;
    // The client gets the end of the one before the beginning of the other.
    let before = two.before(DONE).await;
    assert!(!before.contains(&COUNTER_OPENED), "{before:?}");
    two.until(COUNTER_OPENED).await;
    assert_eq!(state(&mut two).await, (0, false, 0));
    offer(&mut two, &[13]).await;
    assert_eq!(state(&mut two).await, (1, true, 1));
}

#[tokio::test]
async fn nobody_is_told_that_they_got_nothing() {
    let empty = contract(&[], &[], r#","showDialog":true,"rewardText":"well done""#);
    let world = World::open(house(), deals(FOR_DEALS, "wf_contract_reward", empty, "")).await;
    let mut two = dealer(&world).await;
    let heard = two.before(WHISPER).await;
    assert!(!heard.contains(&SETTLED), "{heard:?}");
}

#[tokio::test]
async fn a_chest_takes_what_it_has_room_for() {
    const NEARLY_FULL: &str = r#"{"wiredEnabled":true,"name":"box","capacity":4}"#;
    let donation = contract(&[], &[], r#","paymentMode":0"#);
    let world = World::open(
        house(),
        deals(NEARLY_FULL, "wf_contract_payment", donation, ""),
    )
    .await;
    // The owner is not here.
    let mut two = dealer(&world).await;
    two.until(COUNTER).await;
    offer(&mut two, &[11, 13]).await;
    two.until(COUNTER).await;
    settle(&mut two).await;
    two.until(SETTLED).await;
    world.keeps(pieces_in, vec![31, 32, 33, 11]).await;
    let of = |tables: &Tables| owners(tables, &[11, 13]);
    world.keeps(of, vec![None, Some(1)]).await;
    // Both went in, one after the other, and the last came out for the owner, who has a name.
    let lines = |tables: &Tables| {
        let lines = tables.chests.lines.iter();
        let lines = lines.map(|line| (line.amount, line.name.clone()));
        lines.collect::<Vec<_>>()
    };
    let [one, two] = [1, 2].map(|user| format!("user-{user}"));
    world
        .keeps(lines, vec![(1, two.clone()), (1, two), (-1, one)])
        .await;
}

#[tokio::test]
async fn what_comes_out_of_a_chest_makes_room_in_it() {
    const FULL: &str = r#"{"wiredEnabled":true,"name":"box","capacity":3,"notifyFull":true}"#;
    let trade = contract(&[things(0, 1, 2)], &[things(1, 2, 1)], "");
    let world = World::open(house(), deals(FULL, "wf_contract_trade", trade, "")).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let mut two = dealer(&world).await;
    two.until(COUNTER).await;
    offer(&mut two, &[11, 13]).await;
    two.until(COUNTER).await;
    settle(&mut two).await;
    assert_eq!(number(&two.until(SETTLED).await), 4);
    // One of the two has the place of what came out, and the other is the owner's.
    world.keeps(pieces_in, vec![31, 32, 11]).await;
    let of = |tables: &Tables| owners(tables, &[33, 11, 13]);
    world.keeps(of, vec![Some(2), None, Some(1)]).await;
    let amounts = |tables: &Tables| log(tables).iter().map(|line| line.1).collect::<Vec<_>>();
    world.keeps(amounts, vec![2, -1, -1]).await;
}
