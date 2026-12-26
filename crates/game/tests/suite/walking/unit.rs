//! Somebody walking about a room.

use polaris_game::{
    Arrangement, Direction, FurnishedFloor, Layout, Occupied, Pace, Position, Rules, Search,
    Status, Unit,
};

fn floor(rows: &[&str]) -> Layout {
    Layout::parse(&rows.join("\r"), 0, 0, 2).expect("a floor")
}

fn at(x: u16, y: u16) -> Position {
    Position::new(x, y)
}

/// A unit standing at the top left of a room, facing south.
fn unit() -> Unit {
    Unit::new(7, at(0, 0), 0.0, Direction::South)
}

/// A unit on its way across an empty room.
fn sent(layout: &Layout, goal: Position) -> Unit {
    let mut unit = unit();
    assert!(unit.send_to(&mut Search::new(), layout, &Rules::default(), goal));
    unit
}

fn occupied_by(layout: &Layout, positions: &[Position]) -> Occupied {
    let mut occupied = Occupied::for_floor(layout.width(), layout.length());
    for position in positions {
        occupied.insert(*position);
    }
    occupied
}

/// The whole of a walk as the clients see it, up a step on the way.
#[test]
fn a_walk_is_told_square_by_square_and_then_ended() {
    let layout = floor(&["001"]);
    let rules = Rules::default();
    let mut unit = sent(&layout, at(2, 0));

    assert!(unit.tick(&layout, &rules));
    let first = unit.announce();
    assert_eq!(first.id, 7);
    assert_eq!((first.position, first.height.as_str()), (at(0, 0), "0.0"));
    assert_eq!((first.body, first.head), (Direction::East, Direction::East));
    assert_eq!(first.statuses, "/mv 1,0,0.0/");

    assert!(unit.tick(&layout, &rules));
    let second = unit.announce();
    assert_eq!((second.position, second.height.as_str()), (at(1, 0), "0.0"));
    assert_eq!(second.statuses, "/mv 2,0,1.0/");

    assert!(unit.tick(&layout, &rules), "arriving is told too");
    let arrived = unit.announce();
    assert_eq!(
        (arrived.position, arrived.height.as_str()),
        (at(2, 0), "1.0")
    );
    assert_eq!(arrived.statuses, "/");

    assert!(
        !unit.tick(&layout, &rules),
        "and then there is nothing to tell"
    );
    assert_eq!(unit.steps_walked(), 2);
}

#[test]
fn a_fast_unit_covers_two_squares_a_cycle_until_the_last_two() {
    let layout = floor(&["000000"]);
    let mut unit = sent(&layout, at(5, 0));
    unit.set_pace(Pace::Fast);

    let mut stops = Vec::new();
    while unit.position() != at(5, 0) {
        assert!(unit.tick(&layout, &Rules::default()));
        stops.push(unit.position().x);
    }

    assert_eq!(stops, [2, 4, 5]);
}

#[test]
fn a_unit_stops_in_front_of_somebody_who_stepped_where_it_is_going() {
    let layout = floor(&["000"]);
    let rules = Rules::default();
    let mut unit = sent(&layout, at(2, 0));
    unit.tick(&layout, &rules);

    let occupied = occupied_by(&layout, &[at(2, 0)]);
    let nothing = Arrangement::default();
    let blocked = FurnishedFloor::new(&layout, &nothing, &occupied);

    assert!(
        unit.tick(&blocked, &rules),
        "the clients are told it stopped"
    );
    assert_eq!(unit.position(), at(1, 0));
    assert_eq!(unit.status(Status::Move), None);
    assert_eq!(unit.path().count(), 0);

    // They step aside, and it does not walk on by itself.
    unit.tick(&layout, &rules);
    assert_eq!(unit.position(), at(1, 0));
}

#[test]
fn a_unit_walks_through_somebody_who_stepped_into_its_way() {
    let layout = floor(&["0000"]);
    let rules = Rules::default();
    let mut unit = sent(&layout, at(3, 0));

    let occupied = occupied_by(&layout, &[at(1, 0)]);
    let nothing = Arrangement::default();
    let grid = FurnishedFloor::new(&layout, &nothing, &occupied);

    unit.tick(&grid, &rules);
    assert_eq!(unit.position(), at(1, 0));
    unit.tick(&grid, &rules);
    assert_eq!(unit.position(), at(2, 0));
}

/// The search plans through somebody by the door; the step does not go onto them.
#[test]
fn a_unit_does_not_end_on_somebody_by_the_door() {
    let layout = floor(&["000"]);
    let rules = Rules {
        door: Some(layout.door()),
        ..Rules::default()
    };
    let occupied = occupied_by(&layout, &[at(1, 0)]);
    let nothing = Arrangement::default();
    let grid = FurnishedFloor::new(&layout, &nothing, &occupied);
    let mut waiting = unit();
    assert!(waiting.send_to(&mut Search::new(), &grid, &rules, at(1, 0)));

    let mut unlucky = waiting.clone();
    unlucky.tick(&grid, &rules);
    assert_eq!(unlucky.position(), at(0, 0), "they are still there");

    waiting.tick(&layout, &rules);
    assert_eq!(waiting.position(), at(1, 0), "they have moved on");
}

#[test]
fn units_share_a_square_in_a_walkthrough_room() {
    let layout = floor(&["00"]);
    let rules = Rules {
        allow_walkthrough: true,
        ..Rules::default()
    };
    let occupied = occupied_by(&layout, &[at(1, 0)]);
    let nothing = Arrangement::default();
    let grid = FurnishedFloor::new(&layout, &nothing, &occupied);
    let mut unit = unit();

    assert!(unit.send_to(&mut Search::new(), &grid, &rules, at(1, 0)));
    unit.tick(&grid, &rules);

    assert_eq!(unit.position(), at(1, 0));
}

#[test]
fn a_walking_unit_sent_where_there_is_no_way_carries_on() {
    let layout = floor(&["0000x0"]);
    let rules = Rules::default();
    let mut search = Search::new();
    let mut unit = sent(&layout, at(3, 0));
    unit.tick(&layout, &rules);

    assert!(!unit.send_to(&mut search, &layout, &rules, at(5, 0)));
    assert_eq!(unit.goal(), at(3, 0));

    unit.tick(&layout, &rules);
    assert_eq!(unit.position(), at(2, 0));
}

#[test]
fn a_standing_unit_sent_where_there_is_no_way_stays() {
    let layout = floor(&["00x0"]);
    let mut unit = unit();

    assert!(!unit.send_to(&mut Search::new(), &layout, &Rules::default(), at(3, 0)));

    assert!(!unit.is_walking());
    assert!(!unit.tick(&layout, &Rules::default()));
}

#[test]
fn a_unit_can_be_sent_elsewhere_mid_walk() {
    let layout = floor(&["000", "000", "000"]);
    let rules = Rules::default();
    let mut unit = sent(&layout, at(2, 0));
    unit.tick(&layout, &rules);

    assert!(unit.send_to(&mut Search::new(), &layout, &rules, at(1, 2)));
    unit.tick(&layout, &rules);

    assert_eq!(unit.position(), at(1, 1));
    assert_eq!(unit.body(), Direction::South);
    assert_eq!(unit.steps_walked(), 2, "it is all one walk");
}

#[test]
fn a_held_unit_waits_and_then_walks_on() {
    let layout = floor(&["000"]);
    let rules = Rules::default();
    let mut unit = sent(&layout, at(2, 0));
    unit.allow_walking(false);

    assert!(!unit.tick(&layout, &rules));
    assert_eq!(unit.position(), at(0, 0));

    unit.allow_walking(true);
    unit.tick(&layout, &rules);
    assert_eq!(unit.position(), at(1, 0));
}

#[test]
fn a_unit_moved_by_something_else_does_not_go_back_to_an_old_path() {
    let layout = floor(&["0000"]);
    let mut unit = sent(&layout, at(3, 0));

    unit.stop();
    assert!(!unit.is_walking());
    unit.place(at(3, 0), 0.0);

    assert!(
        unit.tick(&layout, &Rules::default()),
        "the move itself is told"
    );
    assert_eq!(unit.announce().position, at(3, 0));
    assert_eq!(unit.position(), at(3, 0));
}

#[test]
fn a_step_ends_the_statuses_that_belong_to_standing_still() {
    let layout = floor(&["00"]);
    let mut unit = sent(&layout, at(1, 0));
    unit.set_status(Status::Sit, "1.0");
    unit.set_status(Status::FlatControl, "4");

    unit.tick(&layout, &Rules::default());

    assert_eq!(unit.announce().statuses, "/mv 1,0,0.0/flatctrl 4/");
}

#[test]
fn a_unit_looks_around_as_far_as_its_posture_lets_it() {
    let mut standing = Unit::new(1, at(5, 5), 0.0, Direction::South);
    standing.look_at(at(9, 5));
    assert_eq!(
        (standing.body(), standing.head()),
        (Direction::East, Direction::East)
    );

    let mut sitting = Unit::new(1, at(5, 5), 0.0, Direction::South);
    sitting.set_status(Status::Sit, "1.0");
    sitting.look_at(at(9, 9));
    assert_eq!(
        (sitting.body(), sitting.head()),
        (Direction::South, Direction::SouthEast)
    );
    sitting.look_at(at(5, 0));
    assert_eq!(
        sitting.head(),
        Direction::SouthEast,
        "not over its shoulder"
    );

    let mut lying = Unit::new(1, at(5, 5), 0.0, Direction::South);
    lying.set_status(Status::Lay, "1.0");
    lying.look_at(at(9, 9));
    assert_eq!(lying.head(), Direction::South);
}
