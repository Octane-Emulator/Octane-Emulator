//! What people have on loan from the builders' club, and what becomes of their rooms for it.

use polaris_game::furniture::Mount;
use polaris_protocol::PacketReader;
use polaris_server::club::Membership;
use polaris_server::guild::{Guild, Tie};
use polaris_server::lending::Allotment;
use polaris_server::purse::{Currency, Purse};
use polaris_server::room::Access;
use polaris_server::sample;
use polaris_server::shop::{Assortment, StoredOffer, StoredPage};

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World, number};

const HOTEL: u16 = 122;
const BOUGHT: u16 = 869;
const STANDING: u16 = 1452;
const OBJECTION: u16 = 1992;
const WARNING: u16 = 2075;
const PLACED: u16 = 3828;
const PUT_DOWN: u16 = 1534;
const TAKEN_UP: u16 = 2703;
const ALERT: u16 = 5100;

const DAY: i64 = 86_400;
const FIRST_ON_LOAN: i32 = 2_147_418_112;

fn member(left: i64) -> Membership {
    let now = now();
    Membership {
        first: Some(now - DAY),
        since: now - DAY,
        until: now + left,
        before: 0,
        is_open: true,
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

/// Room 1 is of user 1 and room 2 of user 9. The club lends chair 1, as offer 5.
fn shop(tables: &mut Tables) {
    rooms(tables);
    let mut poster = sample::article(2);
    std::sync::Arc::make_mut(&mut poster.definition).mount = Mount::Wall;
    tables.catalogue = vec![sample::article(1), poster];
    let offer = |id: i32, contents: &str, amount| StoredOffer {
        id,
        contents: contents.to_owned(),
        page: 1,
        name: format!("offer {id}"),
        amount,
        details: "3".to_owned(),
        ..StoredOffer::default()
    };
    tables.assortment = Assortment {
        builders_pages: vec![page(1, "default_3x3")],
        builders_offers: vec![offer(5, "1", 1), offer(6, "2", 1), offer(7, "1", 2)],
        ..Assortment::default()
    };
}

async fn borrow(client: &mut Client, offer: i32, (x, y, turned): (i32, i32, i32), is_sure: bool) {
    client
        .say(1051, |body| {
            body.write_i32(1);
            body.write_i32(offer);
            body.write_string("").unwrap();
            for number in [x, y, turned] {
                body.write_i32(number);
            }
            body.write_bool(is_sure);
        })
        .await;
}

/// What somebody hears of why they may not: the text of the bubble.
async fn why_not(client: &mut Client) -> String {
    let told = client.until(OBJECTION).await;
    let mut body = PacketReader::new(&told);
    assert_eq!(body.read_string().unwrap(), "furni_placement_error");
    assert_eq!(body.read_i32().unwrap(), 1);
    assert_eq!(body.read_string().unwrap(), "message");
    body.read_string().unwrap().into_owned()
}

/// The name of the next bubble.
async fn bubble(client: &mut Client) -> String {
    let told = client.until(OBJECTION).await;
    let mut body = PacketReader::new(&told);
    body.read_string().unwrap().into_owned()
}

/// What somebody may have on loan, whether visitors keep them from it, and whether they may have it here.
async fn standing(client: &mut Client) -> (i32, bool, bool) {
    let told = client.until(STANDING).await;
    let mut body = PacketReader::new(&told);
    let left = body.read_i32().unwrap();
    let most = body.read_i32().unwrap();
    assert_eq!(body.read_i32().unwrap(), most);
    assert_eq!(body.read_i32().unwrap(), left);
    (most, body.read_bool().unwrap(), body.read_bool().unwrap())
}

/// Waits until somebody is told that they stand like this.
async fn stands(client: &mut Client, expected: (i32, bool, bool)) {
    while standing(client).await != expected {}
}

/// Somebody is in the club for so much longer, and may have more than others.
fn builds(tables: &mut Tables, user: i32, club: Membership, allotment: Allotment) {
    with(tables, user, |account| {
        (account.builders, account.allotment) = (club, allotment);
    });
    tables.loans.builders.insert(user, (club, allotment));
}

async fn count(client: &mut Client) -> i32 {
    number(&client.until(PLACED).await)
}

#[tokio::test]
async fn a_room_is_hidden_for_what_is_in_it_until_that_is_gone() {
    let world = World::with(shop).await;
    let mut one = world.log_in(1).await;
    one.say(2529, |_| {}).await;
    stands(&mut one, (50, false, false)).await;
    one.go_to(1).await;
    one.say(2529, |_| {}).await;
    stands(&mut one, (50, false, true)).await;
    borrow(&mut one, 5, (1, 1, 2), false).await;
    let asked = one.until(WARNING).await;
    let mut body = PacketReader::new(&asked);
    let asked: Vec<i32> = (0..3).map(|_| body.read_i32().unwrap()).collect();
    assert_eq!(asked, [0, 1, 5]);

    borrow(&mut one, 5, (1, 1, 2), true).await;
    let down = one.until(PUT_DOWN).await;
    assert_eq!(number(&down), FIRST_ON_LOAN);
    assert!(down.ends_with(b"Builders Club"));
    assert_eq!(bubble(&mut one).await, "builders_club.room_locked");
    assert_eq!(count(&mut one).await, 1);
    let hidden = |tables: &mut Tables| {
        (
            tables.rooms[&1].access,
            tables.rooms[&1].is_locked_for_loans,
        )
    };
    assert_eq!(world.change(hidden), (Access::Invisible, true));

    // Nobody else comes in.
    let mut two = world.log_in(2).await;
    two.so_far().await;
    two.say(2312, |body| {
        body.write_i32(1);
        body.write_string("").unwrap();
    })
    .await;
    assert_eq!(
        text(&mut two, ALERT).await,
        "notification.builders_club.visit_denied_for_visitor.message"
    );
    two.until(HOTEL).await;
    assert_eq!(
        bubble(&mut one).await,
        "builders_club.visit_denied_for_owner"
    );

    // It is gone for good once somebody picks it up.
    one.say(3456, |body| {
        body.write_i32(10);
        body.write_i32(FIRST_ON_LOAN);
    })
    .await;
    one.until(TAKEN_UP).await;
    assert_eq!(bubble(&mut one).await, "builders_club.room_unlocked");
    assert_eq!(count(&mut one).await, 0);
    assert_eq!(world.change(hidden), (Access::Open, false));
    assert!(world.change(|tables| tables.furniture.is_empty()));
}

/// Chair 1 is red and chair 3 blue, as the client's own file says, and the club lends both.
fn chairs(tables: &mut Tables) {
    shop(tables);
    let named = |id, name: &str| {
        let mut article = sample::article(id);
        let definition = std::sync::Arc::make_mut(&mut article.definition);
        name.clone_into(&mut definition.name);
        article
    };
    tables.catalogue = vec![named(1, "chair*1"), named(3, "chair*3")];
    let mut blue = tables.assortment.builders_offers[0].clone();
    (blue.id, blue.contents) = (8, "3".to_owned());
    tables.assortment.builders_offers.push(blue);
}

#[tokio::test]
async fn what_is_on_loan_gets_another_colour_and_is_written_down_as_that() {
    let folder = std::env::temp_dir().join(format!("polaris-hues-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("FurnitureData.json");
    let known = r##"{"roomitemtypes":{"furnitype":[
        {"id":1,"classname":"chair*1","partcolors":{"color":["#ff0000"]}},
        {"id":3,"classname":"chair*3","partcolors":{"color":["#0000ff"]}}]}}"##;
    std::fs::write(&file, known).unwrap();
    let mut house = World::house();
    house.gamedata.path = file.to_str().unwrap().to_owned();
    let world = World::open(house, chairs).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    borrow(&mut one, 5, (1, 1, 2), true).await;
    assert_eq!(number(&one.until(PUT_DOWN).await), FIRST_ON_LOAN);
    one.say(10_028, |body| {
        body.write_i32(FIRST_ON_LOAN);
        body.write_i32(1);
        body.write_string("~recolorable_furni.color.rgb").unwrap();
        body.write_i32(0x00_00ff);
    })
    .await;
    one.until(TAKEN_UP).await;
    assert_eq!(number(&one.until(PUT_DOWN).await), FIRST_ON_LOAN);
    let articles = |tables: &Tables| tables.furniture.values().map(|item| item.article).collect();
    world.keeps(articles, vec![3]).await;
    std::fs::remove_dir_all(&folder).unwrap();
}

#[tokio::test]
async fn not_everything_can_be_had_everywhere() {
    let world = World::with(|tables| {
        shop(tables);
        builds(tables, 1, member(9 * DAY), Allotment::default());
        for id in 1..=500 {
            tables.loans.items.insert(-id, (2, 7));
        }
        builds(tables, 2, member(9 * DAY), Allotment::default());
        tables.rooms.insert(3, sample::room(3));
        tables.rooms.get_mut(&3).unwrap().owner_id = 2;
    })
    .await;
    let mut one = world.log_in(1).await;
    borrow(&mut one, 5, (1, 1, 2), true).await;
    assert_eq!(why_not(&mut one).await, "${room.error.cant_set_not_owner}");
    one.go_to(1).await;
    for (offer, at) in [
        (5, (1, 1, 8)),
        (5, (60, 1, 0)),
        (6, (1, 1, 0)),
        (7, (1, 1, 0)),
        (99, (1, 1, 0)),
    ] {
        borrow(&mut one, offer, at, true).await;
        let told = why_not(&mut one).await;
        assert_eq!(
            told, "${room.error.cant_set_item}",
            "offer {offer} at {at:?}"
        );
    }
    let nothing = world.change(|tables| tables.furniture.is_empty());
    assert!(nothing, "none of it was lent");
    borrow(&mut one, 5, (1, 1, 0), true).await;
    one.until(PUT_DOWN).await;

    // Somebody else's room, and one who has all they may have.
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    borrow(&mut two, 5, (1, 1, 2), true).await;
    assert_eq!(
        why_not(&mut two).await,
        "builder.placement_widget.error.not_group_admin"
    );
    two.go_to(3).await;
    borrow(&mut two, 5, (1, 1, 2), true).await;
    assert_eq!(why_not(&mut two).await, "room.error.max_furniture");
    assert_eq!(count(&mut two).await, 500);
}

#[tokio::test]
async fn whoever_is_not_in_the_club_builds_alone() {
    let world = World::with(shop).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    stands(&mut one, (50, true, true)).await;
    borrow(&mut one, 5, (1, 1, 2), true).await;
    assert_eq!(
        why_not(&mut one).await,
        "builder.placement_widget.error.visitors"
    );
    two.go_to(2).await;
    stands(&mut one, (50, false, true)).await;
}

#[tokio::test]
async fn whoever_runs_a_group_borrows_for_its_head() {
    let world = World::with(|tables| {
        shop(tables);
        for user in [1, 2] {
            builds(tables, user, member(9 * DAY), Allotment::default());
        }
        with(tables, 2, |two| {
            for permission in ["cmd_pickall", "acc_chat_no_flood"] {
                grant(two, permission);
            }
        });
        let guild = Guild {
            id: 3,
            owner: 1,
            room: 1,
            ..Guild::default()
        };
        tables.rooms.get_mut(&1).unwrap().group = Some(guild.of_room());
        tables.guilds.insert(3, guild);
        tables.standing(1, 2).group = Tie::Admin.rank();
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    one.so_far().await;
    two.go_to(1).await;
    two.say(2529, |_| {}).await;
    assert_eq!(count(&mut two).await, 0);
    assert_eq!(standing(&mut two).await, (500, false, true));
    borrow(&mut two, 5, (1, 1, 2), false).await;
    two.until(PUT_DOWN).await;
    assert_eq!(count(&mut one).await, 1, "it is on their account");
    world
        .keeps(
            |tables| tables.loans.items.values().copied().collect::<Vec<_>>(),
            vec![(1, 1)],
        )
        .await;
    // Both can be rid of all of it at once.
    talk(&mut two, ":pickallbc").await;
    assert_eq!(count(&mut one).await, 0);
}

#[tokio::test]
async fn time_in_the_club_and_more_room_are_for_sale() {
    use polaris_server::club::{Plan, Sort};
    let mut house = World::house();
    house.shop.pause = 0;
    let world = World::open(house, |tables| {
        shop(tables);
        let plan = |id: i32, days, sort| Plan {
            id,
            days,
            credits: 1,
            sort,
            ..Plan::default()
        };
        tables.assortment.pages = vec![
            page(1, "builders_club_frontpage"),
            page(2, "builders_club_addons"),
        ];
        tables.assortment.plans = vec![
            plan(1, 31, Sort::Builders),
            plan(2, 30, Sort::MoreFurniture),
        ];
        with(tables, 1, |one| {
            one.purse = Purse::new([(Currency::CREDITS, 100)]);
        });
        tables.money.insert((1, -1), 100);
        tables.loans.items.insert(-1, (1, 1));
        tables.rooms.get_mut(&1).unwrap().access = Access::Password;
    })
    .await;
    let mut one = world.log_in(1).await;
    world
        .keeps(|tables| tables.rooms[&1].access, Access::Invisible)
        .await;
    let buy = async |client: &mut Client, page: i32, plan: i32, count: i32| {
        tokio::time::sleep(std::time::Duration::from_millis(260)).await;
        client
            .say(3492, |body| {
                body.write_i32(page);
                body.write_i32(plan);
                body.write_string("").unwrap();
                body.write_i32(count);
            })
            .await;
    };
    buy(&mut one, 1, 1, 1).await;
    assert_eq!(bubble(&mut one).await, "builders_club.room_unlocked");
    let made = one.until(OBJECTION).await;
    assert!(made.starts_with(b"\0\x1dbuilders_club.membership_made"));
    assert!(made.ends_with(b"\0\x041000"));
    assert_eq!(count(&mut one).await, 1);
    assert_eq!(standing(&mut one).await.0, 1000);
    one.until(BOUGHT).await;
    assert_eq!(
        world.change(|tables| tables.rooms[&1].access),
        Access::Password
    );

    buy(&mut one, 2, 2, 3).await;
    assert_eq!(count(&mut one).await, 1);
    assert_eq!(standing(&mut one).await.0, 1090);
    one.until(BOUGHT).await;
    buy(&mut one, 1, 1, 2).await;
    assert_eq!(bubble(&mut one).await, "builders_club.membership_extended");
}

#[tokio::test]
async fn whoever_is_out_of_the_club_hears_so() {
    let quick = {
        let mut house = World::house();
        house.club.looks_every = Some(1);
        house
    };
    let world = World::open(quick, |tables| {
        shop(tables);
        builds(
            tables,
            1,
            member(0),
            Allotment {
                longest: 1500,
                bonus: 5,
            },
        );
        builds(tables, 2, member(2 * DAY), Allotment::default());
        builds(
            tables,
            3,
            Membership {
                first: Some(1),
                ..Membership::default()
            },
            Allotment::default(),
        );
        tables.loans.items.insert(-1, (3, 4));
        tables.rooms.insert(4, sample::room(4));
        tables.rooms.get_mut(&4).unwrap().owner_id = 3;
    })
    .await;
    let mut one = world.log_in(1).await;
    let over = "notification.builders_club.membership_expired.message";
    assert_eq!(text(&mut one, ALERT).await, format!("{over}_no_rooms"));
    let mut two = world.log_in(2).await;
    assert_eq!(
        text(&mut two, ALERT).await,
        "expiring.bc.membership.description"
    );
    let mut three = world.log_in(3).await;
    assert_eq!(text(&mut three, ALERT).await, over);
    world
        .keeps(|tables| tables.rooms[&4].access, Access::Invisible)
        .await;
    world
        .keeps(|tables| tables.loans.left.clone(), vec![1])
        .await;
}
