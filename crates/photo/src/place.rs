//! Where things are in a photo, without what they look like.

use crate::area::Corner;
use crate::number::{count, real, whole};

/// A rectangle, from its first point on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Bounds {
    pub(crate) x: i64,
    pub(crate) y: i64,
    pub(crate) width: i64,
    pub(crate) height: i64,
}

impl Bounds {
    pub(crate) fn new((x, y): (i64, i64), (width, height): (i64, i64)) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// What some corners are just within.
    pub(crate) fn round(corners: &[Corner]) -> Self {
        let least = |of: fn(&Corner) -> i32| corners.iter().map(of).min().unwrap_or(0).into();
        let most = |of: fn(&Corner) -> i32| corners.iter().map(of).max().unwrap_or(0).into();
        let (x, y): (i64, i64) = (least(|corner| corner.0), least(|corner| corner.1));
        let (right, bottom): (i64, i64) = (most(|corner| corner.0), most(|corner| corner.1));
        Self::new((x, y), (right - x, bottom - y))
    }

    pub(crate) fn right(self) -> i64 {
        self.x + self.width
    }

    pub(crate) fn bottom(self) -> i64 {
        self.y + self.height
    }

    pub(crate) fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// What is in both.
    pub(crate) fn shared(self, other: Self) -> Self {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let (right, bottom) = (
            self.right().min(other.right()),
            self.bottom().min(other.bottom()),
        );
        Self::new((x, y), (right - x, bottom - y))
    }

    pub(crate) fn meets(self, other: Self) -> bool {
        !self.is_empty() && !other.is_empty() && !self.shared(other).is_empty()
    }

    /// What both are just within.
    pub(crate) fn with(self, other: Self) -> Self {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        let (right, bottom) = (
            self.right().max(other.right()),
            self.bottom().max(other.bottom()),
        );
        Self::new((x, y), (right - x, bottom - y))
    }

    pub(crate) fn wider(self, by: i64) -> Self {
        Self::new(
            (self.x - by, self.y - by),
            (self.width + 2 * by, self.height + 2 * by),
        )
    }

    /// How far apart the middles of two are, by itself.
    pub(crate) fn distance_squared(self, other: Self) -> f64 {
        let middle = |of: Self| {
            (
                real(of.x) + real(of.width) / 2.0,
                real(of.y) + real(of.height) / 2.0,
            )
        };
        let ((x, y), (other_x, other_y)) = (middle(self), middle(other));
        (x - other_x) * (x - other_x) + (y - other_y) * (y - other_y)
    }

    /// Its lowest part, where somebody has their feet.
    pub(crate) fn feet(self) -> Self {
        if self.is_empty() {
            return self;
        }
        let y = self.y + whole((real(self.height) * 0.6).floor());
        Self::new((self.x, y), (self.width, (self.bottom() - y).max(1)))
    }

    /// Each point in it.
    pub(crate) fn points(self) -> impl Iterator<Item = (i64, i64)> {
        (self.y..self.bottom()).flat_map(move |y| (self.x..self.right()).map(move |x| (x, y)))
    }
}

/// Some points of a photo.
#[derive(Debug, Clone)]
pub(crate) struct Stencil {
    size: (i64, i64),
    points: Vec<bool>,
    /// What all of them are just within.
    pub(crate) bounds: Bounds,
}

impl Stencil {
    /// The points of a photo of this size of which this holds. There is none without any.
    pub(crate) fn of(
        size: (i64, i64),
        within: Bounds,
        is_in: impl Fn(i64, i64) -> bool,
    ) -> Option<Self> {
        let mut points = vec![false; count(size.0) * count(size.1)];
        let mut bounds: Option<Bounds> = None;
        for (x, y) in within.shared(Bounds::new((0, 0), size)).points() {
            if !is_in(x, y) {
                continue;
            }
            if let Some(point) = points.get_mut(count(y * size.0 + x)) {
                *point = true;
            }
            let own = Bounds::new((x, y), (1, 1));
            bounds = Some(bounds.map_or(own, |bounds| bounds.with(own)));
        }
        bounds.map(|bounds| Self {
            size,
            points,
            bounds,
        })
    }

    pub(crate) fn has(&self, x: i64, y: i64) -> bool {
        let is_in = (0..self.size.0).contains(&x) && (0..self.size.1).contains(&y);
        is_in && self.points.get(count(y * self.size.0 + x)) == Some(&true)
    }

    /// The same points and those that are at most so far from one of them, to a side and up or down.
    pub(crate) fn grown(&self, by: i64) -> Option<Self> {
        let all = Bounds::new((0, 0), self.size);
        let wide = Self::of(self.size, all, |x, y| {
            (x - by..=x + by).any(|x| self.has(x, y))
        })?;
        Self::of(self.size, all, |x, y| {
            (y - by..=y + by).any(|y| wide.has(x, y))
        })
    }
}
