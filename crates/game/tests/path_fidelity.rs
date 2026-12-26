//! Paths, held to the reference implementation's own search.
//!
//! `tests/golden/path-oracle.txt` holds rooms made up at random and the paths the emulator's own
//! `GridSearch`, vendored unmodified, finds across them: walls, seats, steps, people standing about,
//! squares the walker may override, and every combination of the room's settings. Regenerate it with
//! `tools/java-oracle/regenerate.sh`; CI does, and fails on any difference.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use polaris_game::{Ending, Grid, Position, Rules, Search, Tile, TileState};

const GOLDEN: &str = include_str!("golden/path-oracle.txt");

/// A room as the golden file writes it.
struct Room {
    width: u16,
    length: u16,
    squares: Vec<Square>,
}

struct Square {
    tile: Tile,
    is_occupied: bool,
    may_override: bool,
}

impl Room {
    fn square(&self, position: Position) -> Option<&Square> {
        (position.x < self.width)
            .then(|| usize::from(position.y) * usize::from(self.width) + usize::from(position.x))
            .and_then(|index| self.squares.get(index))
    }
}

impl Grid for Room {
    fn width(&self) -> u16 {
        self.width
    }

    fn length(&self) -> u16 {
        self.length
    }

    fn tile(&self, position: Position) -> Option<&Tile> {
        self.square(position).map(|square| &square.tile)
    }

    fn is_occupied(&self, position: Position) -> bool {
        self.square(position)
            .is_some_and(|square| square.is_occupied)
    }

    fn may_override(&self, position: Position) -> bool {
        self.square(position)
            .is_some_and(|square| square.may_override)
    }
}

fn position(text: &str) -> Position {
    let (x, y) = text.split_once(',').expect("a position");
    Position::new(x.parse().expect("an x"), y.parse().expect("a y"))
}

fn path(text: &str) -> Vec<Position> {
    if text == "-" {
        return Vec::new();
    }
    text.split(';').map(position).collect()
}

fn squares(text: &str, width: u16) -> Vec<Square> {
    let characters: Vec<char> = text.chars().collect();

    characters
        .chunks(3)
        .zip(0_u16..)
        .map(|(square, index)| {
            let [state, halves, mark] = square else {
                panic!("a square is three characters: {square:?}");
            };
            let state = match state {
                'o' => TileState::Open,
                'b' => TileState::Blocked,
                'i' => TileState::Invalid,
                's' => TileState::Sit,
                'l' => TileState::Lay,
                other => panic!("no such state: {other}"),
            };
            let halves = halves.to_digit(10).expect("a height");
            let mut tile = Tile::new(
                Position::new(index % width, index.div_euclid(width)),
                0,
                state,
            );
            tile.set_stack_height(f64::from(halves) * 0.5);

            Square {
                tile,
                is_occupied: matches!(mark, 'u' | 'x'),
                may_override: matches!(mark, 'v' | 'x'),
            }
        })
        .collect()
}

#[test]
fn every_path_is_the_one_the_java_oracle_found() {
    // One pathfinder for all of them, so rooms of every size also follow one another through it.
    let mut search = Search::new();
    let (mut rooms, mut found) = (0, 0);

    for line in GOLDEN.lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<&str> = line.split('\t').collect();
        let [
            name,
            width,
            length,
            flags,
            step,
            door,
            start,
            target,
            floor,
            onto,
            beside,
        ] = fields[..]
        else {
            panic!("a line of {} fields: {line}", fields.len());
        };
        let width = width.parse().expect("a width");
        let room = Room {
            width,
            length: length.parse().expect("a length"),
            squares: squares(floor, width),
        };
        let rules = Rules {
            max_step_height: step.parse().expect("a step height"),
            allow_falling: flags.contains('f'),
            diagonals: flags.contains('d'),
            retro_diagonals: flags.contains('r'),
            door: (door != "-").then(|| position(door)),
            allow_walkthrough: flags.contains('w'),
            approach_occupied: true,
        };
        let (start, target) = (position(start), position(target));

        for (ending, expected) in [(Ending::OnTarget, onto), (Ending::BesideTarget, beside)] {
            let expected = path(expected);
            assert_eq!(
                search.find(&room, &rules, start, target, ending),
                expected,
                "{name}, {ending:?}, from {start:?} to {target:?} by {rules:?}"
            );
            found += usize::from(!expected.is_empty());
        }
        rooms += 1;
    }

    assert!(rooms >= 600, "only {rooms} rooms were compared");
    assert!(found >= 600, "only {found} of the paths lead anywhere");
}
