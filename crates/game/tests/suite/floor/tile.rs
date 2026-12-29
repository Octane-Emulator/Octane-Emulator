//! One square of floor.

use polaris_game::floor::height;
use polaris_game::floor::tile::{Position, Tells, Tile, TileState};

fn open(model_height: u8) -> Tile {
    Tile::new(Position::new(1, 1), model_height, TileState::Open)
}

#[test]
fn a_new_square_sits_at_the_height_its_model_gives_it() {
    let tile = open(3);

    assert_eq!(tile.model_height(), 3);
    assert_eq!(tile.stack_height(), 3.0);
    assert!(tile.is_walkable());
    assert!(tile.allows_stacking());
}

#[test]
fn only_an_open_square_can_be_walked_on() {
    for state in [
        TileState::Open,
        TileState::Blocked,
        TileState::Invalid,
        TileState::Sit,
        TileState::Lay,
    ] {
        let tile = Tile::new(Position::new(0, 0), 0, state);
        assert_eq!(tile.is_walkable(), state == TileState::Open, "{state:?}");
    }
}

#[test]
fn a_square_that_is_not_floor_takes_nothing() {
    let mut tile = Tile::new(Position::new(0, 0), 0, TileState::Invalid);

    assert!(!tile.allows_stacking());
    tile.set_stack_height(2.0);
    assert!(
        !tile.allows_stacking(),
        "and setting a height does not change that"
    );
    assert_eq!(tile.height_code(), height::NO_TILE);
}

#[test]
fn a_height_below_zero_is_refused_and_the_square_falls_back_to_its_own_floor() {
    let mut tile = open(4);
    tile.set_stack_height(7.5);
    assert_eq!(tile.stack_height(), 7.5);
    assert!(tile.allows_stacking());

    tile.set_stack_height(-1.0);

    assert_eq!(
        tile.stack_height(),
        4.0,
        "back to the floor the model gave it"
    );
    assert!(!tile.allows_stacking());
}

/// The reference implementation refuses one height in particular, and this keeps that: it uses the
/// largest a sixteen-bit signed number can hold as a sentinel for "no height", so a real height that
/// happened to be exactly that is refused too.
#[test]
fn the_sentinel_height_is_refused_as_the_reference_implementation_refuses_it() {
    let mut tile = open(2);

    tile.set_stack_height(32767.0);

    assert_eq!(tile.stack_height(), 2.0);
    assert!(!tile.allows_stacking());
}

#[test]
fn a_square_that_takes_no_more_reads_as_blocked_at_nothing() {
    let mut tile = open(5);
    tile.refuse_stacking();

    let code = tile.height_code();

    assert!(height::is_blocked(code));
    assert_eq!(
        height::decode(code),
        0.0,
        "a blocked square is sent at height zero"
    );
}

#[test]
fn a_square_that_takes_more_reads_as_the_height_it_sits_at() {
    let mut tile = open(0);
    tile.set_stack_height(1.5);

    let code = tile.height_code();

    assert!(!height::is_blocked(code));
    assert_eq!(height::decode(code), 1.5);
}

#[test]
fn a_position_is_its_coordinates_and_nothing_else() {
    assert_eq!(Position::new(3, 4), Position::new(3, 4));
    assert_ne!(Position::new(3, 4), Position::new(4, 3));
    assert_eq!(Position::new(0, 0).distance(Position::new(3, 4)), 5.0);
}

#[test]
fn squares_touch_when_they_are_within_one_each_way() {
    let middle = Position::new(5, 5);

    assert!(middle.is_adjacent(middle), "a square touches itself");
    assert!(middle.is_adjacent(Position::new(6, 6)), "corners count");
    assert!(middle.is_adjacent(Position::new(4, 5)));
    assert!(!middle.is_adjacent(Position::new(7, 5)));
    assert!(!middle.is_adjacent(Position::new(5, 3)));
}

#[test]
fn a_hotel_may_tell_only_of_the_floor() {
    let mut tile = Tile::new(Position::new(1, 1), 3, TileState::Open);
    tile.set_stack_height(5.5);
    assert_eq!(Tells::Stacks.of(tile), height::encode(5.5, false));
    assert_eq!(Tells::Floor.of(tile), height::encode(3.0, false));
    tile.refuse_stacking();
    assert_eq!(Tells::Floor.of(tile), height::encode(3.0, false));
    let nothing = Tile::new(Position::new(1, 1), 0, TileState::Invalid);
    assert_eq!(Tells::Floor.of(nothing), 0);
}
