//! The part of a field that a team has closed in.

use std::collections::BTreeSet;

/// A square of the field, by the column and the row it is in. There may be none to the left of the first.
type Square = (i32, i32);

/// The four squares beside one.
const fn beside((x, y): Square) -> [Square; 4] {
    [(x, y - 1), (x, y + 1), (x - 1, y), (x + 1, y)]
}

/// The squares that can be reached from one without crossing what a team has locked. `None` if the edge of the field can
/// be too, or what another team has locked: they are not closed in then.
fn area(
    from: Square,
    field: &BTreeSet<Square>,
    own: &BTreeSet<Square>,
    others: &BTreeSet<Square>,
) -> Option<BTreeSet<Square>> {
    let mut area = BTreeSet::new();
    let mut ahead = vec![from];
    while let Some(square) = ahead.pop() {
        if !field.contains(&square) || others.contains(&square) {
            return None;
        }
        if !own.contains(&square) && area.insert(square) {
            ahead.extend(beside(square));
        }
    }
    Some(area)
}

/// What a team has closed in by locking a square: the largest area beside it that is closed in on all sides.
pub(super) fn closed_in(
    locked: Square,
    field: &BTreeSet<Square>,
    own: &BTreeSet<Square>,
    others: &BTreeSet<Square>,
) -> BTreeSet<Square> {
    let mut largest = BTreeSet::new();
    for side in beside(locked) {
        let area = area(side, field, own, others).unwrap_or_default();
        if area.len() > largest.len() {
            largest = area;
        }
    }
    largest
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The squares of a drawing that show one of these.
    fn squares(drawing: &[&str], which: &str) -> BTreeSet<Square> {
        let rows = (0..).zip(drawing);
        let squares = rows.flat_map(|(y, row)| {
            let columns = (0..).zip(row.chars());
            columns.filter_map(move |(x, shown)| which.contains(shown).then_some((x, y)))
        });
        squares.collect()
    }

    fn closed(drawing: &[&str], locked: Square) -> BTreeSet<Square> {
        closed_in(
            locked,
            &squares(drawing, ".#o"),
            &squares(drawing, "#"),
            &squares(drawing, "o"),
        )
    }

    #[test]
    fn a_ring_of_locked_tiles_closes_in_what_is_within() {
        let drawing = [".....", ".###.", ".#.#.", ".###.", "....."];
        assert_eq!(closed(&drawing, (2, 1)), BTreeSet::from([(2, 2)]));
    }

    #[test]
    fn a_ring_with_a_gap_closes_in_nothing() {
        let drawing = [".....", ".###.", ".#...", ".###.", "....."];
        assert!(closed(&drawing, (2, 1)).is_empty());
    }

    #[test]
    fn the_edge_of_the_field_is_a_gap() {
        let drawing = ["#.#", "###"];
        assert!(closed(&drawing, (1, 1)).is_empty());
    }

    #[test]
    fn nothing_is_closed_in_where_another_team_has_locked_a_tile() {
        let drawing = ["#####", "#.o.#", "#####"];
        assert!(closed(&drawing, (2, 0)).is_empty());
    }

    #[test]
    fn of_two_areas_only_the_larger_is_closed_in() {
        let drawing = ["######", "#.#..#", "######"];
        assert_eq!(closed(&drawing, (2, 1)), BTreeSet::from([(3, 1), (4, 1)]));
    }
}
