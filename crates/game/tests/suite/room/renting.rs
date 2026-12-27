//! Furniture that is rented, and what becomes of it when its time is over.

use polaris_game::furniture::{FloorItem, WallItem, WallPlace};
use polaris_game::{Arrangement, Command, Direction, Entry, Item, ItemId, Rights, Room, Settings};
use polaris_runtime::Room as _;

use super::building::{enter, item};
use super::stage::{Ear, Pages, at, furnished, tick};

const LAMP: ItemId = ItemId::new(5);
const POSTER: ItemId = ItemId::new(6);
const OWN: ItemId = ItemId::new(7);

fn rented(id: ItemId, seconds: i32) -> Item {
    Item {
        rented_for: seconds,
        ..item("default", id, "0")
    }
}

fn run(room: &mut Room<Ear>, cycles: u32) {
    for _ in 0..cycles {
        tick(room);
    }
}

fn room(lamp: i32, poster: i32) -> (Room<Ear>, Pages) {
    let floor = [(LAMP, lamp, 2), (OWN, -1, 3)].map(|(id, seconds, x)| FloorItem {
        item: rented(id, seconds),
        position: at(x, 1),
        rotation: Direction::North,
        z: 0.0,
    });
    let wall = WallItem {
        item: rented(POSTER, poster),
        place: WallPlace::parse(":w=1,1 l=1,1 l").unwrap(),
    };
    furnished(Settings::default(), Arrangement::new(floor, [wall], false))
}

#[test]
fn what_has_run_out_is_gone_when_it_is_next_looked() {
    let (mut room, pages) = room(20, 40);
    let (_, ear) = enter(&mut room, 2, Rights::None);
    run(&mut room, 59);
    assert_eq!(ear.take(), [""; 0]);
    run(&mut room, 1);
    assert_eq!(ear.take(), ["picked up 5", "heights have changed"]);
    assert_eq!(pages.take_all(), [Entry::RanOut(LAMP, 1)]);
    run(&mut room, 60);
    assert_eq!(ear.take(), ["6 hangs no more"]);
    assert_eq!(pages.take_all(), [Entry::RanOut(POSTER, 1)]);
    run(&mut room, 120);
    assert_eq!(ear.take(), [""; 0], "what is not rented stays");
}

#[test]
fn whoever_rents_something_asks_for_more() {
    let (mut room, pages) = room(20, 40);
    let (visit, ear) = enter(&mut room, 1, Rights::None);
    let (other, _) = enter(&mut room, 2, Rights::Owner);
    ear.take();
    room.apply(Command::AskRent(other, LAMP, false));
    room.apply(Command::AskRent(visit, OWN, false));
    assert_eq!(pages.take_all(), []);
    room.apply(Command::AskRent(visit, LAMP, true));
    room.apply(Command::AskRent(visit, POSTER, false));
    let asked = [
        Entry::RentAsked(visit, LAMP, 1, true),
        Entry::RentAsked(visit, POSTER, 1, false),
    ];
    assert_eq!(pages.take_all(), asked);

    room.apply(Command::Rent(LAMP, -1));
    assert_eq!(ear.take(), ["moved 5", "heights have changed"]);
    room.apply(Command::Rent(POSTER, 90));
    assert_eq!(ear.take(), ["6 hangs there, 0"]);
    run(&mut room, 179);
    assert_eq!(pages.take_all(), []);
    run(&mut room, 1);
    assert_eq!(pages.take_all(), [Entry::RanOut(POSTER, 1)]);
}
