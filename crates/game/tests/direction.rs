//! The eight directions.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use polaris_game::Direction;

#[test]
fn a_rotation_names_the_direction_the_client_means() {
    let expected = [
        (0, Direction::North, (0, -1)),
        (1, Direction::NorthEast, (1, -1)),
        (2, Direction::East, (1, 0)),
        (3, Direction::SouthEast, (1, 1)),
        (4, Direction::South, (0, 1)),
        (5, Direction::SouthWest, (-1, 1)),
        (6, Direction::West, (-1, 0)),
        (7, Direction::NorthWest, (-1, -1)),
    ];

    for (rotation, direction, offset) in expected {
        assert_eq!(Direction::from_rotation(rotation), direction);
        assert_eq!(direction.rotation(), u8::try_from(rotation).expect("0..=7"));
        assert_eq!(direction.offset(), offset, "{direction:?}");
    }
}

#[test]
fn a_rotation_wraps_every_eighth_turn() {
    assert_eq!(Direction::from_rotation(8), Direction::North);
    assert_eq!(Direction::from_rotation(10), Direction::East);
    assert_eq!(Direction::from_rotation(i32::MAX), Direction::NorthWest);
}

/// Where this parts company with the reference implementation, and why it is a fix: Java's `%` keeps
/// the sign, so a negative rotation matches no case there, the offset stays zero, and the tile "in
/// front" of a door comes out as the door itself.
#[test]
fn a_negative_rotation_wraps_round_rather_than_standing_still() {
    assert_eq!(Direction::from_rotation(-1), Direction::NorthWest);
    assert_eq!(Direction::from_rotation(-8), Direction::North);
    assert_eq!(Direction::from_rotation(i32::MIN), Direction::North);

    for direction in Direction::ALL {
        assert_ne!(
            direction.offset(),
            (0, 0),
            "{direction:?} must go somewhere"
        );
    }
}

#[test]
fn the_diagonals_are_the_odd_numbered_ones() {
    for direction in Direction::ALL {
        assert_eq!(direction.is_diagonal(), direction.rotation() % 2 == 1);
    }
}

#[test]
fn facing_the_other_way_twice_faces_the_first_way_again() {
    for direction in Direction::ALL {
        assert_eq!(direction.opposite().opposite(), direction);
        let (x, y) = direction.offset();
        assert_eq!(direction.opposite().offset(), (-x, -y));
    }
}

#[test]
fn every_direction_is_listed_once_in_the_order_the_client_numbers_them() {
    for (number, direction) in Direction::ALL.into_iter().enumerate() {
        assert_eq!(usize::from(direction.rotation()), number);
    }
}

#[test]
fn two_directions_are_never_more_than_a_half_turn_apart() {
    assert_eq!(Direction::North.eighths_from(Direction::North), 0);
    assert_eq!(Direction::North.eighths_from(Direction::NorthWest), 1);
    assert_eq!(Direction::NorthWest.eighths_from(Direction::North), 1);
    assert_eq!(Direction::East.eighths_from(Direction::West), 4);
}
