//! Walking from one square to another.

use crate::shipped;

use octane_game::floor::tile::TileState;
use octane_game::{
    Arrangement, Direction, Ending, FurnishedFloor, Layout, Occupied, Position, Rules, Search,
};

/// A floor from rows of a model, with its door out of the way at the top left.
fn floor(rows: &[&str]) -> Layout {
    Layout::parse(&rows.join("\r"), 0, 0, 2).expect("a floor")
}

fn at(x: u16, y: u16) -> Position {
    Position::new(x, y)
}

/// A path over an empty floor, with nobody standing on it.
fn walk(layout: &Layout, rules: &Rules, from: Position, to: Position) -> Vec<Position> {
    Search::new().find(layout, rules, from, to, Ending::OnTarget)
}

#[test]
fn a_path_leaves_out_where_the_unit_already_is_and_ends_where_it_was_sent() {
    let layout = floor(&["0000", "0000", "0000"]);

    let path = walk(&layout, &Rules::default(), at(0, 0), at(3, 0));

    assert_eq!(path, vec![at(1, 0), at(2, 0), at(3, 0)]);
}

#[test]
fn a_unit_crosses_a_room_corner_to_corner() {
    let layout = floor(&["00000", "00000", "00000", "00000", "00000"]);

    let path = walk(&layout, &Rules::default(), at(0, 0), at(4, 4));

    assert_eq!(
        path.len(),
        4,
        "four diagonal steps, not eight straight ones"
    );
    assert_eq!(path.last().copied(), Some(at(4, 4)));
    for step in &path {
        assert_eq!(step.x, step.y, "straight down the diagonal: {step:?}");
    }
}

#[test]
fn with_diagonals_off_a_unit_walks_in_straight_lines_only() {
    let layout = floor(&["000", "000", "000"]);
    let rules = Rules {
        diagonals: false,
        ..Rules::default()
    };

    let path = walk(&layout, &rules, at(0, 0), at(2, 2));

    assert_eq!(path.len(), 4, "two across and two down");
    for pair in path.windows(2) {
        let [from, to] = pair else { unreachable!() };
        let direction = Direction::towards(*from, *to).expect("a step");
        assert!(!direction.is_diagonal(), "{direction:?}");
    }
}

#[test]
fn a_wall_is_walked_around() {
    let layout = floor(&["00000", "0xxx0", "00000"]);

    let path = walk(&layout, &Rules::default(), at(1, 0), at(1, 2));

    assert!(!path.is_empty(), "there is a way round");
    assert_eq!(path.last().copied(), Some(at(1, 2)));
    for step in &path {
        assert_ne!(
            layout.tile(*step).map(|tile| tile.state()),
            Some(TileState::Invalid),
            "the path goes through a wall at {step:?}"
        );
    }
}

#[test]
fn a_room_with_no_way_through_gives_no_path() {
    let layout = floor(&["000", "xxx", "000"]);

    assert_eq!(walk(&layout, &Rules::default(), at(0, 0), at(0, 2)), []);
}

#[test]
fn a_unit_sent_where_it_stands_or_off_the_floor_does_not_move() {
    let layout = floor(&["000", "000"]);
    let rules = Rules::default();

    assert!(
        walk(&layout, &rules, at(1, 1), at(1, 1)).is_empty(),
        "where it stands"
    );
    assert!(
        walk(&layout, &rules, at(0, 0), at(9, 9)).is_empty(),
        "off the floor"
    );
    assert!(
        walk(&layout, &rules, at(9, 9), at(0, 0)).is_empty(),
        "from off the floor"
    );
}

/// A diagonal is refused only when both squares it passes between are walls, which is what lets a
/// unit round a single corner -- as it does in the client.
#[test]
fn a_diagonal_rounds_one_corner_but_not_two() {
    let one_corner = floor(&["0x0", "000", "000"]);
    let both_corners = floor(&["00x", "0x0", "000"]);
    let rules = Rules::default();

    assert_eq!(
        Search::new().find(&one_corner, &rules, at(0, 0), at(1, 1), Ending::OnTarget),
        vec![at(1, 1)],
        "one wall beside the diagonal is not enough to refuse it"
    );

    let squeezed = Search::new().find(&both_corners, &rules, at(1, 0), at(2, 1), Ending::OnTarget);
    assert_ne!(
        squeezed.first().copied(),
        Some(at(2, 1)),
        "the diagonal between two walls must not be taken in one step"
    );
}

#[test]
fn retro_diagonals_let_a_unit_slip_between_two_walls() {
    let layout = floor(&["00x", "0x0", "000"]);
    let rules = Rules {
        retro_diagonals: true,
        ..Rules::default()
    };

    let path = Search::new().find(&layout, &rules, at(1, 0), at(2, 1), Ending::OnTarget);

    assert_eq!(path, vec![at(2, 1)], "straight between the two walls");
}

#[test]
fn a_unit_climbs_no_higher_in_one_step_than_the_room_allows() {
    let within = floor(&["01", "00"]);
    let beyond = floor(&["03", "00"]);
    let rules = Rules::default();

    assert_eq!(
        walk(&within, &rules, at(0, 0), at(1, 0)),
        vec![at(1, 0)],
        "one step up of one is within a step of one and a half"
    );
    assert!(
        walk(&beyond, &rules, at(0, 0), at(1, 0)).is_empty(),
        "three is further than one and a half, and there is no way round"
    );
}

#[test]
fn a_unit_falls_any_distance_when_the_room_allows_falling() {
    let layout = floor(&["50", "00"]);
    let falling = Rules::default();
    let no_falling = Rules {
        allow_falling: false,
        ..Rules::default()
    };

    assert_eq!(
        walk(&layout, &falling, at(0, 0), at(1, 0)),
        vec![at(1, 0)],
        "five down is allowed when falling is"
    );
    assert!(
        walk(&layout, &no_falling, at(0, 0), at(1, 0)).is_empty(),
        "and refused when it is not"
    );
}

/// A seat is walked onto only when it is where the unit was sent; otherwise no route may cross it,
/// so a room full of chairs is not a shortcut.
#[test]
fn a_seat_is_entered_only_when_it_is_where_the_unit_was_sent() {
    let mut layout = floor(&["000", "000", "000"]);
    layout
        .tile_mut(at(1, 1))
        .expect("the square is there")
        .set_state(TileState::Sit);

    let onto_it = walk(&layout, &Rules::default(), at(0, 1), at(1, 1));
    assert_eq!(onto_it, vec![at(1, 1)], "sent to the chair, it sits");

    let past_it = walk(&layout, &Rules::default(), at(0, 1), at(2, 1));
    assert!(!past_it.is_empty(), "there is a way round the chair");
    assert!(
        !past_it.contains(&at(1, 1)),
        "but it does not go over it: {past_it:?}"
    );
}

#[test]
fn a_seat_more_than_two_above_a_unit_cannot_be_climbed_onto() {
    let mut layout = floor(&["05", "00"]);
    layout
        .tile_mut(at(1, 0))
        .expect("the square is there")
        .set_state(TileState::Sit);

    assert!(
        walk(&layout, &Rules::default(), at(0, 0), at(1, 0)).is_empty(),
        "five above is more than two above"
    );

    let mut reachable = floor(&["01", "00"]);
    reachable
        .tile_mut(at(1, 0))
        .expect("the square is there")
        .set_state(TileState::Sit);
    assert_eq!(
        walk(&reachable, &Rules::default(), at(0, 0), at(1, 0)),
        vec![at(1, 0)],
        "one above is not"
    );
}

#[test]
fn somebody_standing_in_the_way_is_walked_around() {
    let layout = floor(&["000", "000", "000"]);
    let mut occupied = Occupied::for_floor(layout.width(), layout.length());
    occupied.insert(at(1, 1));
    let nothing = Arrangement::default();
    let grid = FurnishedFloor::new(&layout, &nothing, &occupied);

    let path = Search::new().find(
        &grid,
        &Rules::default(),
        at(0, 1),
        at(2, 1),
        Ending::OnTarget,
    );

    assert_ne!(path, []);
    assert!(!path.contains(&at(1, 1)), "it goes round them: {path:?}");
}

#[test]
fn in_a_walkthrough_room_a_unit_passes_straight_through_somebody() {
    let layout = floor(&["000"]);
    let mut occupied = Occupied::for_floor(layout.width(), layout.length());
    occupied.insert(at(1, 0));
    let nothing = Arrangement::default();
    let grid = FurnishedFloor::new(&layout, &nothing, &occupied);
    let rules = Rules {
        allow_walkthrough: true,
        ..Rules::default()
    };

    let path = Search::new().find(&grid, &rules, at(0, 0), at(2, 0), Ending::OnTarget);

    assert_eq!(path, vec![at(1, 0), at(2, 0)], "straight through");
}

/// A path is planned through somebody near the door, who has usually moved on by the time the unit
/// gets there.
#[test]
fn a_path_is_planned_through_somebody_by_the_door() {
    let layout = floor(&["000"]);
    let mut occupied = Occupied::for_floor(layout.width(), layout.length());
    occupied.insert(at(1, 0));
    let nothing = Arrangement::default();
    let grid = FurnishedFloor::new(&layout, &nothing, &occupied);

    let away_from_the_door = Rules::default();
    let by_the_door = Rules {
        door: Some(at(0, 0)),
        ..Rules::default()
    };

    assert!(
        Search::new()
            .find(
                &grid,
                &away_from_the_door,
                at(0, 0),
                at(2, 0),
                Ending::OnTarget
            )
            .is_empty(),
        "with no door, somebody in a corridor of one blocks it"
    );
    assert_eq!(
        Search::new().find(&grid, &by_the_door, at(0, 0), at(2, 0), Ending::OnTarget),
        vec![at(1, 0), at(2, 0)],
        "but a square next to the door is walked through"
    );
}

#[test]
fn a_unit_sent_to_an_occupied_square_stops_beside_it() {
    let layout = floor(&["00000"]);
    let mut occupied = Occupied::for_floor(layout.width(), layout.length());
    occupied.insert(at(3, 0));
    let nothing = Arrangement::default();
    let grid = FurnishedFloor::new(&layout, &nothing, &occupied);
    let route = |rules| Search::new().route(&grid, &rules, at(0, 0), at(3, 0));

    assert_eq!(route(Rules::default()), vec![at(1, 0), at(2, 0)]);
    assert!(
        route(Rules {
            approach_occupied: false,
            ..Rules::default()
        })
        .is_empty(),
        "or nowhere, where the hotel is set up that way"
    );
    assert_eq!(
        route(Rules {
            allow_walkthrough: true,
            ..Rules::default()
        })
        .last(),
        Some(&at(3, 0)),
        "and onto the square itself where units share them"
    );
}

#[test]
fn coming_close_is_not_offered_when_it_is_a_wall_that_is_in_the_way() {
    let layout = floor(&["00x00"]);

    let path = Search::new().route(&layout, &Rules::default(), at(0, 0), at(4, 0));

    assert!(path.is_empty(), "nobody stands there: {path:?}");
}

#[test]
fn the_same_question_always_gets_the_same_path() {
    let layout = floor(&["00000", "0x0x0", "00000", "0x0x0", "00000"]);
    let rules = Rules::default();

    let first = walk(&layout, &rules, at(0, 0), at(4, 4));
    let second = walk(&layout, &rules, at(0, 0), at(4, 4));
    let third = Search::new().find(&layout, &rules, at(0, 0), at(4, 4), Ending::OnTarget);

    assert_eq!(first, second, "a second search of its own agrees");
    assert_eq!(first, third, "and so does a fresh one");
    assert_ne!(first, []);
}

/// A search leaves its marks behind for the next one to ignore, so one it failed to ignore would
/// show up as a wrong path here.
#[test]
fn a_search_reused_many_times_keeps_giving_the_same_answers() {
    let layout = floor(&["00000", "0xxx0", "00000"]);
    let rules = Rules::default();
    let mut search = Search::new();

    let expected = search.find(&layout, &rules, at(0, 0), at(4, 2), Ending::OnTarget);
    assert_ne!(expected, []);

    for round in 0..50 {
        // Something else in between, so the state is really reused rather than left alone.
        let _ = search.find(&layout, &rules, at(4, 0), at(0, 2), Ending::OnTarget);
        let again = search.find(&layout, &rules, at(0, 0), at(4, 2), Ending::OnTarget);
        assert_eq!(again, expected, "round {round}");
    }
}

#[test]
fn a_search_over_an_open_floor_is_as_short_as_the_floor_allows() {
    let layout = floor(&[
        "0000000000",
        "0000000000",
        "0000000000",
        "0000000000",
        "0000000000",
    ]);
    let rules = Rules::default();

    for (from, to) in [
        (at(0, 0), at(9, 4)),
        (at(9, 0), at(0, 4)),
        (at(4, 2), at(0, 0)),
        (at(0, 2), at(9, 2)),
    ] {
        let path = walk(&layout, &rules, from, to);
        let steps = u32::from(from.x.abs_diff(to.x)).max(u32::from(from.y.abs_diff(to.y)));

        assert_eq!(
            u32::try_from(path.len()).expect("a short path"),
            steps,
            "from {from:?} to {to:?}"
        );
    }
}

#[test]
fn every_step_of_a_path_is_one_square_from_the_last() {
    let layout = floor(&["00000", "0x0x0", "00000", "0x0x0", "00000"]);

    let path = walk(&layout, &Rules::default(), at(0, 0), at(4, 4));
    let mut previous = at(0, 0);

    for step in path {
        assert!(
            previous.is_adjacent(step),
            "{previous:?} to {step:?} is not one step"
        );
        assert_ne!(previous, step);
        previous = step;
    }
}

#[test]
fn who_stands_where_is_remembered_square_by_square() {
    let mut occupied = Occupied::for_floor(10, 10);

    assert!(!occupied.contains(at(3, 4)));
    occupied.insert(at(3, 4));
    assert!(occupied.contains(at(3, 4)));
    assert!(!occupied.contains(at(4, 3)), "and not the other way round");
    assert!(!occupied.contains(at(99, 99)), "nor off the floor");

    // A second person on the square, and then one of them gone.
    occupied.insert(at(3, 4));
    occupied.remove(at(3, 4));
    assert!(occupied.contains(at(3, 4)), "the other is still there");
    occupied.remove(at(3, 4));
    assert!(!occupied.contains(at(3, 4)));
}

/// And the whole thing over the rooms people really use: across every model the hotel ships, from
/// one end of its floor to the other, every step of every path landing on floor next to the last.
#[test]
fn a_path_across_any_room_the_hotel_ships_is_a_sound_one() {
    let mut search = Search::new();
    let mut walked = 0;

    for (name, door_x, door_y, door_direction, heightmap) in shipped::ALL {
        let layout = Layout::parse(heightmap, *door_x, *door_y, *door_direction)
            .unwrap_or_else(|error| panic!("{name} is a floor: {error}"));

        // The first and last walkable squares in reading order: a long way across the room.
        let mut walkable = layout
            .tiles()
            .filter(|tile| tile.is_walkable())
            .map(|tile| tile.position());
        let Some(start) = walkable.next() else {
            continue;
        };
        let Some(target) = walkable.last() else {
            continue;
        };

        let path = search.find(&layout, &Rules::default(), start, target, Ending::OnTarget);
        if path.is_empty() {
            continue; // Some shipped rooms are two floors with no way between them.
        }
        walked += 1;

        let mut previous = start;
        for step in &path {
            assert!(
                previous.is_adjacent(*step),
                "{name}: {previous:?} to {step:?} is not one step"
            );
            assert!(
                layout.tile(*step).is_some_and(|tile| tile.is_walkable()),
                "{name}: the path goes over {step:?}, which is not floor"
            );
            previous = *step;
        }
        assert_eq!(
            path.last().copied(),
            Some(target),
            "{name} ends where it was sent"
        );
        assert!(
            search.expanded() <= layout.tiles().count(),
            "{name}: the search is bounded by the floor, {} expanded over {} squares",
            search.expanded(),
            layout.tiles().count()
        );
    }

    assert!(
        walked >= 4,
        "only {walked} of the shipped rooms were walked across"
    );
}

/// And from the cinema's own door, where its visitors come in.
#[test]
fn a_unit_walks_across_a_room_the_hotel_ships() {
    let (_, door_x, door_y, door_direction, heightmap) = shipped::CINEMA_A;
    let layout = Layout::parse(heightmap, door_x, door_y, door_direction).expect("a floor");

    let target = at(21, 22);
    assert!(
        layout.tile(target).is_some_and(|tile| tile.is_walkable()),
        "the target is floor"
    );

    let path = Search::new().find(
        &layout,
        &Rules::default(),
        layout.door(),
        target,
        Ending::OnTarget,
    );

    assert!(!path.is_empty(), "the cinema is walkable from its door");
    assert_eq!(path.last().copied(), Some(target));
}

#[test]
fn a_square_that_nobody_gets_onto_is_not_looked_for_all_over_the_floor() {
    let row = "0".repeat(30);
    let layout = floor(&[row.as_str(); 30]);
    let arrangement = Arrangement::default();
    let mut occupied = Occupied::for_floor(30, 30);
    occupied.insert(at(20, 20));
    let grid = FurnishedFloor::new(&layout, &arrangement, &occupied);
    let mut search = Search::new();
    let rules = Rules::default();

    let path = search.find(&grid, &rules, at(2, 2), at(20, 20), Ending::OnTarget);
    assert_eq!((path.len(), search.expanded()), (0, 0));

    // Beside it is another matter, and so is a room where people walk through one another.
    let path = search.route(&grid, &rules, at(2, 2), at(20, 20));
    assert_eq!(path.last(), Some(&at(19, 19)));
    let through = Rules {
        allow_walkthrough: true,
        ..rules
    };
    let path = search.route(&grid, &through, at(2, 2), at(20, 20));
    assert_eq!(path.last(), Some(&at(20, 20)));
}

#[test]
fn within_so_many_squares_is_as_the_crow_flies() {
    let middle = at(10, 10);
    for x in 0..=20 {
        for y in 0..=20 {
            let is_near = middle.distance(at(x, y)) <= 2.0;
            assert_eq!(middle.is_within(at(x, y), 2), is_near, "{x} {y}");
        }
    }
    assert!(!at(0, 0).is_within(at(u16::MAX, u16::MAX), 2));
}
