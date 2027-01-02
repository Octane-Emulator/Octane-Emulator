//! Taking another name, over a connection.

use octane_protocol::PacketReader;
use octane_server::House;
use octane_server::naming::NamingCare;
use octane_server::purse::{Currency, Purse};

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World, number};

const CHECKED: u16 = 563;
const RENAMED: u16 = 118;
const SEEN_AS: u16 = 2182;
const USER_DATA: u16 = 2725;
const OFFER: u16 = 10_317;
const SOLD: u16 = 10_319;
const KEPT: u16 = 10_329;

fn hotel(tables: &mut Tables) {
    rooms(tables);
    tables.ranks_of = (1..=3).map(|user| (user, 1)).collect();
    tables.called = vec![(7, "Taken".to_owned())];
    tables.money.insert((1, -1), 20);
    with(tables, 1, |account| {
        account.may_change_name = true;
        account.purse = Purse::new([(Currency::CREDITS, 20)]);
    });
}

async fn ask(client: &mut Client, header: u16, name: &str) {
    client
        .say(header, |body| body.write_string(name).unwrap())
        .await;
}

#[tokio::test]
async fn whoever_may_takes_a_name_that_nobody_has() {
    let world = World::with(hotel).await;
    let [mut one, mut two] = together(&world).await;
    ask(&mut one, 3950, "taken").await;
    let told = one.until(CHECKED).await;
    let mut body = PacketReader::new(&told);
    assert_eq!(
        (
            body.read_i32().unwrap(),
            body.read_string().unwrap().as_ref()
        ),
        (5, "taken")
    );
    assert_eq!(body.read_i32().unwrap(), 4);
    assert!(body.read_string().unwrap().starts_with("taken"));
    // Nobody takes a name that was not looked at first.
    ask(&mut one, 2977, "Grace").await;
    ask(&mut one, 3950, "Grace").await;
    assert_eq!(number(&one.until(CHECKED).await), 0);
    ask(&mut one, 2977, "Grace").await;
    one.until(RENAMED).await;
    let told = two.until(SEEN_AS).await;
    let mut body = PacketReader::new(&told);
    assert_eq!(body.read_i32().unwrap(), 1);
    body.read_i32().unwrap();
    assert_eq!(body.read_string().unwrap(), "Grace");
    one.until(USER_DATA).await;
    world
        .keeps(
            |tables| tables.called.clone(),
            vec![(7, "Taken".to_owned()), (1, "Grace".to_owned())],
        )
        .await;
    // That was once.
    ask(&mut one, 3950, "Another").await;
    assert!(!one.so_far().await.contains(&CHECKED));
    // Whoever looks for them finds them by it.
    world.change(|tables| {
        tables.portraits.push(octane_server::profile::Portrait {
            id: 1,
            ..Default::default()
        });
    });
    ask(&mut two, 2249, "grace").await;
    assert_eq!(number(&two.until(3898).await), 1);
}

#[tokio::test]
async fn another_name_is_paid_for_once() {
    let house = House {
        naming: NamingCare {
            price: Some(15),
            pause: 30,
            kept: 0,
        },
        ..World::house()
    };
    let world = World::open(house, |tables| {
        hotel(tables);
        with(tables, 1, |account| account.may_change_name = false);
    })
    .await;
    let mut one = world.log_in(1).await;
    one.say(10_316, |_| ()).await;
    assert_eq!(one.until(OFFER).await[..], [0, 0, 0, 15, 0, 0, 0, 0, 0]);
    one.say(10_318, |_| ()).await;
    assert_eq!(number(&one.until(SOLD).await), 0);
    one.say(10_318, |_| ()).await;
    assert!(!one.so_far().await.contains(&SOLD));
    world
        .keeps(|tables| tables.money.get(&(1, -1)).copied(), Some(5))
        .await;
}

#[tokio::test]
async fn an_old_name_is_nobody_elses_until_it_is_let_go() {
    let house = House {
        naming: NamingCare {
            price: Some(0),
            pause: 0,
            kept: 1,
        },
        ..World::house()
    };
    let world = World::open(house, |tables| {
        hotel(tables);
        with(tables, 2, |account| account.may_change_name = true);
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    ask(&mut one, 3950, "Grace").await;
    one.until(CHECKED).await;
    ask(&mut one, 2977, "Grace").await;
    one.until(RENAMED).await;
    one.say(10_328, |_| ()).await;
    let told = one.until(KEPT).await;
    let mut body = PacketReader::new(&told);
    assert_eq!(body.read_i32().unwrap(), 1, "how many can be");
    assert_eq!(body.read_i32().unwrap(), 1, "how many are");
    let kept = body.read_i32().unwrap();
    let old = body.read_string().unwrap().into_owned();

    ask(&mut two, 3950, &old).await;
    assert_eq!(number(&two.until(CHECKED).await), 5);
    // Nobody lets go of what is somebody else's.
    two.say(10_330, |body| body.write_i32(kept)).await;
    assert_eq!(two.until(KEPT).await[..], [0, 0, 0, 1, 0, 0, 0, 0]);
    ask(&mut two, 3950, &old).await;
    assert_eq!(number(&two.until(CHECKED).await), 5);
    // There is no place for another.
    one.say(10_318, |_| ()).await;
    assert_eq!(number(&one.until(SOLD).await), 6);

    one.say(10_330, |body| body.write_i32(kept)).await;
    assert_eq!(one.until(KEPT).await[..], [0, 0, 0, 1, 0, 0, 0, 0]);
    ask(&mut two, 3950, &old).await;
    assert_eq!(number(&two.until(CHECKED).await), 0);
}
