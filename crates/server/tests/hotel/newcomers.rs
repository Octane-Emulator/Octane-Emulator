//! People who are new, over a connection.

use octane_protocol::PacketReader;
use octane_server::House;
use octane_server::bundle::Sold;
use octane_server::newcomer::{NewcomerCare, Starter, StarterGift, Tour};
use octane_server::reception::records::Template;

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World, number};

const LINK: u16 = 2023;
const NOVELTY: u16 = 3738;
const NOT_THROUGH: u16 = 3639;
const GIFTS: u16 = 3575;
const BEGINNING: u16 = 9496;
const HOME: u16 = 2875;
const FORWARD: u16 = 160;
const ADDRESS: u16 = 612;
const ADDRESS_SAID: u16 = 1815;

fn hotel(tables: &mut Tables) {
    rooms(tables);
    tables.ranks_of = (1..=3).map(|user| (user, 1)).collect();
    with(tables, 1, |account| {
        account.tour = Tour::left(false, 10, false);
        account.joined = now();
    });
}

fn generous() -> House {
    House {
        newcomers: NewcomerCare {
            gives_gifts: true,
            ..NewcomerCare::default()
        },
        ..World::house()
    }
}

async fn link(client: &mut Client) -> String {
    text(client, LINK).await
}

#[tokio::test]
async fn the_tour_ends_with_a_gift() {
    let world = World::open(generous(), |tables| {
        hotel(tables);
        tables.newcomers.gifts = ["1", "2"]
            .map(|room| StarterGift {
                what: Starter::Room(room.to_owned()),
                picture: String::new(),
            })
            .into();
        tables.sold = Some(Sold::Done {
            room: 2,
            name: String::new(),
            paid: Vec::new(),
            badges: Vec::new(),
        });
    })
    .await;
    let mut one = world.connect().await;
    one.offer("a-ticket-for-1").await;
    assert_eq!(number(&one.until(NOVELTY).await), 2);
    one.until(NOT_THROUGH).await;
    // Room 1 is theirs.
    one.go_to(1).await;
    assert_eq!(
        link(&mut one).await,
        "helpBubble/add/FRIENDS_BAR_ALL_FRIENDS/"
    );
    world
        .wait_for(|tables| {
            tables
                .newcomers
                .tours
                .get(&1)
                .is_some_and(|tour| tour.unfinished() == 10)
        })
        .await;
    one.say(1299, |_| ()).await;
    assert_eq!(link(&mut one).await, "helpBubble/add/BOTTOM_BAR_NAVIGATOR/");
    one.say(1299, |body| body.write_i32(0)).await;
    let told = one.until(GIFTS).await;
    assert_eq!(told[..16], [0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 3, 0, 0, 0, 2]);
    for place in [2, 1, 0] {
        one.say(1822, |body| {
            for number in [1, 1, 3, place] {
                body.write_i32(number);
            }
        })
        .await;
    }
    assert_eq!(number(&one.until(FORWARD).await), 2);
    assert_eq!(link(&mut one).await, "nux/lobbyoffer/show");
    // That was one gift, and it was the second.
    assert!(!one.so_far().await.contains(&FORWARD));
    let sales = |tables: &Tables| {
        tables
            .sales
            .iter()
            .map(|sale| sale.room)
            .collect::<Vec<_>>()
    };
    world.keeps(sales, vec![2]).await;
}

#[tokio::test]
async fn the_first_gift_that_is_chosen_is_the_one_that_is_given() {
    let world = World::open(generous(), |tables| {
        hotel(tables);
        tables.newcomers.gifts = ["1", "2"]
            .map(|room| StarterGift {
                what: Starter::Room(room.to_owned()),
                picture: String::new(),
            })
            .into();
        tables.sold = Some(Sold::Done {
            room: 1,
            name: String::new(),
            paid: Vec::new(),
            badges: Vec::new(),
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    // Room 1 is open and has things to write down before it can be copied. Room 2 has not.
    one.go_to(1).await;
    for place in [0, 1] {
        one.say(1822, |body| {
            for number in [1, 1, 3, place] {
                body.write_i32(number);
            }
        })
        .await;
    }
    assert_eq!(number(&one.until(FORWARD).await), 1);
    let sales = |tables: &Tables| {
        let sales = tables.sales.iter();
        sales.map(|sale| sale.room).collect::<Vec<_>>()
    };
    world.keeps(sales, vec![1]).await;
}

#[tokio::test]
async fn a_gift_that_cannot_be_made_is_not_the_one_they_had() {
    let world = World::open(generous(), |tables| {
        hotel(tables);
        tables.newcomers.gifts = ["1", "2"]
            .map(|room| StarterGift {
                what: Starter::Room(room.to_owned()),
                picture: String::new(),
            })
            .into();
        tables.sold = Some(Sold::NoRoom);
    })
    .await;
    let mut one = world.log_in(1).await;
    let pick = async |one: &mut Client, place| {
        one.say(1822, |body| {
            for number in [1, 1, 3, place] {
                body.write_i32(number);
            }
        })
        .await;
    };
    let tries = |tables: &Tables| tables.sales.len();
    pick(&mut one, 0).await;
    world.keeps(tries, 1).await;
    let had = |tables: &Tables| tables.newcomers.rewarded.contains(&1);
    world.keeps(had, false).await;
    world.change(|tables| {
        tables.sold = Some(Sold::Done {
            room: 2,
            name: String::new(),
            paid: Vec::new(),
            badges: Vec::new(),
        });
    });
    pick(&mut one, 1).await;
    assert_eq!(number(&one.until(FORWARD).await), 2);
    world.keeps(had, true).await;
}

#[tokio::test]
async fn whoever_has_seen_enough_is_left_alone() {
    let world = World::open(generous(), hotel).await;
    let mut one = world.log_in(1).await;
    one.say(1299, |body| body.write_i32(2)).await;
    world
        .wait_for(|tables| {
            tables
                .newcomers
                .tours
                .get(&1)
                .is_some_and(|tour| tour.is_through())
        })
        .await;
    one.go_to(1).await;
    assert!(!one.so_far().await.contains(&LINK));
}

#[tokio::test]
async fn somebody_is_asked_once_what_they_begin_with() {
    let world = World::with(|tables| {
        hotel(tables);
        with(tables, 1, |account| account.is_new = true);
        tables.reception.templates = vec![Template {
            id: 5,
            title: "Loft".to_owned(),
            description: String::new(),
            thumbnail: String::new(),
        }];
    })
    .await;
    let mut one = world.let_in(1).await;
    let told = one.until(BEGINNING).await;
    let mut body = PacketReader::new(&told);
    assert_eq!([(); 2].map(|()| body.read_i32().unwrap()), [1, 5]);
    one.say(9497, |body| body.write_i32(5)).await;
    assert_eq!(number(&one.until(HOME).await), 2);
    assert_eq!(number(&one.until(FORWARD).await), 2);
}

#[tokio::test]
async fn whoever_has_no_address_can_say_one() {
    let world = World::with(|tables| {
        hotel(tables);
        tables.newcomers.addresses.insert(2, "bo@x.nl".to_owned());
    })
    .await;
    let mut one = world.log_in(1).await;
    one.say(2557, |_| ()).await;
    assert_eq!(one.until(ADDRESS).await[..], [0, 0, 0, 1]);
    one.say(3965, |body| body.write_string("Ada@x.nl").unwrap())
        .await;
    assert_eq!(number(&one.until(ADDRESS_SAID).await), 0);
    assert_eq!(text(&mut one, ADDRESS).await, "ada@x.nl");
    // Bo has one already, and has to come with a password.
    let mut two = world.log_in(2).await;
    two.say(3965, |body| body.write_string("new@x.nl").unwrap())
        .await;
    assert_eq!(text(&mut two, ADDRESS).await, "bo@x.nl");
}
