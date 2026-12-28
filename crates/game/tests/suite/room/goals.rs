//! What people do in a room that a quest may ask for.

use polaris_game::furniture::{FloorItem, WallPlace};
use polaris_game::{
    Arrangement, Command, Direction, Goal, ItemId, Placement, Rights, Room, Settings, VisitId,
};
use polaris_runtime::Room as _;

use super::building::{enter, item};
use super::stage::{Ear, Pages, at, furnished};

const LAMP: ItemId = ItemId::new(5);
const NONE: [(i32, Goal); 0] = [];

fn room(kind: &str) -> (Room<Ear>, Pages) {
    let lamp = FloorItem {
        item: {
            let mut lamp = item(kind, LAMP, "0");
            std::sync::Arc::make_mut(&mut lamp.definition).states = 2;
            lamp
        },
        position: at(2, 0),
        rotation: Direction::North,
        z: 0.0,
    };
    let mut settings = Settings::default();
    settings.owner.id = 9;
    furnished(settings, Arrangement::new([lamp], [], false))
}

fn move_it(room: &mut Room<Ear>, visit: VisitId, to: (u16, u16), rotation: Direction) {
    room.apply(Command::Move(visit, LAMP, at(to.0, to.1), rotation));
}

#[test]
fn it_counts_to_come_to_a_room_of_somebody_else() {
    let (mut room, pages) = room("default");
    enter(&mut room, 9, Rights::Owner);
    assert_eq!(pages.take_goals(), NONE);
    enter(&mut room, 1, Rights::None);
    assert_eq!(pages.take_goals(), [(1, Goal::VisitRoom)]);
}

#[test]
fn it_counts_to_put_something_down_if_it_is_there_then() {
    let (mut room, pages) = room("default");
    let (visit, _) = enter(&mut room, 1, Rights::Given);
    pages.take_goals();
    let mut put = |id, x| {
        let thing = Box::new(item("default", ItemId::new(id), "0"));
        let place = Placement::Floor(at(x, 0), Direction::North);
        room.apply(Command::Place(visit, thing, place));
        pages.take_goals()
    };
    assert_eq!(put(20, 3), [(1, Goal::PlaceFurniture)]);
    assert_eq!(put(21, 40), NONE);
}

#[test]
fn moving_and_turning_are_two_things() {
    let (mut room, pages) = room("default");
    let (visit, _) = enter(&mut room, 1, Rights::Given);
    pages.take_goals();
    move_it(&mut room, visit, (3, 0), Direction::North);
    assert_eq!(pages.take_goals(), [(1, Goal::MoveFurniture)]);
    move_it(&mut room, visit, (3, 0), Direction::East);
    assert_eq!(pages.take_goals(), [(1, Goal::RotateFurniture)]);
    move_it(&mut room, visit, (4, 0), Direction::North);
    let both = [Goal::MoveFurniture, Goal::RotateFurniture];
    assert_eq!(pages.take_goals(), both.map(|goal| (1, goal)));
    move_it(&mut room, visit, (4, 0), Direction::North);
    assert_eq!(pages.take_goals(), NONE);
}

#[test]
fn something_on_a_wall_counts_when_it_ends_up_elsewhere() {
    let (mut room, pages) = room("default");
    let (visit, _) = enter(&mut room, 1, Rights::Given);
    let poster = ItemId::new(30);
    let mut thing = item("default", poster, "0");
    std::sync::Arc::make_mut(&mut thing.definition).mount = polaris_game::furniture::Mount::Wall;
    let place = |x| WallPlace::parse(&format!(":w={x},0 l=4,20 l")).unwrap();
    let put = Placement::Wall(place(1));
    room.apply(Command::Place(visit, Box::new(thing), put));
    pages.take_goals();
    room.apply(Command::MoveOnWall(visit, poster, place(2)));
    assert_eq!(pages.take_goals(), [(1, Goal::MoveFurniture)]);
    room.apply(Command::MoveOnWall(visit, poster, place(2)));
    assert_eq!(pages.take_goals(), NONE);
}

#[test]
fn it_counts_to_use_something_that_changes_by_it() {
    let (mut room, pages) = room("default");
    let (visit, _) = enter(&mut room, 1, Rights::Given);
    let (guest, _) = enter(&mut room, 2, Rights::None);
    pages.take_goals();
    room.apply(Command::UseAt(visit, LAMP, 0));
    assert_eq!(pages.take_goals(), [(1, Goal::UseFurniture)]);
    // They have no rights here, and it does nothing.
    room.apply(Command::UseAt(guest, LAMP, 0));
    assert_eq!(pages.take_goals(), NONE);
}
