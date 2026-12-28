//! Which points of a picture lie within four corners.
//!
//! Corners are where lines between points cross, so that nothing lies exactly on an edge of its own. A point belongs to
//! whatever its middle is in. Where an edge passes a middle, the rounding of the emulator's drawing library decides,
//! and so an edge is followed here in the same steps.

use std::ops::Range;

use crate::number::{real, single, whole};
use crate::place::Bounds;

/// Where something is, from the left and from the top.
pub(crate) type Corner = (i32, i32);

/// The part of a picture within some corners: in each row, from where to where.
#[derive(Debug, Default)]
pub(crate) struct Area {
    rows: Vec<(i64, Vec<Range<i64>>)>,
}

impl Area {
    /// What lies within lines from each corner to the next, in a picture of this size.
    pub(crate) fn within(corners: &[Corner], (width, height): (i64, i64)) -> Self {
        let next = corners.iter().cycle().skip(1);
        let edges = corners.iter().zip(next);
        let edges: Vec<Edge> = edges
            .filter_map(|(&from, &to)| Edge::new(from, to))
            .collect();
        let top = edges.iter().map(|edge| edge.top).min().unwrap_or(0);
        let bottom = edges.iter().map(|edge| edge.bottom).max().unwrap_or(0);
        let rows = (top.max(0)..bottom.min(height)).map(|y| {
            let mut crossings: Vec<i64> = edges.iter().filter_map(|edge| edge.at(y)).collect();
            crossings.sort_unstable();
            let (pairs, _) = crossings.as_chunks::<2>();
            let spans = pairs
                .iter()
                .map(|&[from, to]| from.max(0)..to.min(width))
                .filter(|span| !span.is_empty());
            (y, spans.collect())
        });
        Self {
            rows: rows.collect(),
        }
    }

    /// All of a picture of this size.
    pub(crate) fn all((width, height): (i64, i64)) -> Self {
        #[expect(clippy::single_range_in_vec_init, reason = "it is one span")]
        let rows = (0..height).map(|y| (y, vec![0..width]));
        Self {
            rows: rows.collect(),
        }
    }

    /// What all of it is just within.
    pub(crate) fn bounds(&self) -> Bounds {
        let spans = self.spans().map(|(y, span)| {
            let width = span.end - span.start;
            Bounds::new((span.start, y), (width, 1))
        });
        spans.reduce(Bounds::with).unwrap_or_default()
    }

    /// Each stretch of it in one row, with the row.
    pub(crate) fn spans(&self) -> impl Iterator<Item = (i64, Range<i64>)> {
        let rows = self.rows.iter();
        rows.flat_map(|(y, spans)| spans.iter().map(|span| (*y, span.clone())))
    }
}

/// How finely the steps along an edge are counted.
const STEPS: i64 = 0x7fff_ffff;

/// A line between two corners, from the top down.
#[derive(Debug)]
struct Edge {
    top: i64,
    bottom: i64,
    /// The first point right of it in its first row, and how far past the edge that is, in [`STEPS`].
    x: i64,
    past: i64,
    /// How much further right it is in each next row.
    aside: i64,
    aside_past: i64,
}

impl Edge {
    fn new(from: Corner, to: Corner) -> Option<Self> {
        let ((left, top), (right, bottom)) = if from.1 <= to.1 {
            (from, to)
        } else {
            (to, from)
        };
        if top == bottom {
            return None;
        }
        let near = |number: i32| single(f64::from(number));
        let (start, high, end, low) = (near(left), near(top), near(right), near(bottom));
        let (across, down) = (end - start, low - high);
        let slope = f64::from(across / down);
        let start = start + 0.5 * across / down;
        let first = (start - 0.5).ceil();
        let part = |share: f64| whole(share * real(STEPS));
        Some(Self {
            top: top.into(),
            bottom: bottom.into(),
            x: whole(first.into()),
            past: part((start - (first - 0.5)).into()),
            aside: whole(slope.floor()),
            aside_past: part(slope - slope.floor()),
        })
    }

    /// The first point right of it in a row.
    fn at(&self, y: i64) -> Option<i64> {
        if !(self.top..self.bottom).contains(&y) {
            return None;
        }
        let rows = y - self.top;
        let past = self.past + rows * self.aside_past;
        Some(self.x + rows * self.aside + (past >> 31))
    }
}

/// Whether a place lies within some corners. This is asked apart from drawing, and answers a little otherwise on an edge.
pub(crate) fn holds(corners: &[Corner], x: f64, y: f64) -> bool {
    let mut last = corners.last().copied().unwrap_or_default();
    let mut is_within = false;
    for &corner in corners {
        let (from, to) = (last, corner);
        last = corner;
        let ((upper_x, upper_y), (lower_x, lower_y)) = if to.1 < from.1 {
            (to, from)
        } else {
            (from, to)
        };
        let [upper_x, upper_y, lower_x, lower_y] =
            [upper_x, upper_y, lower_x, lower_y].map(f64::from);
        if y < upper_y || y >= lower_y || x >= upper_x.max(lower_x) {
            continue;
        }
        let across = (y - upper_y) / (lower_y - upper_y) * (lower_x - upper_x);
        if x < upper_x.min(lower_x) || x - upper_x < across {
            is_within = !is_within;
        }
    }
    is_within
}
