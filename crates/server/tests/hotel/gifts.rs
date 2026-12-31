//! Giving something to somebody, and opening it.

use std::time::Duration;

use octane_game::furniture::{Gift, Kind};
use octane_protocol::PacketReader;
use octane_server::House;
use octane_server::account::Grant;
use octane_server::club::{Plan, Sort as PlanSort};
use octane_server::furniture::{Article, Category, Sort, StoredItem};
use octane_server::purse::{Currency, Purse};
use octane_server::sample;
use octane_server::shop::{Assortment, ShopCare, StoredEdition, StoredOffer, StoredPage, Wrapping};

use crate::achievements::count;
use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World, number};

const UNWRAPPED: u16 = 56;
const ITEM_CHANGED: u16 = 104;
const ITEM_REMOVED: u16 = 159;
const SOLD_OUT: u16 = 377;
const BOUGHT: u16 = 869;
const CLUB: u16 = 954;
const INVENTORY: u16 = 994;
const FAILED: u16 = 1404;
const NOBODY_THERE: u16 = 1517;
const NOTICE: u16 = 1992;
const NEW_THINGS: u16 = 2103;
const CHANGED: u16 = 2275;
const OUT_OF_DATE: u16 = 3151;
const CREDITS: u16 = 3475;
const UNAVAILABLE: u16 = 3770;
const BURSTS: u16 = 3776;
const TOO_POOR: u16 = 3914;

fn called(id: i32, name: &str, kind: &str) -> Article {
    let article = sample::article(id);
    let mut definition = (*article.definition).clone();
    name.clone_into(&mut definition.name);
    definition.kind = Kind::named(kind);
    Article {
        definition: definition.into(),
        category: if kind == "gift" {
            Category::Present
        } else {
            Category::Plain
        },
        ..article
    }
}

fn offer(id: i32, piece: i32) -> StoredOffer {
    StoredOffer {
        id,
        contents: piece.to_string(),
        page: 1,
        name: format!("offer {id}"),
        credits: 3,
        points: 2,
        currency: 5,
        amount: 1,
        ..StoredOffer::default()
    }
}

fn page(id: i32, layout: &str) -> StoredPage {
    StoredPage {
        id,
        parent: -1,
        layout: layout.to_owned(),
        min_rank: 1,
        is_visible: true,
        is_enabled: true,
        ..StoredPage::default()
    }
}

/// A chair, a badge, a piece nobody may give and two boxes. The paper of look 50 costs something.
fn shop(tables: &mut Tables) {
    rooms(tables);
    tables.catalogue = vec![
        called(1, "chair", "default"),
        Article {
            sort: Sort::Badge,
            ..called(2, "ACH_1", "default")
        },
        Article {
            is_giftable: false,
            ..called(3, "mine", "default")
        },
        called(4, "present_wrap*1", "gift"),
        called(5, "present_gen1", "gift"),
    ];
    let offers = vec![
        offer(1, 1),
        offer(2, 2),
        offer(3, 3),
        StoredOffer {
            credits: 99,
            ..offer(4, 1)
        },
        StoredOffer {
            is_for_the_club: true,
            ..offer(5, 1)
        },
        StoredOffer {
            edition: 1,
            ..offer(6, 1)
        },
        StoredOffer {
            amount: 5,
            ..offer(7, 1)
        },
        StoredOffer {
            page: 2,
            ..offer(8, 1)
        },
    ];
    let plan = |id, credits, is_giftable| Plan {
        id,
        name: format!("plan {id}"),
        days: 31,
        credits,
        points: 0,
        currency: 0,
        sort: PlanSort::Club,
        is_a_deal: false,
        is_giftable,
    };
    tables.assortment = Assortment {
        pages: vec![
            page(1, "default_3x3"),
            page(2, "club_gift"),
            page(3, "club_buy"),
            page(4, "loyalty_vip_buy"),
        ],
        offers,
        editions: [(
            6,
            StoredEdition {
                total: 1,
                left: vec![1],
            },
        )]
        .into(),
        plans: vec![plan(1, 20, true), plan(2, 20, false), plan(3, 500, true)],
        wrapping: Wrapping {
            paper: vec![(50, 4), (51, 99)],
            boxes: vec![(60, 5)],
        },
        ..Assortment::default()
    };
    for user in 1..=4 {
        for (currency, much) in [(-1, 100), (5, 50)] {
            tables.money.insert((user, currency), much);
        }
        with(tables, user, |account| {
            account.purse = Purse::new([(Currency::CREDITS, 100), (Currency::new(5), 50)]);
        });
    }
}

fn quick() -> House {
    House {
        shop: ShopCare {
            pause: 0,
            ..ShopCare::default()
        },
        ..World::house()
    }
}

/// Who it is for, what it goes into, its colour and ribbon, and whether it is signed.
type Wrap<'a> = (&'a str, i32, i32, i32, bool);

async fn give(client: &mut Client, page: i32, offer: i32, wrap: Wrap<'_>) {
    // The same is not heard twice within so long.
    tokio::time::sleep(Duration::from_millis(600)).await;
    client
        .say(1411, |body| {
            body.write_i32(page);
            body.write_i32(offer);
            body.write_string("0").unwrap();
            body.write_string(wrap.0).unwrap();
            body.write_string("for\tyou").unwrap();
            for number in [wrap.1, wrap.2, wrap.3] {
                body.write_i32(number);
            }
            body.write_bool(wrap.4);
        })
        .await;
}

async fn unwrap(client: &mut Client, item: i32) {
    client.say(3558, |body| body.write_i32(item)).await;
}

async fn put_down(client: &mut Client, item: i32, x: i32) {
    client
        .say(1258, |body| {
            body.write_string(&format!("{item} {x} 2 0")).unwrap();
        })
        .await;
}

#[tokio::test]
async fn somebody_gives_a_chair_that_another_unwraps() {
    let world = World::open(quick(), |tables| {
        shop(tables);
        count(tables, &["GiftGiver", "GiftReceiver"]);
        tables.rooms.get_mut(&2).unwrap().owner_id = 2;
    })
    .await;
    let two = "user-2";
    let mut giver = world.log_in(1).await;
    let mut owner = world.log_in(2).await;
    giver.so_far().await;
    owner.settle_in(2).await;

    // Nobody but staff leaves out whom it is from.
    give(&mut giver, 1, 1, (two, 50, 3, 10, false)).await;
    assert_eq!(giver.hear(3).await, [CREDITS, CHANGED, BOUGHT]);
    assert_eq!(owner.hear(3).await, [NEW_THINGS, OUT_OF_DATE, NOTICE]);
    world.change(|tables| {
        assert_eq!(
            (tables.has(1, -1), tables.has(1, 5)),
            (95, 48),
            "wrapping costs 2"
        );
    });
    let gift: StoredItem = world.change(|tables| tables.furniture[&2].clone());
    let far = |tables: &Tables| {
        [(1, "GiftGiver"), (2, "GiftReceiver"), (1, "GiftReceiver")]
            .map(|(user, name)| tables.achieved.of(user, name))
    };
    world.keeps(far, [1, 1, 0]).await;
    let card = Gift::read(&gift.state);
    assert_eq!((gift.article, gift.owner, card.look()), (4, 2, 3010));
    assert_eq!(
        (card.message.as_str(), card.sender.0.as_str()),
        ("foryou", "user-1")
    );
    assert_eq!(card.contents, Some(vec![1]));

    put_down(&mut owner, 2, 2).await;
    owner.until(ITEM_REMOVED).await;
    unwrap(&mut owner, 2).await;
    owner.until(BURSTS).await;
    owner.until(OUT_OF_DATE).await;
    let new = owner.until(NEW_THINGS).await;
    let mut new = PacketReader::new(&new);
    let new: Vec<i32> = (0..4).map(|_| new.read_i32().unwrap()).collect();
    assert_eq!(new, [1, 1, 1, -1], "it is known to have come from a gift");
    assert_eq!(number(&owner.until(ITEM_CHANGED).await), -1);
    owner.until(UNWRAPPED).await;
    world.change(|tables| {
        assert!(
            !tables.furniture.contains_key(&2),
            "the box is gone for good"
        );
        assert_eq!(tables.furniture[&1].owner, 2);
    });

    // It goes by the same number until it is put down.
    owner.say(3150, |_| {}).await;
    let list = owner.until(INVENTORY).await;
    let mut list = PacketReader::new(&list);
    let list: Vec<i32> = (0..4).map(|_| list.read_i32().unwrap()).collect();
    assert_eq!(list, [1, 0, 1, -1]);

    put_down(&mut owner, -1, 3).await;

    assert_eq!(number(&owner.until(ITEM_REMOVED).await), -1);
}

#[tokio::test]
async fn what_cannot_be_given_is_not() {
    let world = World::open(quick(), shop).await;
    world.change(|tables| {
        tables.badges.push((2, "ACH_1".to_owned()));
        tables.blocked.push((2, 1));
    });
    let mut one = world.log_in(1).await;
    one.so_far().await;
    let two = "user-2";
    let good = (two, 60, 0, 0, true);
    for (page, offer, wrap, answer) in [
        (1, 1, (good.0, 62, 0, 0, true), (FAILED, 0)),
        (1, 1, (good.0, 60, 7, 0, true), (FAILED, 0)),
        (1, 1, (good.0, 60, 0, 11, true), (FAILED, 0)),
        (9, 1, good, (FAILED, 0)),
        (1, 99, good, (FAILED, 0)),
        (1, 7, good, (FAILED, 0)),
        (1, 2, good, (FAILED, 1)),
        (1, 3, good, (UNAVAILABLE, 0)),
        (2, 8, good, (UNAVAILABLE, 0)),
        (1, 5, good, (UNAVAILABLE, 1)),
        (3, 2, good, (UNAVAILABLE, 0)),
        (3, 9, good, (FAILED, 0)),
    ] {
        give(&mut one, page, offer, wrap).await;
        assert_eq!(
            number(&one.until(answer.0).await),
            answer.1,
            "{page} {offer}"
        );
    }
    give(&mut one, 1, 1, ("nobody", 60, 0, 0, true)).await;
    assert_eq!(one.hear(1).await, [NOBODY_THERE]);
    give(&mut one, 3, 3, good).await;
    assert_eq!(one.hear(1).await, [TOO_POOR]);
    // With paper around it, it is two too much.
    give(&mut one, 1, 4, (good.0, 50, 0, 0, true)).await;
    give(&mut one, 1, 6, good).await;
    give(&mut one, 1, 6, good).await;
    assert_eq!(
        one.hear(5).await,
        [TOO_POOR, CREDITS, CHANGED, BOUGHT, SOLD_OUT]
    );
    // There is no such paper as 51, so it is in a box, for the price of paper.
    give(&mut one, 1, 1, (good.0, 51, 0, 0, true)).await;
    one.until(BOUGHT).await;
    world.change(|tables| {
        assert_eq!(tables.furniture.values().last().unwrap().article, 5);
        assert_eq!(tables.has(1, -1), 92);
    });
}

#[tokio::test]
async fn whoever_has_blocked_somebody_gets_nothing_from_them() {
    let mut house = quick();
    house.trading.minds_blocks = true;
    let world = World::open(house, shop).await;
    world.change(|tables| {
        tables.blocked.push((2, 1));
    });
    let mut one = world.log_in(1).await;
    one.so_far().await;
    give(&mut one, 1, 1, ("user-2", 60, 0, 0, true)).await;
    assert_eq!(one.hear(1).await, [NOBODY_THERE]);
}

#[tokio::test]
async fn time_in_the_club_can_be_given() {
    let world = World::open(quick(), |tables| {
        shop(tables);
        count(tables, &["GiftGiver", "GiftReceiver"]);
    })
    .await;
    let mut giver = world.log_in(1).await;
    let mut other = world.log_in(2).await;
    giver.so_far().await;
    other.so_far().await;

    give(&mut giver, 3, 1, ("user-1", 0, 0, 0, true)).await;
    assert_eq!(giver.hear(1).await, [UNAVAILABLE], "not to themselves");
    give(&mut giver, 3, 1, ("USER-3", 0, 0, 0, true)).await;
    assert_eq!(giver.hear(1).await, [NOBODY_THERE], "they are not here");
    give(&mut giver, 3, 1, ("USER-2", 0, 0, 0, true)).await;
    assert_eq!(giver.hear(2).await, [CREDITS, BOUGHT]);
    other.until(CLUB).await;
    other.until(NOTICE).await;
    world.change(|tables| {
        assert_eq!((tables.has(1, -1), tables.has(2, -1)), (80, 100));
        assert!(tables.memberships[&2].is_open);
        assert!(!tables.memberships.contains_key(&1));
    });
    let far = |tables: &Tables| {
        [(1, "GiftGiver"), (2, "GiftReceiver")].map(|(user, name)| tables.achieved.of(user, name))
    };
    world.keeps(far, [1, 0]).await;
}

#[tokio::test]
async fn what_is_for_those_who_are_nearly_out_is_not_given_away() {
    let world = World::open(quick(), |tables| {
        shop(tables);
        for plan in &mut tables.assortment.plans {
            plan.is_a_deal = true;
        }
    })
    .await;
    let _two = world.log_in(2).await;
    let mut giver = world.log_in(1).await;
    giver.so_far().await;
    give(&mut giver, 3, 1, ("user-2", 0, 0, 0, true)).await;
    assert_eq!(giver.hear(1).await, [FAILED]);
}

#[tokio::test]
async fn time_for_the_loyal_is_not_given_away() {
    let world = World::open(quick(), |tables| {
        shop(tables);
        for plan in &mut tables.assortment.plans {
            (plan.credits, plan.points) = (0, 1);
        }
    })
    .await;
    let mut giver = world.log_in(1).await;
    giver.so_far().await;
    give(&mut giver, 4, 1, ("user-2", 60, 0, 0, true)).await;
    assert_eq!(giver.hear(1).await, [FAILED]);
    world.change(|tables| assert!(tables.memberships.is_empty()));
}

/// What user 1 pays of duckets and of another currency for two gifts, who has this permission.
async fn paid_with(permission: &'static str) -> [i32; 2] {
    let world = World::open(quick(), |tables| {
        shop(tables);
        tables.assortment.offers[1] = StoredOffer {
            currency: 0,
            ..offer(2, 1)
        };
        tables.money.insert((1, 0), 50);
        with(tables, 1, |account| {
            let much = [(-1, 100), (0, 50), (5, 50)];
            account.purse = Purse::new(much.map(|(which, much)| (Currency::new(which), much)));
            let permissions = &mut account.rank.permissions;
            permissions.insert(permission.to_owned(), Grant::Held);
        });
    })
    .await;
    let mut giver = world.log_in(1).await;
    giver.so_far().await;
    for offer in [1, 2] {
        give(&mut giver, 1, offer, ("user-2", 60, 0, 0, true)).await;
        giver.until(BOUGHT).await;
    }
    world.change(|tables| [0, 5].map(|currency| 50 - tables.has(1, currency)))
}

#[tokio::test]
async fn whoever_has_no_end_of_duckets_pays_none_for_a_gift() {
    assert_eq!(paid_with("acc_infinite_pixels").await, [0, 2]);
    assert_eq!(paid_with("acc_infinite_points").await, [2, 0]);
}

#[tokio::test]
async fn money_comes_out_of_a_gift() {
    let world = World::open(quick(), |tables| {
        shop(tables);
        let mut gift = sample::stored(7, 1);
        gift.article = 5;
        "0\t0\t0\t0\tenjoy\t0\t0\t1\tc:-1:25".clone_into(&mut gift.state);
        tables.furniture.insert(7, gift);
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    put_down(&mut one, 7, 2).await;
    one.until(ITEM_REMOVED).await;
    unwrap(&mut one, 7).await;
    // The room takes the box away in its own time.
    one.until(NEW_THINGS).await;
    one.until(CREDITS).await;
    one.until(UNWRAPPED).await;
    world.change(|tables| assert_eq!(tables.has(1, -1), 125));
}
