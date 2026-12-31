//! Money: having it, being given it, and giving it away.

use std::time::Duration;

use octane_game::room::profile::Gender;
use octane_protocol::PacketReader;
use octane_server::House;
use octane_server::account::{Allowance, Rank, Ranks};
use octane_server::furniture::Article;
use octane_server::purse::{Currency, MoneyCare, Payout, Purse, Source};
use octane_server::sample;

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World};

const ALL: u16 = 2018;
const CHANGED: u16 = 2275;
const CREDITS: u16 = 3475;
const OUT_OF_DATE: u16 = 3151;
const REMOVED: u16 = 2703;
const ALERT: u16 = 3801;

/// A hotel that knows of duckets, diamonds and shells.
fn rich() -> House {
    House {
        money: MoneyCare {
            primary: Currency::new(5),
            shown: ["0", "5"].map(str::to_owned).into(),
            names: [("ducket", 0), ("diamond", 5)]
                .map(|(name, number)| (name.to_owned(), number))
                .into(),
            ..MoneyCare::default()
        },
        ..World::house()
    }
}

/// Has somebody start with this much of these, by the number of the currency.
fn has_already(tables: &mut Tables, user: i32, much: &[(i32, i32)]) {
    for &(currency, much) in much {
        tables.money.insert((user, currency), much);
    }
    with(tables, user, |account| {
        let much = much
            .iter()
            .map(|&(currency, much)| (Currency::new(currency), much));
        account.purse = Purse::new(much);
    });
}

/// The usual rooms, and people of whom each has 100 credits, 50 duckets and 5 diamonds. User 1 is of
/// the highest rank and may do anything with money, 3 is of it as well, and everybody may pay.
fn people(tables: &mut Tables) {
    rooms(tables);
    tables.ranks = Ranks::new(
        [1, 7].map(|id| Rank {
            id,
            ..Rank::default()
        }),
        [].into(),
    );
    tables
        .texts
        .insert("seasonal.name.5".to_owned(), "Diamonds".to_owned());
    for user in 1..=4 {
        has_already(tables, user, &[(-1, 100), (0, 50), (5, 5)]);
        with(tables, user, |account| {
            account.gender = Gender::Female;
            grant(account, "cmd_pay");
            grant(account, "acc_chat_no_flood");
            if user % 2 == 1 {
                account.rank.id = 7;
            }
            if user == 1 {
                for kind in ["credits", "duckets", "points", "pixels"] {
                    for crowd in ["", "room", "mass"] {
                        grant(account, &format!("cmd_{crowd}{kind}"));
                    }
                }
                grant(account, "cmd_redeem");
            }
        });
    }
}

async fn numbers(client: &mut Client, header: u16) -> Vec<i32> {
    let body = client.until(header).await;
    let mut body = PacketReader::new(&body);
    std::iter::from_fn(|| body.read_i32().ok()).collect()
}

/// Waits until somebody has this much of something.
async fn has(world: &World, user: i32, currency: i32, much: i32) {
    for _ in 0..500 {
        if world.change(|tables| tables.has(user, currency)) == much {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let has = world.change(|tables| tables.has(user, currency));
    panic!("{user} has {has} of {currency} and not {much}");
}

#[tokio::test]
async fn a_client_is_told_what_somebody_has_when_it_asks() {
    let world = World::open(rich(), people).await;
    let mut client = world.log_in(2).await;
    client.say(273, |_| {}).await;
    assert_eq!(text(&mut client, CREDITS).await, "100.0");
    assert_eq!(numbers(&mut client, ALL).await, [2, 0, 50, 5, 5]);
}

#[tokio::test]
async fn the_staff_give_money_to_one() {
    let world = World::open(rich(), people).await;
    let [mut one, mut two] = together(&world).await;

    talk(&mut one, ":credits user-2 20").await;
    assert_eq!(text(&mut two, CREDITS).await, "120.0");
    told(&mut two, "Whoah! You've received 20 credits!").await;
    told(&mut one, "20 credits send to user-2!").await;

    talk(&mut one, ":duckets USER-2 -10").await;
    assert_eq!(numbers(&mut two, ALL).await, [2, 0, 40, 5, 5]);
    told(&mut two, "Whoah! You've received -10 duckets!").await;
    told(&mut one, "-10 duckets send to USER-2!").await;

    talk(&mut one, ":points user-2 3").await;
    assert_eq!(numbers(&mut two, CHANGED).await, [8, 3, 5]);
    told(&mut two, "Whoah! You've received 3 Diamonds!").await;
    told(&mut one, "3 Diamonds send to user-2!").await;

    // More than they have.
    talk(&mut one, ":credits user-2 -121").await;
    told(&mut one, "The credits of user-2 could not be changed.").await;
    // Numbers of currencies nobody has here, and that of credits, which are no points.
    for number in ["-2", "999", "-1", "gold"] {
        talk(&mut one, &format!(":points user-2 3 {number}")).await;
        told(&mut one, "Invalid points type. Choose from: 0, 5").await;
    }

    let booked = world.change(|tables| tables.bookings.clone());
    let books: Vec<_> = booked
        .iter()
        .map(|b| (b.user, b.by, b.what, b.reason.as_str(), b.amount))
        .collect();
    assert_eq!(
        books,
        [
            (2, Some(1), "credit_grant", "command.cmd_credits", 20),
            (2, Some(1), "currency_debit", "command.cmd_duckets", -10),
            (2, Some(1), "currency_grant", "command.cmd_points", 3),
        ]
    );
}

#[tokio::test]
async fn credits_reach_those_who_are_not_there_as_well() {
    let world = World::open(rich(), people).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;

    talk(&mut one, ":credits user-4 5").await;
    told(&mut one, "5 credits send to user-4!").await;
    has(&world, 4, -1, 105).await;
    let note = world.change(|tables| tables.bookings[0].note.clone());
    assert_eq!(note, "offline");
    talk(&mut one, ":credits nobody x").await;
    told(
        &mut one,
        "Could net send x credits to nobody. nobody does not exist.",
    )
    .await;
    talk(&mut one, ":credits user-4 x").await;
    told(&mut one, "Please use a valid number.").await;
    talk(&mut one, ":duckets user-4 5").await;
    told(&mut one, "User user-4 could not be found.").await;
    talk(&mut one, ":credits user-4 0").await;
    told(&mut one, "Please use a valid number.").await;

    // In front of the hotel there is nobody to whisper to them.
    let mut two = world.log_in(2).await;
    talk(&mut one, ":credits user-2 1").await;
    assert_eq!(
        text(&mut two, ALERT).await,
        "Whoah! You've received 1 credits!"
    );
}

#[tokio::test]
async fn nobody_takes_from_those_above_them() {
    let world = World::open(rich(), |tables| {
        people(tables);
        with(tables, 1, |account| {
            account.rank.id = 3;
            grant(account, "cmd_credits");
            grant(account, "cmd_roomcredits");
        });
        has_already(tables, 1, &[(-1, 9)]);
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let mut three = world.log_in(3).await;
    three.go_to(1).await;

    talk(&mut one, ":credits user-3 -5").await;
    told(
        &mut one,
        "The Habbo you want to ban has a higher rank than you.",
    )
    .await;
    talk(&mut one, ":credits user-1 -5").await;
    told(&mut one, "Whoah! You've received -5 credits!").await;
    talk(&mut one, ":roomcredits -1").await;
    told(&mut one, "-5 credits send to user-1!").await;
    told(&mut one, "Whoah! You've received -1 credits!").await;
    has(&world, 1, -1, 3).await;
    has(&world, 3, -1, 100).await;
    talk(&mut one, ":credits user-3 5").await;
    has(&world, 3, -1, 105).await;
}

#[tokio::test]
async fn the_staff_give_money_to_all_at_once() {
    let world = World::open(rich(), people).await;
    let [mut one, mut two] = together(&world).await;
    let mut three = world.log_in(3).await;

    talk(&mut one, ":roomcredits 7").await;
    told(&mut two, "Whoah! You've received 7 credits!").await;
    talk(&mut one, ":masspoints 2 0").await;
    told(&mut two, "Whoah! You've received 2 !").await;
    assert_eq!(numbers(&mut three, ALL).await, [2, 0, 52, 5, 5]);
    assert_eq!(text(&mut three, ALERT).await, "Whoah! You've received 2 !");
    talk(&mut one, ":massduckets 1").await;
    has(&world, 3, 0, 53).await;
    has(&world, 2, 0, 53).await;
    has(&world, 3, -1, 100).await;

    told(&mut one, "Whoah! You've received 7 credits!").await;
    told(&mut one, "Whoah! You've received 2 !").await;
    told(&mut one, "Whoah! You've received 1 duckets!").await;
    talk(&mut one, ":masspoints 2 9").await;
    told(&mut one, "Invalid points type. Choose from: 0, 5").await;
    talk(&mut one, ":roompoints many").await;
    told(&mut one, "Please use a valid number.").await;
}

#[tokio::test]
async fn people_pay_each_other_what_they_have() {
    let world = World::open(rich(), people).await;
    let [mut one, mut two] = together(&world).await;

    talk(&mut two, ":pay user-1 60 credits").await;
    assert_eq!(text(&mut two, CREDITS).await, "40.0");
    told(&mut two, "You paid user-1 60 credits!").await;
    assert_eq!(text(&mut one, CREDITS).await, "160.0");
    told(&mut one, "user-2 has paid you 60 credits!").await;

    for (typed, answer) in [
        (
            ":pay user-1 41 credit",
            "Cannot pay user-1. You don't have 41 credits!",
        ),
        (":pay user-1 5 gold", "The currency gold does not exist!"),
        (
            ":pay user-1 0 credits",
            "Invalid amount! Please use a positive value.",
        ),
        (":pay user-2 1 credits", "You cannot pay yourself, silly!"),
        (":pay user-9 1 credits", "user-9 is not online."),
        (":pay user-1 1", "Missing arguments for pay command!"),
        (
            ":transfer user-1 5 Ducats",
            "The currency Ducats does not exist!",
        ),
        (":transfer user-1 5 Ducket", "You paid user-1 5 ducket!"),
    ] {
        talk(&mut two, typed).await;
        told(&mut two, answer).await;
    }
    let sides = world.change(|tables| tables.bookings.clone());
    let sides: Vec<_> = sides.iter().map(|b| (b.what, b.note.as_str())).collect();
    assert_eq!(
        sides[..2],
        [("pay_debit", "to=1"), ("pay_credit", "from=2")]
    );
}

/// A piece of furniture called this.
fn called(id: i32, name: &str) -> Article {
    let mut article = sample::article(id);
    let mut definition = (*article.definition).clone();
    name.clone_into(&mut definition.name);
    article.definition = definition.into();
    article
}

/// Somebody has furniture that is worth something, and some that is not.
fn exchangeable(tables: &mut Tables) {
    people(tables);
    let names = [
        "CF_50_bar",
        "PF_20",
        "DF_5_3",
        "CF_10_coin",
        "chair",
        "DF_0_4",
    ];
    for (id, name) in (1..).zip(names) {
        tables.catalogue.push(called(id, name));
        let mut item = sample::stored(id, 1);
        item.article = id;
        tables.furniture.insert(id, item);
    }
}

#[tokio::test]
async fn everything_that_is_worth_something_is_exchanged_at_once() {
    let world = World::open(rich(), exchangeable).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;

    talk(&mut one, ":redeem").await;
    one.until(OUT_OF_DATE).await;
    assert_eq!(text(&mut one, CREDITS).await, "160.0");
    assert_eq!(numbers(&mut one, ALL).await, [2, 0, 70, 5, 8]);
    assert_eq!(numbers(&mut one, CHANGED).await, [8, 3, 5]);
    told(&mut one, "Redeemed: credits: 60, pixels: 20 ,Diamonds: 3").await;
    let left: Vec<i32> = world.change(|tables| tables.furniture.keys().copied().collect());
    assert_eq!(left, [5, 6]);

    talk(&mut one, ":redeem").await;
    told(&mut one, "Redeemed: ").await;
}

#[tokio::test]
async fn what_stands_in_a_room_is_exchanged_by_whoever_has_it() {
    let world = World::open(rich(), |tables| {
        exchangeable(tables);
        for item in tables.furniture.values_mut() {
            (item.place.room, item.place.x, item.place.y) = (1, 2, 1);
        }
    })
    .await;
    let [mut one, mut two] = together(&world).await;

    two.say(3115, |body| body.write_i32(1)).await;
    one.say(3115, |body| body.write_i32(5)).await;
    one.say(3115, |body| body.write_i32(6)).await;
    two.until(REMOVED).await;
    assert_eq!(numbers(&mut one, ALL).await, [2, 0, 54, 5, 5]);
    one.say(3115, |body| body.write_i32(1)).await;
    assert_eq!(text(&mut one, CREDITS).await, "150.0");
    // Once is all it can be.
    one.say(3115, |body| body.write_i32(1)).await;
    assert!(!one.so_far().await.contains(&CREDITS));
    let left: Vec<i32> = world.change(|tables| tables.furniture.keys().copied().collect());
    assert_eq!(left, [2, 3, 4, 5]);
}

#[tokio::test]
async fn what_is_not_paid_for_comes_back() {
    let world = World::open(rich(), |tables| {
        exchangeable(tables);
        tables.furniture.get_mut(&1).unwrap().place.room = 1;
        tables.money.insert((1, -1), i32::MAX);
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    one.say(3115, |body| body.write_i32(1)).await;
    one.until(REMOVED).await;
    one.until(OUT_OF_DATE).await;
    assert_eq!(world.stored(1, 0).await.owner, 1);
}

#[tokio::test]
async fn those_who_are_there_are_paid_every_so_often() {
    let mut house = rich();
    let payout = |source, currency, front, idle| Payout {
        source,
        currency: Currency::new(currency),
        every: Duration::from_millis(300),
        passes_over_the_front: front,
        passes_over_the_idle: idle,
        in_club: 2.0,
    };
    house.money.payouts = vec![
        payout(Source::Credits, -1, false, true),
        payout(Source::Points, 5, true, false),
    ];
    let world = World::open(house, |tables| {
        people(tables);
        for user in [2, 3] {
            let account = tables.tickets.get_mut(&format!("a-ticket-for-{user}"));
            let account = account.unwrap();
            account.rank.allowance = Allowance {
                credits: 1,
                points: 10,
                ..Allowance::default()
            };
            if user == 3 {
                account.club.until = i64::MAX;
            }
        }
    })
    .await;
    let mut two = world.log_in(2).await;
    let mut three = world.log_in(3).await;
    three.go_to(1).await;
    talk(&mut three, ":afk").await;

    // Outside, somebody gets the credits and not the points.
    two.until(CREDITS).await;
    two.until(CREDITS).await;
    assert!(!two.so_far().await.contains(&CHANGED));
    // Asleep in a room it is the other way round, and in the club it is twice as much.
    assert_eq!(numbers(&mut three, CHANGED).await[1..], [20, 5]);
    let before = world.change(|tables| tables.has(3, -1));
    numbers(&mut three, CHANGED).await;
    numbers(&mut three, CHANGED).await;
    assert_eq!(world.change(|tables| tables.has(3, -1)), before);
    talk(&mut three, "awake again").await;
    three.until(CREDITS).await;
}
