//! Wallpaper, floors and what is outside the window.

use std::sync::Arc;

use octane_protocol::PacketReader;
use octane_server::room::Papers;
use octane_server::sample;

use crate::memory::Tables;
use crate::people::{grant, rooms, with};
use crate::world::{Client, World, number};

const PAPER: u16 = 2454;
const REMOVED: u16 = 159;

const ALERT: u16 = 3801;
const HANG: u16 = 711;
const STRIP_LANDSCAPE: u16 = 7020;
const STRIP: u16 = 7021;

/// Users 1 and 2 have the same: a wallpaper, a floor, a landscape and a box each, 10 to 13 and 20 to 23. Room 1 belongs to
/// user 1.
fn papers(tables: &mut Tables) {
    rooms(tables);
    let names = ["wallpaper", "floor", "landscape", "box"];
    for (article, name) in (1..).zip(names) {
        let mut sample = sample::article(article);
        name.clone_into(&mut Arc::make_mut(&mut sample.definition).name);
        tables.catalogue.push(sample);
        for user in [1, 2] {
            let mut item = sample::stored(user * 10 + article - 1, user);
            item.article = article;
            item.state = format!("{article}0{user}");
            tables.furniture.insert(item.id, item);
        }
    }
}

/// Somebody in a room, whose things are known.
async fn come(world: &World, user: i32, room: i32) -> Client {
    let mut client = world.log_in(user).await;
    client.say(3150, |_| {}).await;
    client.until(994).await;
    client.settle_in(room).await;
    client
}

async fn hang(client: &mut Client, item: i32) {
    client.say(HANG, |body| body.write_i32(item)).await;
}

async fn strip(client: &mut Client, what: &str) {
    client
        .say(STRIP, |body| body.write_string(what).unwrap())
        .await;
}

fn paper(body: &[u8]) -> (String, String) {
    let mut body = PacketReader::new(body);
    let mut read = || body.read_string().unwrap().into_owned();
    (read(), read())
}

async fn shown(client: &mut Client) -> (String, String) {
    paper(&client.until(PAPER).await)
}

fn is(kind: &str, number: &str) -> (String, String) {
    (kind.to_owned(), number.to_owned())
}

fn papers_of(tables: &Tables) -> [String; 3] {
    let Papers {
        wall,
        floor,
        landscape,
    } = tables.rooms[&1].papers.clone();
    [wall, floor, landscape]
}

#[tokio::test]
async fn a_paper_is_seen_by_all_and_used_up() {
    let world = World::with(papers).await;
    let mut owner = come(&world, 1, 1).await;
    let mut other = come(&world, 2, 1).await;
    for (item, kind, number) in [
        (10, "wallpaper", "101"),
        (11, "floor", "201"),
        (12, "landscape", "301"),
    ] {
        hang(&mut owner, item).await;
        assert_eq!(shown(&mut owner).await, is(kind, number));
        assert_eq!(shown(&mut other).await, is(kind, number));
        assert_eq!(self::number(&owner.until(REMOVED).await), item);
        // It is not there any more.
        hang(&mut owner, item).await;
        assert_eq!(self::number(&owner.until(REMOVED).await), item);
    }
    assert_eq!(world.change(|t| papers_of(t)), ["101", "201", "301"]);
    assert!(world.change(|t| {
        [10, 11, 12]
            .iter()
            .all(|item| !t.furniture.contains_key(item))
    }));

    // Whoever comes later sees them too.
    let mut late = world.log_in(3).await;
    late.ask_for_room(1, "").await;
    let seen = [
        shown(&mut late).await,
        shown(&mut late).await,
        shown(&mut late).await,
    ];
    let right = [
        is("wallpaper", "101"),
        is("floor", "201"),
        is("landscape", "301"),
    ];
    assert_eq!(seen, right);
}

#[tokio::test]
async fn only_who_may_decorate_does() {
    let world = World::with(|tables| {
        papers(tables);
        with(tables, 3, |account| grant(account, "acc_placefurni"));
        let mut item = tables.furniture[&20].clone();
        (item.id, item.owner) = (30, 3);
        tables.furniture.insert(30, item);
    })
    .await;
    let mut guest = come(&world, 2, 1).await;
    hang(&mut guest, 20).await;
    strip(&mut guest, "wallpaper").await;
    // They are not even told that they do not have this.
    hang(&mut guest, 99).await;
    let told = guest.so_far().await;
    assert!(
        !told.contains(&PAPER) && !told.contains(&REMOVED),
        "{told:?}"
    );
    assert!(world.change(|tables| tables.furniture.contains_key(&20)));

    let mut staff = come(&world, 3, 1).await;
    hang(&mut staff, 30).await;
    assert_eq!(shown(&mut guest).await, is("wallpaper", "102"));
}

#[tokio::test]
async fn a_rented_paper_is_not_put_up() {
    let world = World::with(|tables| {
        papers(tables);
        for item in [10, 11, 12] {
            tables.furniture.get_mut(&item).unwrap().rented_until = Some(i64::from(i32::MAX));
        }
    })
    .await;
    let mut owner = come(&world, 1, 1).await;
    for item in [10, 11, 12] {
        hang(&mut owner, item).await;
        // They are told why.
        let told = owner.until(ALERT).await;
        assert!(String::from_utf8_lossy(&told).contains("rented"), "{item}");
    }
    let told = owner.so_far().await;
    assert!(
        !told.contains(&PAPER) && !told.contains(&REMOVED),
        "{told:?}"
    );
    assert_eq!(world.change(|t| papers_of(t)), ["0.0", "0.0", "0.0"]);
    assert!(world.change(|t| {
        [10, 11, 12]
            .iter()
            .all(|item| t.furniture.contains_key(item))
    }));
}

#[tokio::test]
async fn what_is_no_paper_or_cannot_be_put_up_stays() {
    let world = World::with(|tables| {
        papers(tables);
        tables.furniture.get_mut(&11).unwrap().state = "refused".to_owned();
    })
    .await;
    let mut owner = come(&world, 1, 1).await;
    hang(&mut owner, 13).await;
    hang(&mut owner, 11).await;
    hang(&mut owner, 10).await;
    // The clerk has been through all of them by now.
    assert_eq!(shown(&mut owner).await, is("wallpaper", "101"));
    owner.until(REMOVED).await;
    assert!(world.change(|t| [11, 13].iter().all(|item| t.furniture.contains_key(item))));
    // They can try again.
    hang(&mut owner, 11).await;
    assert!(!owner.so_far().await.contains(&REMOVED));
}

#[tokio::test]
async fn what_somebody_has_no_more_is_not_put_up() {
    let world = World::with(papers).await;
    let mut owner = come(&world, 1, 1).await;
    // Somebody has changed it in the database.
    world.change(|tables| tables.furniture.get_mut(&10).unwrap().owner = 2);
    let before = world.change(|tables| papers_of(tables));
    hang(&mut owner, 10).await;
    let told = owner.before(REMOVED).await;
    assert!(!told.contains(&PAPER), "{told:?}");
    assert_eq!(world.change(|tables| papers_of(tables)), before);
}

#[tokio::test]
async fn papers_are_taken_off_again() {
    let world = World::with(|tables| {
        papers(tables);
        tables.rooms.get_mut(&1).unwrap().papers = Papers {
            wall: "7".to_owned(),
            floor: "8".to_owned(),
            landscape: "9.1".to_owned(),
        };
    })
    .await;
    let mut owner = come(&world, 1, 1).await;
    let pause = || tokio::time::sleep(std::time::Duration::from_millis(300));
    // Neither is what is outside the window taken off like this, nor what there is not.
    for what in ["landscape", "ceiling"] {
        strip(&mut owner, what).await;
        pause().await;
    }
    strip(&mut owner, "wallpaper").await;
    assert_eq!(shown(&mut owner).await, is("wallpaper", "201"));
    pause().await;
    strip(&mut owner, "floor").await;
    assert_eq!(shown(&mut owner).await, is("floor", "111"));
    owner.say(STRIP_LANDSCAPE, |_| {}).await;
    assert_eq!(shown(&mut owner).await, is("landscape", "0.0"));
    assert_eq!(world.change(|tables| papers_of(tables)), ["0.0"; 3]);
    pause().await;
    // There is nothing more to take off.
    strip(&mut owner, "floor").await;
    owner.say(STRIP_LANDSCAPE, |_| {}).await;
    assert!(!owner.so_far().await.contains(&PAPER));
}
