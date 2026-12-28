//! The squares around a spot, as somebody has drawn them.
//!
//! The client sends a drawing as a number of bits, one for each square. The first is the middle, and the
//! others go round it: one to the right, one up, two to the left, two down, three to the right.

/// How many squares a drawing is wide, and high.
const SIDE: i32 = 21;

/// How far from the middle its edges are.
const REACH: i32 = SIDE.div_euclid(2);

/// The squares of a drawing from the middle, each so far to the right and so far down of it.
fn spiral() -> impl Iterator<Item = (i32, i32)> {
    let (mut place, mut way) = ((0, 0), (1, 0));
    let legs = (1..=SIDE).flat_map(|length| [length, length]);
    let squares = legs.flat_map(move |length| {
        let leg: Vec<(i32, i32)> = (0..length)
            .map(|step| (place.0 + step * way.0, place.1 + step * way.1))
            .collect();
        place = (place.0 + length * way.0, place.1 + length * way.1);
        way = (way.1, -way.0);
        leg
    });
    squares.take_while(|&(x, y)| x.abs() <= REACH && y.abs() <= REACH)
}

/// The squares some numbers have a bit for.
pub(super) fn read(numbers: &[i32]) -> Vec<(i32, i32)> {
    let bits = numbers
        .iter()
        .flat_map(|number| (0..32).map(move |bit| (number >> bit) & 1 == 1));
    let drawn = spiral().zip(bits).filter(|&(_, is_drawn)| is_drawn);
    drawn.map(|(square, _)| square).collect()
}

/// The numbers for some squares. What is off the drawing is not on them.
pub(super) fn write(squares: &[(i32, i32)]) -> Vec<i32> {
    let bits: Vec<bool> = spiral().map(|square| squares.contains(&square)).collect();
    let number = |bits: &[bool]| {
        let drawn = (0..32).zip(bits).filter(|&(_, &is_drawn)| is_drawn);
        drawn.fold(0, |number, (bit, _)| number | (1 << bit))
    };
    bits.chunks(32).map(number).collect()
}

/// All the squares there are on a drawing, row by row.
pub(super) fn all() -> impl Iterator<Item = (i32, i32)> {
    (-REACH..=REACH).flat_map(|y| (-REACH..=REACH).map(move |x| (x, y)))
}

#[cfg(test)]
mod tests {
    use super::{all, read, spiral, write};

    #[test]
    fn a_drawing_goes_round_the_middle_until_it_has_every_square_once() {
        let first: Vec<_> = spiral().take(8).collect();
        let round = [
            (0, 0),
            (1, 0),
            (1, -1),
            (0, -1),
            (-1, -1),
            (-1, 0),
            (-1, 1),
            (0, 1),
        ];
        assert_eq!(first, round);
        let (mut squares, mut rows): (Vec<_>, Vec<_>) = (spiral().collect(), all().collect());
        assert_eq!(squares.len(), 441);
        squares.sort_unstable();
        rows.sort_unstable();
        assert_eq!(squares, rows);
    }

    #[test]
    fn what_is_drawn_is_read_back_without_what_is_off_the_edge() {
        let numbers = write(&[(0, 1), (0, 0), (11, 0), (10, 10)]);
        assert_eq!(numbers.len(), 14);
        assert_eq!(numbers.first(), Some(&0b1000_0001));
        assert_eq!(read(&numbers), [(0, 0), (0, 1), (10, 10)]);
        assert_eq!(
            read(&[i32::MIN]).len(),
            1,
            "the last bit of a number is one too"
        );
    }
}
