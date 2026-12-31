//! Statues on which people promise to achieve something.

use std::time::{SystemTime, UNIX_EPOCH};

use octane_game::furniture::{Engraving, FloorItem, ItemId};
use octane_game::{
    Adorning, Arrangement, Command, Direction, Entry, PromiseWish, Rights, Room, Settings,
};
use octane_runtime::Room as _;

use super::building::{enter, item};
use super::stage::{Ear, Pages, at, furnished, tick};

const STATUE: ItemId = ItemId::new(5);

fn room(state: &str) -> (Room<Ear>, Pages) {
    let thing = FloorItem {
        item: item("achievement_resolution", STATUE, state),
        position: at(2, 1),
        rotation: Direction::North,
        z: 0.0,
    };
    furnished(Settings::default(), Arrangement::new([thing], [], false))
}

fn news(pages: &Pages) -> Vec<String> {
    let entries = pages.take_all().into_iter();
    let news = entries.map(|entry| match entry {
        Entry::PromiseAsked(_, item, name, wish) => format!("{} {name} {wish:?}", item.get()),
        Entry::Changed(record) => record.state,
        Entry::PickedUp(_, item) => format!("picked up as {}", item.state),
        other => format!("{other:?}"),
    });
    news.collect()
}

fn now() -> i32 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    i32::try_from(since.as_secs()).unwrap()
}

fn open_until(until: i32) -> Engraving {
    Engraving {
        outcome: Engraving::OPEN,
        badge: "A".to_owned(),
        owner: "ada".to_owned(),
        date: "1-1-2026".to_owned(),
        until,
    }
}

#[test]
fn only_whoever_has_a_statue_promises_something_on_it() {
    let (mut room, pages) = room("0");
    let owner = item("chair", STATUE, "0").owner.id;
    let (theirs, _) = enter(&mut room, owner, Rights::None);
    let (other, _) = enter(&mut room, owner + 1, Rights::Owner);
    pages.take_all();
    for visit in [other, theirs] {
        for wish in [PromiseWish::See(4), PromiseWish::TakeBack] {
            room.apply(Command::Adorn(visit, STATUE, Adorning::Promise(wish)));
        }
    }
    let name = "achievement_resolution";
    assert_eq!(
        news(&pages),
        [format!("5 {name} See(4)"), format!("5 {name} TakeBack")]
    );
}

#[test]
fn a_statue_shows_a_promise_and_no_click_changes_it() {
    let (mut room, pages) = room("0");
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    pages.take_all();
    ear.take();
    let promise = open_until(now() + 500);
    for _ in 0..2 {
        room.apply(Command::Promise(STATUE, Box::new(promise.clone())));
    }
    assert_eq!(ear.take(), ["item 5: 1", "heights have changed"]);
    assert_eq!(news(&pages), [promise.state()]);
    room.apply(Command::Use(visit, STATUE));
    tick(&mut room);
    tick(&mut room);
    assert_eq!(news(&pages), [""; 0]);
}

#[test]
fn a_promise_that_is_not_kept_in_time_is_broken_and_gone_once_picked_up() {
    let until = now() - 1;
    let (mut room, pages) = room(&open_until(until).state());
    let (visit, _) = enter(&mut room, 1, Rights::Owner);
    for _ in 0..3 {
        tick(&mut room);
    }
    let broken = Engraving {
        outcome: Engraving::BROKEN,
        ..open_until(until)
    };
    assert_eq!(news(&pages), [broken.state()]);
    room.apply(Command::PickUp(visit, STATUE));
    assert_eq!(news(&pages), ["picked up as 0\tACH_0\t\t\t0"]);
}

#[test]
fn a_broken_promise_is_gone_as_well_when_the_whole_room_is_cleared() {
    let until = now() - 1;
    let broken = Engraving {
        outcome: Engraving::BROKEN,
        ..open_until(until)
    };
    let (mut room, pages) = room(&broken.state());
    let (visit, _) = enter(&mut room, 1, Rights::Owner);
    pages.take_all();
    room.apply(Command::PickAll(visit));
    let back = pages.take_all().into_iter().find_map(|entry| match entry {
        Entry::Cleared(items) => Some(items),
        _ => None,
    });
    assert_eq!(back.unwrap()[0].state, "0\tACH_0\t\t\t0");
}
