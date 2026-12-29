//! Dancing, waving, and respecting people.

use std::time::Duration;

use polaris_protocol::PacketReader;
use polaris_server::purse::{Currency, Purse};
use polaris_server::respect::Allowance;

use crate::memory::Tables;
use crate::people::{now, rooms, together, with};
use crate::world::{Client, World};

const ACTION: u16 = 1631;
const DANCES: u16 = 2233;
const RESPECTED: u16 = 2815;
const TAGS: u16 = 1255;
const USER_DATA: u16 = 2725;

async fn ask(client: &mut Client, header: u16, numbers: &[i32]) {
    client
        .say(header, |body| {
            for &number in numbers {
                body.write_i32(number);
            }
        })
        .await;
}

fn numbers<const COUNT: usize>(packet: &[u8]) -> [i32; COUNT] {
    let mut body = PacketReader::new(packet);
    [(); COUNT].map(|()| body.read_i32().unwrap())
}

fn hotel(tables: &mut Tables) {
    rooms(tables);
    with(tables, 1, |account| {
        account.respect.for_people = 1;
        account.respect.replenishes_left = 1;
        account.purse = Purse::new([(Currency::DUCKETS, 100)]);
    });
}

#[tokio::test]
async fn only_the_club_dances_and_laughs_as_it_likes() {
    let world = World::with(|tables| {
        hotel(tables);
        with(tables, 2, |account| {
            account.club.is_open = true;
            account.club.until = now() + 1000;
        });
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    for (header, what) in [
        (2080, 3),
        (2080, 5),
        (2080, 1),
        (2456, 3),
        (2456, 8),
        (2456, 1),
    ] {
        ask(&mut one, header, &[what]).await;
    }
    assert_eq!(numbers::<2>(&two.until(DANCES).await), [0, 1]);
    assert_eq!(numbers::<2>(&two.until(ACTION).await), [0, 1]);
    assert_eq!(numbers::<2>(&two.until(DANCES).await), [0, 0]);

    ask(&mut two, 2080, &[3]).await;
    ask(&mut two, 2456, &[3]).await;
    assert_eq!(numbers::<2>(&two.until(DANCES).await), [1, 3]);
    assert_eq!(numbers::<2>(&two.until(ACTION).await), [1, 3]);
}

#[tokio::test]
async fn somebody_respects_people_as_often_as_they_may_and_buys_more() {
    let mut house = World::house();
    house.respect.daily.for_people = 3;
    house.respect.costs = 50;
    let world = World::open(house, hotel).await;
    let [mut one, _two] = together(&world).await;
    let before = world.book(0).await.len();

    ask(&mut one, 2694, &[1]).await;
    one.breathe().await;
    tokio::time::sleep(Duration::from_millis(260)).await;
    ask(&mut one, 2694, &[2]).await;
    assert_eq!(numbers::<2>(&one.until(RESPECTED).await), [2, 1]);
    assert_eq!(numbers::<2>(&one.until(ACTION).await), [0, 7]);

    // They have none left, until they pay for more, which they can once.
    tokio::time::sleep(Duration::from_millis(260)).await;
    ask(&mut one, 2694, &[2]).await;
    ask(&mut one, 3728, &[]).await;
    one.until(USER_DATA).await;
    ask(&mut one, 3728, &[]).await;
    tokio::time::sleep(Duration::from_millis(260)).await;
    ask(&mut one, 2694, &[2]).await;
    assert_eq!(numbers::<2>(&one.until(RESPECTED).await), [2, 2]);
    let book = world.book(before + 1).await;
    let bought = book.iter().filter(|line| line.contains("again"));
    assert_eq!(
        bought.collect::<Vec<_>>(),
        ["1 has 3 respects again for 50"]
    );
}

#[tokio::test]
async fn whoever_wants_to_know_is_told_what_somebody_says_of_themselves() {
    let world = World::with(|tables| {
        hotel(tables);
        with(tables, 2, |account| {
            account.tags = ["number 2", "", "fun"].map(str::to_owned).to_vec();
        });
    })
    .await;
    let [mut one, _two] = together(&world).await;
    ask(&mut one, 17, &[7]).await;
    ask(&mut one, 17, &[1]).await;
    let told = one.until(TAGS).await;
    let mut body = PacketReader::new(&told);
    assert_eq!((body.read_i32().unwrap(), body.read_i32().unwrap()), (1, 3));
    for tag in ["number 2", "", "fun"] {
        assert_eq!(body.read_string().unwrap(), tag);
    }
}

#[tokio::test]
async fn everybody_has_their_respects_again_when_the_day_is_over() {
    let mut house = World::house();
    house.respect.daily = Allowance {
        for_people: 4,
        for_pets: 5,
        replenishes: 6,
    };
    house.respect.every = 60;
    // Long enough for somebody to have come in before the day is over, however busy the machine is.
    let last = now() - 50;
    let world = World::open(house, |tables| {
        hotel(tables);
        tables.refilled = Some(last);
    })
    .await;
    let mut one = world.log_in(1).await;
    let is_over = tokio::time::timeout(Duration::from_secs(40), async {
        while world.change(|tables| tables.refilled == Some(last)) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    });
    is_over.await.expect("the day is over");
    let told = one.until(USER_DATA).await;
    assert_eq!(numbers::<2>(&told[told.len() - 8..]), [6, 4]);
}
