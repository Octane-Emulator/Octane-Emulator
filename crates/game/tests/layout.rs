//! Reading a room's model into a floor.
//!
//! Unlike the stacking height code, this is not held to a running oracle: the reference
//! implementation's parse sits inside a class that reaches for the emulator's configuration, its
//! room, its pathfinder and its item graph, so there is nothing small enough to vendor and compile
//! the way `StackHeightCode` was. What there is instead is its data — the models it ships, in
//! `shipped/mod.rs` — and between them they reach every branch of the parse, quirks included.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod shipped;

use polaris_game::direction::Direction;
use polaris_game::layout::{LayoutError, MAX_SIDE};
use polaris_game::{Layout, Position, TileState};

fn parse(model: shipped::Model) -> Layout {
    let (name, door_x, door_y, door_direction, heightmap) = model;
    Layout::parse(heightmap, door_x, door_y, door_direction)
        .unwrap_or_else(|error| panic!("{name}: {error}"))
}

#[test]
fn every_shipped_model_parses_to_the_floor_it_describes() {
    // Width, length and the number of squares read one by one, worked out from the models
    // themselves and from the reference implementation's parse.
    let expected = [
        ("model_s", 6, 8, 48),
        ("custom_model", 29, 13, 377),
        ("cinema_a", 24, 29, 696),
        ("the_den", 16, 46, 720),
        ("model_1", 34, 49, 1666),
        ("model_0", 69, 10, 690),
    ];

    for (model, (name, width, length, squares)) in shipped::ALL.iter().zip(expected) {
        assert_eq!(
            model.0, name,
            "the fixtures are in a different order than expected"
        );
        let layout = parse(*model);

        assert_eq!(layout.width(), width, "{name}: width");
        assert_eq!(layout.length(), length, "{name}: length");
        assert_eq!(layout.squares(), squares, "{name}: squares read one by one");
        assert_eq!(
            layout.tiles().count(),
            usize::from(width) * usize::from(length),
            "{name}: every square in the rectangle has a tile"
        );
    }
}

/// `the_den` has one row of twenty where the other forty-five are sixteen. The reference
/// implementation cannot read such a row square by square, so the whole row is no floor at all —
/// and it counts none of it, which is why 46 rows of 16 come to 720 squares rather than 736.
#[test]
fn a_row_of_the_wrong_length_is_no_floor_at_all() {
    let layout = parse(shipped::THE_DEN);

    for x in 0..layout.width() {
        let tile = layout
            .tile(Position::new(x, 23))
            .expect("the row is in the floor");
        assert_eq!(tile.state(), TileState::Invalid, "the_den ({x}, 23)");
        assert!(!tile.is_walkable());
    }

    assert_eq!(
        layout.squares(),
        45 * 16,
        "the unreadable row counts for nothing"
    );

    // The rows either side are read as written: row 22 is `xxx00xxxxxxxxxxx`, so the door at (3, 22)
    // is floor, and row 24 is floor all the way across. The hole therefore cuts the door's end of
    // the room off from the other end -- a consequence of the shipped data, not of reading it.
    assert_eq!(
        layout.tile(Position::new(3, 22)).map(|tile| tile.state()),
        Some(TileState::Open),
        "the door's own square"
    );
    assert_eq!(
        layout.tile(Position::new(0, 22)).map(|tile| tile.state()),
        Some(TileState::Invalid),
        "and the wall beside it"
    );
    assert_eq!(
        layout.tile(Position::new(0, 24)).map(|tile| tile.state()),
        Some(TileState::Open),
        "the row past the hole is ordinary floor"
    );
}

/// And why that row cannot be read: it holds bytes below a space. This is shipped data, not a case
/// invented to be awkward — a hotel running the reference implementation has it today, and works
/// only because the whole row is thrown away.
#[test]
fn the_unreadable_row_holds_bytes_below_a_space() {
    let (_, _, _, _, heightmap) = shipped::THE_DEN;
    // Line feeds go first, as the parse does, or every row but the first would carry one.
    let flattened: String = heightmap.chars().filter(|&c| c != '\n').collect();
    let rows: Vec<&str> = flattened.split('\r').collect();
    let row = rows.get(23).copied().expect("the row is there");

    assert_eq!(
        row.chars().count(),
        20,
        "twenty, where the rest are sixteen"
    );
    assert!(
        row.chars().any(|c| c < ' '),
        "the row is expected to hold control bytes: {row:?}"
    );
}

/// `model_1` uses letters, which are ten plus their place in the alphabet, so its door at height
/// `a` is height ten.
#[test]
fn letters_are_heights_above_nine() {
    let layout = parse(shipped::MODEL_1);

    assert_eq!(layout.door(), Position::new(0, 10));
    assert_eq!(layout.door_height(), 10, "`a` is ten");

    let highest = layout
        .tiles()
        .map(|tile| tile.model_height())
        .max()
        .expect("the floor has tiles");
    assert_eq!(highest, 15, "`f` is fifteen");
}

/// A door takes the height of the square in front of it, which is what makes a door set into a wall
/// stand level with the room rather than with the wall.
#[test]
fn a_door_takes_the_height_of_the_square_in_front_of_it() {
    let layout = parse(shipped::CINEMA_A);

    assert_eq!(layout.door(), Position::new(20, 27));
    assert_eq!(layout.door_direction(), Direction::North);
    let front = layout
        .tile_in_front(layout.door(), Direction::North)
        .expect("the square in front is on the floor");
    assert_eq!(layout.door_height(), front.model_height());
    assert_eq!(
        layout.tile(layout.door()).map(|tile| tile.state()),
        Some(TileState::Open),
        "and the door is opened when the two differed"
    );
}

/// `custom_model` is the other branch: its door is on a square that is not floor, and so is the
/// square in front of it, so nothing is corrected and the door stays what the model said. Rooms
/// built on this model are expected to set their own door.
#[test]
fn a_door_whose_front_is_not_floor_is_left_as_the_model_wrote_it() {
    let layout = parse(shipped::CUSTOM_MODEL);

    assert_eq!(layout.door(), Position::new(0, 0));
    assert_eq!(
        layout.tile(layout.door()).map(|tile| tile.state()),
        Some(TileState::Invalid),
        "it is not opened, because there is nothing in front to take a height from"
    );
    assert_eq!(layout.door_height(), 0);
}

/// Nothing may be stacked on a door, whatever else happens to it.
#[test]
fn a_door_takes_nothing_stacked_on_it() {
    for model in shipped::ALL {
        let layout = parse(*model);
        let door = layout
            .tile(layout.door())
            .expect("the door is on the floor");

        assert!(
            !door.allows_stacking(),
            "{}: the door takes a stack",
            model.0
        );
    }
}

#[test]
fn a_model_with_no_floor_in_it_is_refused() {
    assert_eq!(Layout::parse("", 0, 0, 2), Err(LayoutError::Empty));
    assert_eq!(Layout::parse("\r\r\r", 0, 0, 2), Err(LayoutError::Empty));
    assert_eq!(Layout::parse("\n", 0, 0, 2), Err(LayoutError::Empty));
}

#[test]
fn a_model_too_large_to_be_a_mistake_is_refused() {
    let wide = "0".repeat(MAX_SIDE + 1);

    assert_eq!(
        Layout::parse(&wide, 0, 0, 2),
        Err(LayoutError::TooLarge {
            width: MAX_SIDE + 1,
            length: 1
        })
    );
}

/// A model written with a separator after its last row describes the same floor as one written
/// without, because Java's own `split` drops the empty strings at the end and this drops them too.
#[test]
fn a_separator_after_the_last_row_adds_no_row() {
    let plain = Layout::parse("000\r000", 0, 0, 2).expect("a floor");
    let trailing = Layout::parse("000\r000\r\n", 0, 0, 2).expect("a floor");

    assert_eq!(plain.length(), 2);
    assert_eq!(trailing.length(), 2);
    assert_eq!(plain, trailing);
}

/// A door outside the model falls back to the first square that is floor, read row by row.
#[test]
fn a_door_outside_the_model_falls_back_to_the_first_square_of_floor() {
    let layout = Layout::parse("xxx\rx5x\rxxx", 99, 99, 2).expect("a floor");

    assert_eq!(layout.door(), Position::new(1, 1));
    assert_eq!(layout.door_height(), 5);
}

#[test]
fn a_model_of_nothing_but_wall_with_its_door_outside_it_is_refused() {
    assert_eq!(
        Layout::parse("xxx\rxxx", -1, -1, 2),
        Err(LayoutError::NoDoor)
    );
}

/// A door inside the model is taken as it stands, even onto a square that is not floor — which is
/// what `custom_model` relies on.
#[test]
fn a_door_inside_the_model_is_taken_as_it_stands() {
    let layout = Layout::parse("x00\r000", 0, 0, 2).expect("a floor");

    assert_eq!(layout.door(), Position::new(0, 0));
    // The square in front is floor at height 0 and the states differ, so it is opened.
    assert_eq!(
        layout.tile(layout.door()).map(|tile| tile.state()),
        Some(TileState::Open)
    );
}

#[test]
fn a_blank_square_is_floor_at_height_zero() {
    let layout = Layout::parse("0 0\r000", 0, 1, 0).expect("a floor");
    let blank = layout
        .tile(Position::new(1, 0))
        .expect("the square is there");

    assert_eq!(blank.state(), TileState::Open);
    assert_eq!(blank.model_height(), 0);
}

/// The quirk nobody would guess: a character that is neither a digit nor a letter comes out at
/// height nine, because the reference implementation adds ten to its place in the alphabet and a
/// character that has no place in it has place minus one.
#[test]
fn a_character_that_is_not_a_height_comes_out_at_nine() {
    let layout = Layout::parse("0?0\r000", 0, 1, 0).expect("a floor");
    let odd = layout
        .tile(Position::new(1, 0))
        .expect("the square is there");

    assert_eq!(odd.model_height(), 9, "ten plus minus one");
    assert_eq!(odd.state(), TileState::Open);
}

#[test]
fn a_capital_letter_reads_as_the_small_one() {
    let upper = Layout::parse("0B0\r000", 0, 1, 0).expect("a floor");
    let lower = Layout::parse("0b0\r000", 0, 1, 0).expect("a floor");

    assert_eq!(upper, lower);
    assert_eq!(
        upper
            .tile(Position::new(1, 0))
            .map(|tile| tile.model_height()),
        Some(11)
    );
}

#[test]
fn a_step_that_leaves_the_floor_lands_nowhere() {
    let layout = Layout::parse("000\r000\r000", 1, 1, 2).expect("a floor");
    let corner = Position::new(0, 0);

    assert_eq!(layout.step(corner, Direction::North, 0), None);
    assert_eq!(layout.step(corner, Direction::West, 0), None);
    assert_eq!(
        layout.step(corner, Direction::SouthEast, 0),
        Some(Position::new(1, 1))
    );
    assert_eq!(
        layout.step(corner, Direction::East, 1),
        Some(Position::new(2, 0)),
        "an offset of one skips a square"
    );
    assert_eq!(layout.step(corner, Direction::East, 2), None);
    assert_eq!(
        layout.step(corner, Direction::East, u32::MAX),
        None,
        "a step far beyond the floor lands nowhere rather than wrapping round"
    );
}

#[test]
fn the_floor_knows_what_it_holds() {
    let layout = Layout::parse("000\r000", 0, 0, 2).expect("a floor");

    assert!(layout.holds(Position::new(2, 1)));
    assert!(!layout.holds(Position::new(3, 1)));
    assert!(!layout.holds(Position::new(2, 2)));
    assert!(layout.tile(Position::new(3, 0)).is_none());
}
