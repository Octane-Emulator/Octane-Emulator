//! Spinning the wheel of fortune, paying for that, and looking after it.

use std::time::Duration;

use polaris_protocol::PacketReader;
use polaris_server::House;
use polaris_server::purse::{Currency, Purse};
use polaris_server::sample;
use polaris_server::wheel::{Slice, WheelCare};

use crate::memory::Tables;
use crate::people::{grant, rooms, with};
use crate::world::{Client, World, number};

const WHEEL: u16 = 9401;
const STOPPED: u16 = 9402;
const WINNERS: u16 = 9403;
const SLICES: u16 = 9404;
const CREDITS: u16 = 3475;
const CHANGED: u16 = 2275;
const NEW: u16 = 2103;
const OUT_OF_DATE: u16 = 3151;
const BADGE: u16 = 2493;
const BUBBLE: u16 = 1992;
const ALERT: u16 = 3801;

fn slice(kind: &str, value: &str, amount: i32) -> Slice {
    Slice {
        id: 7,
        kind: kind.to_owned(),
        value: value.to_owned(),
        amount,
        currency: 5,
        weight: 1,
        label: format!("{amount} {kind}"),
    }
}

/// A wheel with this alone on it. User 1 looks after it, and user 2 has 120 diamonds.
fn with_slice(slice: Slice) -> impl FnOnce(&mut Tables) {
    move |tables| {
        rooms(tables);
        tables.catalogue = vec![sample::article(4)];
        tables.wheel.slices = vec![slice];
        tables.money.insert((2, 5), 120);
        with(tables, 1, |account| grant(account, "acc_wheeladmin"));
        with(tables, 2, |account| {
            account.purse = Purse::new([(Currency::DIAMONDS, 120)]);
        });
    }
}

async fn ask(client: &mut Client, header: u16) {
    client.say(header, |_| {}).await;
}

/// How often somebody can spin for nothing and otherwise, as they are told next.
async fn balance(client: &mut Client) -> (i32, i32) {
    let told = client.until(WHEEL).await;
    let mut body = PacketReader::new(&told);
    (body.read_i32().unwrap(), body.read_i32().unwrap())
}

#[tokio::test]
async fn somebody_spins_for_what_is_on_the_wheel() {
    let cases = [
        (slice("credits", "", 30), vec![CREDITS]),
        (slice("points", "", 30), vec![CHANGED]),
        (slice("item", "4", 3), vec![NEW, OUT_OF_DATE]),
        (slice("badge", "LUCKY", 1), vec![BADGE, NEW, BUBBLE]),
        (slice("nothing", "", 0), vec![]),
        (slice("item", "5", 1), vec![]),
    ];
    for (slice, given) in cases {
        let kind = slice.kind.clone();
        let world = World::with(with_slice(slice)).await;
        let mut client = world.log_in(2).await;
        ask(&mut client, 9301).await;
        assert_eq!(balance(&mut client).await, (1, 0));
        assert_eq!(number(&client.until(WINNERS).await), 0);
        ask(&mut client, 9302).await;
        assert_eq!(client.before(STOPPED).await, given, "{kind}");
        assert_eq!(balance(&mut client).await, (0, 0));
        let winners = client.until(WINNERS).await;
        let mut body = PacketReader::new(&winners);
        assert_eq!(body.read_i32().unwrap(), 1);
        let name = body.read_string().unwrap().into_owned();
        assert_eq!(name, sample::account(2).name);
    }
}

#[tokio::test]
async fn nobody_spins_more_often_than_they_can() {
    let world = World::with(with_slice(slice("spin", "", 1))).await;
    let mut client = world.log_in(2).await;
    ask(&mut client, 9302).await;
    client.until(STOPPED).await;
    assert_eq!(balance(&mut client).await, (0, 1));
    world.change(|tables| tables.spins.insert(2, (tables.spins[&2].0, 0, 0)));
    tokio::time::sleep(Duration::from_millis(1510)).await;
    ask(&mut client, 9302).await;
    let before = client.before(WHEEL).await;
    assert!(!before.contains(&STOPPED), "{before:?}");
}

#[tokio::test]
async fn somebody_pays_to_spin_once_more() {
    let world = World::with(with_slice(slice("nothing", "", 0))).await;
    let mut client = world.log_in(2).await;
    for (extra, left) in [(1, 70), (2, 20)] {
        ask(&mut client, 9303).await;
        assert_eq!(number(&client.until(CHANGED).await), left);
        assert_eq!(balance(&mut client).await, (1, extra));
        tokio::time::sleep(Duration::from_millis(1010)).await;
    }
    ask(&mut client, 9303).await;
    assert_eq!(client.before(WHEEL).await, Vec::<u16>::new());
    world.change(|tables| assert_eq!((tables.money[&(2, 5)], tables.spins[&2].2), (20, 2)));
}

#[tokio::test]
async fn whoever_has_a_lock_on_their_account_buys_no_spin() {
    let world = World::with(|tables| {
        with_slice(slice("nothing", "", 0))(tables);
        with(tables, 2, |account| account.is_safety_locked = true);
    })
    .await;
    let mut client = world.log_in(2).await;
    ask(&mut client, 9303).await;
    client.until(ALERT).await;
    assert_eq!(balance(&mut client).await, (1, 0));
}

#[tokio::test]
async fn a_wheel_that_is_off_is_only_for_whoever_looks_after_it() {
    let house = House {
        wheel: WheelCare {
            is_on: false,
            ..WheelCare::default()
        },
        ..World::house()
    };
    let world = World::open(house, with_slice(slice("nothing", "", 0))).await;
    let mut client = world.log_in(2).await;
    let mut staff = world.log_in(1).await;
    client.so_far().await;
    for header in [9301, 9302, 9303, 9304] {
        ask(&mut client, header).await;
    }
    assert_eq!(client.so_far().await, Vec::<u16>::new());
    ask(&mut staff, 9304).await;
    assert_eq!(number(&staff.until(SLICES).await), 1);
}

#[tokio::test]
async fn what_is_on_the_wheel_is_changed_by_whoever_looks_after_it() {
    let world = World::with(with_slice(slice("nothing", "", 0))).await;
    let mut client = world.log_in(2).await;
    let mut staff = world.log_in(1).await;
    client.so_far().await;
    let put = |body: &mut polaris_protocol::PacketWriter| {
        body.write_i32(2);
        for (id, kind) in [(0, "credits"), (7, "gold")] {
            body.write_i32(id);
            body.write_string(kind).unwrap();
            body.write_string("").unwrap();
            for number in [5, 0, -3] {
                body.write_i32(number);
            }
            body.write_string("label").unwrap();
        }
    };
    client.say(9305, put).await;
    assert_eq!(client.so_far().await, Vec::<u16>::new());
    staff.say(9305, put).await;
    let told = staff.until(SLICES).await;
    let mut body = PacketReader::new(&told);
    assert_eq!(body.read_i32().unwrap(), 2);
    assert!(body.read_i32().unwrap() > 0, "it has a number of its own");
    assert_eq!(body.read_string().unwrap(), "credits");
    assert_eq!(balance(&mut staff).await, (1, 0));
    world.change(|tables| {
        let kinds: Vec<_> = tables
            .wheel
            .slices
            .iter()
            .map(|s| (&*s.kind, s.weight))
            .collect();
        assert_eq!(kinds, [("credits", 0), ("nothing", 0)]);
    });
    // Nothing on it weighs anything, so it does not turn.
    ask(&mut client, 9302).await;
    assert_eq!(client.before(WHEEL).await, Vec::<u16>::new());
}
