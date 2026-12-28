//! Drawing a picture turned, stretched or slanted.

use crate::area::Area;
use crate::ink::Ink;
use crate::number::{real, whole};
use crate::picture::Picture;

/// Where the points of a picture go: how much further right and down each next one of a row is, and of a column, and
/// where the first is.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Turn {
    pub(crate) row: (f64, f64),
    pub(crate) column: (f64, f64),
    pub(crate) start: (f64, f64),
}

/// Parts of a point, as the emulator's drawing library counts them.
const PARTS: f64 = 4_294_967_296.0;

/// The largest number that it counts so.
const FAR: f64 = 1_073_741_824.0;

impl Turn {
    /// The way back, from where a point has gone to where it was. There is none when all of them are on one line.
    fn back(self) -> Option<Self> {
        let ((right, down), (aside, below), (x, y)) = (self.row, self.column, self.start);
        let is_none = |number: f64| number == 0.0;
        let back = match (
            is_none(right) && is_none(below),
            is_none(down) && is_none(aside),
        ) {
            (false, true) => {
                if is_none(right) || is_none(below) {
                    return None;
                }
                Self {
                    row: (1.0 / right, 0.0),
                    column: (0.0, 1.0 / below),
                    start: (-x / right, -y / below),
                }
            }
            (true, false) => {
                if is_none(down) || is_none(aside) {
                    return None;
                }
                Self {
                    row: (0.0, 1.0 / aside),
                    column: (1.0 / down, 0.0),
                    start: (-y / down, -x / aside),
                }
            }
            _ => {
                let size = right * below - aside * down;
                if size.abs() <= f64::from_bits(1) {
                    return None;
                }
                Self {
                    row: (below / size, -down / size),
                    column: (-aside / size, right / size),
                    start: (
                        (aside * y - below * x) / size,
                        (down * x - right * y) / size,
                    ),
                }
            }
        };
        let numbers = [back.row, back.column, back.start];
        let is_sound = numbers.iter().all(|(x, y)| x.is_finite() && y.is_finite());
        is_sound.then_some(back)
    }

    fn apply(self, (x, y): (f64, f64)) -> (f64, f64) {
        (
            x * self.row.0 + y * self.column.0 + self.start.0,
            x * self.row.1 + y * self.column.1 + self.start.1,
        )
    }

    /// Whether the picture only goes somewhere else, and where to.
    fn moves(self) -> Option<(i64, i64)> {
        let near = |number: f64, other: f64| (number - other).abs() < 0.0001;
        let is_whole = near(self.row.0, 1.0)
            && near(self.column.1, 1.0)
            && near(self.row.1, 0.0)
            && near(self.column.0, 0.0);
        is_whole.then(|| {
            let nearest = |number: f64| whole((number + 0.5).floor());
            (nearest(self.start.0), nearest(self.start.1))
        })
    }
}

impl Picture {
    /// Draws a picture turned, where there is to be something of it.
    pub(crate) fn draw_turned(&mut self, picture: &Self, turn: Turn, within: &Area, ink: Ink) {
        if let Some(to) = turn.moves() {
            return self.draw_within(picture, to, within, ink);
        }
        let Some(back) = turn.back() else {
            return;
        };
        let (width, height) = picture.size();
        let corners = [
            (0.0, 0.0),
            (real(width), 0.0),
            (0.0, real(height)),
            (real(width), real(height)),
        ]
        .map(|corner| turn.apply(corner));
        let reach = |of: fn(&(f64, f64)) -> f64| {
            let least = corners.iter().map(of).fold(f64::INFINITY, f64::min);
            let most = corners.iter().map(of).fold(f64::NEG_INFINITY, f64::max);
            whole(least.floor())..whole(most.ceil())
        };
        let (across, down) = (reach(|corner| corner.0), reach(|corner| corner.1));
        // It is counted from the first point there is something of, and rounded on the way from there.
        let seen = within.bounds();
        let left = across.start.max(seen.x);
        let top = down.start.max(seen.y);
        let (right, bottom) = (across.end.min(seen.right()), down.end.min(seen.bottom()));

        let start = back.apply((real(left) + 0.5, real(top) + 0.5));
        let last = |(x, y): (f64, f64)| {
            let (columns, rows) = (real(right - left), real(bottom - top));
            (
                x + columns * back.row.0.abs() + rows * back.column.0.abs(),
                y + columns * back.row.1.abs() + rows * back.column.1.abs(),
            )
        };
        let (x, y) = last((start.0.abs(), start.1.abs()));
        let is_near = x < FAR && y < FAR;
        let parts = |(x, y): (f64, f64)| (whole(x * PARTS), whole(y * PARTS));
        let ((x, y), row, column) = (parts(start), parts(back.row), parts(back.column));
        let from = |to: (i64, i64)| {
            if is_near {
                let (columns, rows) = (to.0 - left, to.1 - top);
                (
                    (x + columns * row.0 + rows * column.0) >> 32,
                    (y + columns * row.1 + rows * column.1) >> 32,
                )
            } else {
                let (x, y) = back.apply((real(to.0) + 0.5, real(to.1) + 0.5));
                (whole(x.floor()), whole(y.floor()))
            }
        };
        for (y, span) in within.spans() {
            if !(top..bottom).contains(&y) {
                continue;
            }
            for x in span.start.max(left)..span.end.min(right) {
                let (column, row) = from((x, y));
                if let (Some(above), Some(below)) = (picture.at(column, row), self.at_mut(x, y)) {
                    *below = ink.lay_turned(above, *below);
                }
            }
        }
    }
}
