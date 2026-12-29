//! The ways furniture finds to people and to other furniture, held to those the emulator's own class found on floors
//! at random.
//!
//! Each line of `tests/golden/furniture_ways.txt` is one: the floor, whose rows have a `/` between them; how many
//! squares the piece covers, and the one it is on; the square of where it goes, how many that covers, and whether it
//! is a person; how many steps it takes at most; how much work it was to find the way; and the squares it goes to. A
//! square of the floor is a digit for how high it is, or, if the piece cannot be on it, the letter in the same place.

use polaris_game::furniture::wired::{Destination, Route, Terrain};

const GOLDEN: &str = include_str!("../../golden/furniture_ways.txt");

/// How high a square is by its digit.
const HEIGHTS: [f64; 10] = [0.0, 0.4, 0.5, 0.8, 0.9, 1.0, 1.1, 1.7, 3.0, 7.25];

struct Floor {
    rows: Vec<Vec<u8>>,
    size: (i32, i32),
}

impl Floor {
    fn under(&self, (x, y): (i32, i32)) -> impl Iterator<Item = Option<u8>> {
        let squares =
            (x..x + self.size.0).flat_map(move |x| (y..y + self.size.1).map(move |y| (x, y)));
        squares.map(|(x, y)| {
            let row = self.rows.get(usize::try_from(y).ok()?)?;
            row.get(usize::try_from(x).ok()?).copied()
        })
    }
}

impl Terrain for Floor {
    fn fits(&self, square: (i32, i32)) -> bool {
        let mut squares = self.under(square);
        squares.all(|sign| sign.is_some_and(|sign| sign.is_ascii_digit()))
    }

    fn height(&self, square: (i32, i32)) -> f64 {
        let heights = self.under(square).flatten().map(|sign| {
            let first = if sign.is_ascii_digit() { b'0' } else { b'a' };
            HEIGHTS[usize::from(sign - first)]
        });
        heights.fold(0.0, f64::max)
    }
}

fn pair(text: &str) -> (i32, i32) {
    let (one, other) = text.split_once([',', 'x']).unwrap();
    (one.parse().unwrap(), other.parse().unwrap())
}

#[test]
fn furniture_finds_the_same_ways() {
    let mut found = 0;
    for line in GOLDEN.lines().filter(|line| !line.starts_with('#')) {
        let words: Vec<&str> = line.split(' ').collect();
        let [
            floor,
            size,
            from,
            to,
            covers,
            person,
            steps,
            work,
            ways @ ..,
        ] = &*words
        else {
            panic!("no way: {line}");
        };
        let floor = Floor {
            rows: floor.split('/').map(|row| row.bytes().collect()).collect(),
            size: pair(size),
        };
        let extent = [floor.rows[0].len(), floor.rows.len()];
        let [columns, rows] = extent.map(|count| i32::try_from(count).unwrap());
        let to = Destination {
            square: pair(to),
            size: pair(covers),
            is_person: *person == "1",
        };
        let mut route = Route::new(&floor, (columns, rows), floor.size, to);
        let way = route.walk(pair(from), steps.parse().unwrap());
        let theirs: Vec<(i32, i32)> = ways.iter().map(|square| pair(square)).collect();
        assert_eq!(way, theirs, "{line}");
        assert_eq!(route.work().to_string(), *work, "{line}");
        found += usize::from(!way.is_empty());
    }
    assert!(found > 100, "there are only {found} ways");
}
