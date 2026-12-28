//! Drawing what is flat: walls, floors, and what one sees through windows.

use std::sync::Arc;

use polaris_badge::Pixel;

use crate::area::{Area, Corner};
use crate::ink::Ink;
use crate::loader::Loader;
use crate::number::{byte, count, real};
use crate::picture::Picture;
use crate::place::Bounds;
use crate::scene::{Mask, Plane};
use crate::turn::Turn;
use crate::{Brief, Late};

/// The plane that is all there is behind a room, if there is one.
pub(crate) fn backdrop(planes: &[Plane], size: (i64, i64)) -> Option<&Plane> {
    let first = planes.first()?;
    let bounds = Bounds::round(&first.corners?);
    let is_all = bounds.x <= 0
        && bounds.y <= 0
        && bounds.width >= size.0
        && bounds.height >= size.1
        && !first.is_wall()
        && !first.is_floor();
    is_all.then_some(first)
}

/// Whether a plane is a part of what one sees through the windows of a wall. A client says that with planes that have the
/// corners of the wall and lie just behind it, one after another. One that is of one colour is only known by that.
pub(crate) fn is_view(plane: &Plane, planes: &[Plane]) -> bool {
    if plane.is_wall() || plane.is_floor() {
        return false;
    }
    let mut walls = planes.iter().filter(|wall| wall.is_wall());
    plane.is_landscape() || plane.columns.is_empty() && walls.any(|wall| is_behind(plane, wall))
}

fn is_behind(plane: &Plane, wall: &Plane) -> bool {
    plane.depth > wall.depth && plane.corners.is_some() && plane.corners == wall.corners
}

/// What one sees through the windows of a wall, from the back.
pub(crate) fn views<'a>(wall: &Plane, planes: &'a [Plane]) -> Vec<&'a Plane> {
    let views = planes
        .iter()
        .filter(|plane| is_behind(plane, wall) && is_view(plane, planes));
    let mut views: Vec<&Plane> = views.collect();
    views.sort_by(|one, other| other.depth.total_cmp(&one.depth));
    views
}

/// Draws a plane.
pub(crate) fn draw(
    plane: &Plane,
    canvas: &mut Picture,
    loader: &mut Loader<'_>,
    brief: &Brief<'_>,
) -> Result<(), Late> {
    let Some(outline) = plane.outline() else {
        return Ok(());
    };
    let area = Area::within(&outline, canvas.size());
    let [red, green, blue] = colour(plane, loader, brief);
    let colour = [red, green, blue, u8::MAX];
    let Some(texture) = texture(plane, loader, brief)? else {
        canvas.fill(&area, colour);
        return Ok(());
    };
    // The layers of a view show those behind them, and so does a floor with a hole in it.
    let is_filled = !plane.is_landscape() && (plane.is_wall() || plane.masks.is_empty());
    if is_filled {
        canvas.fill(&area, colour);
    }
    if let Some(turn) = turn(plane, &texture) {
        canvas.draw_turned(&texture, turn, &area, Ink::PLAIN);
    }
    Ok(())
}

/// The colour of a plane. A hotel can have its own for the wallpaper of a room.
fn colour(plane: &Plane, loader: &Loader<'_>, brief: &Brief<'_>) -> [u8; 3] {
    let own = plane.is_wall().then(|| loader.assets.wall(brief.wallpaper));
    own.flatten().unwrap_or(plane.colour)
}

/// Where a texture goes, so that its sides are those of the plane.
pub(crate) fn turn(plane: &Plane, texture: &Picture) -> Option<Turn> {
    let [start, wide, high, _] = plane.corners?;
    let (width, height) = texture.size();
    let step = |to: i32, from: i32, steps: i64| real(i64::from(to) - i64::from(from)) / real(steps);
    Some(Turn {
        row: (step(wide.0, start.0, width), step(wide.1, start.1, width)),
        column: (step(high.0, start.0, height), step(high.1, start.1, height)),
        start: (start.0.into(), start.1.into()),
    })
}

/// How large what is on a plane is, before it is turned.
fn size(plane: &Plane, [start, wide, high, _]: [Corner; 4]) -> (i64, i64) {
    let apart = |one: i32, other: i32| (i64::from(one) - i64::from(other)).abs();
    let width = apart(start.0, wide.0).max(1);
    let down = apart(start.1, high.1);
    let height = if plane.is_wall() || plane.is_landscape() {
        down
    } else {
        // The edge of a floor may go straight down.
        down.max(apart(start.0, high.0))
    };
    (width, height.max(1))
}

/// What is on a plane, the right way round, with holes where it has some. There may be nothing.
pub(crate) fn texture(
    plane: &Plane,
    loader: &mut Loader<'_>,
    brief: &Brief<'_>,
) -> Result<Option<Picture>, Late> {
    let Some(corners) = plane.corners else {
        return Ok(None);
    };
    let (width, height) = size(plane, corners);
    if plane.columns.is_empty() || width.saturating_mul(height) > brief.largest_texture {
        return Ok(None);
    }
    let tint = colour(plane, loader, brief);
    let mut texture = Picture::blank((width, height));
    let mut columns = Vec::new();
    let mut x = 0;
    for cells in &plane.columns {
        loader.check()?;
        let Some(column) = Column::new(cells, tint, loader)? else {
            continue;
        };
        if x < width {
            let picture = column.draw((width - x, height), plane.is_bottom_aligned);
            texture.copy(&picture, (x, 0));
        }
        x += column.width;
        columns.push(column);
        if x >= width {
            break;
        }
    }
    if columns.is_empty() {
        return Ok(None);
    }
    // Once more from the first when there is room left.
    let whole = x;
    for row in texture.points.chunks_exact_mut(count(width)) {
        if whole >= width {
            break;
        }
        let (own, rest) = row.split_at_mut(count(whole));
        for (point, &same) in rest.iter_mut().zip(own.iter().cycle()) {
            *point = same;
        }
    }
    for mask in &plane.masks {
        cut(&mut texture, mask, loader)?;
    }
    // The emulator has walls mirrored and upside down, and the holes in them as well.
    if plane.is_wall() || plane.is_landscape() {
        texture.points.reverse();
    }
    Ok(Some(texture))
}

/// Drawings below each other.
struct Column {
    cells: Vec<Picture>,
    width: i64,
    /// It begins again when there is room left.
    is_repeated: bool,
}

impl Column {
    fn new(names: &[String], tint: [u8; 3], loader: &mut Loader<'_>) -> Result<Option<Self>, Late> {
        let mut cells = Vec::new();
        for name in names.iter().filter(|name| !name.is_empty()) {
            if let Some(cell) = loader.picture(name)? {
                cells.push(tinted(&cell, tint));
            }
        }
        let width = cells.iter().map(|cell| cell.size().0).max().unwrap_or(0);
        Ok((width > 0).then_some(Self {
            cells,
            width,
            is_repeated: names.iter().all(|name| !name.is_empty()),
        }))
    }

    /// As much of it as there is room for.
    fn draw(&self, (width, height): (i64, i64), is_bottom_aligned: bool) -> Picture {
        let mut picture = Picture::blank((self.width.min(width), height));
        let own: i64 = self.cells.iter().map(|cell| cell.size().1).sum();
        let own = if self.is_repeated {
            height
        } else {
            own.max(1).min(height)
        };
        let mut y = if is_bottom_aligned { height - own } else { 0 };
        let end = y + own;
        let is_long = self.cells.iter().any(|cell| cell.size().1 > 0);
        // One that ends has its first drawing only, as the emulator has it.
        let most = if self.is_repeated { usize::MAX } else { 1 };
        for cell in self.cells.iter().cycle().take(most) {
            if y >= end || !is_long {
                break;
            }
            let (cell_width, cell_height) = cell.size();
            picture.draw(cell, ((self.width - cell_width) >> 1, y), Ink::PLAIN);
            y += cell_height;
        }
        picture
    }
}

/// A drawing in the shade of a wall. Rounding is not cutting off here, unlike with sprites.
fn tinted(picture: &Arc<Picture>, tint: [u8; 3]) -> Picture {
    let [red, green, blue] = tint.map(|tint| f32::from(tint) / 255.0);
    let points = picture.points.iter().map(|&point: &Pixel| match point {
        [.., 0] => [0; 4],
        [own_red, own_green, own_blue, alpha] => [
            byte(f32::from(own_red) * red),
            byte(f32::from(own_green) * green),
            byte(f32::from(own_blue) * blue),
            alpha,
        ],
    });
    picture.with(points.collect())
}

/// Makes a hole in what is on a plane.
fn cut(texture: &mut Picture, mask: &Mask, loader: &mut Loader<'_>) -> Result<(), Late> {
    loader.check()?;
    let Some(hole) = loader.assets.picture(&mask.name) else {
        return Ok(());
    };
    let (width, height) = hole.size();
    let (left, top) = (i64::from(mask.at.0), i64::from(mask.at.1));
    let place = Bounds::new((left, top), (width, height));
    let seen = place.shared(Bounds::new((0, 0), texture.size()));
    for (x, y) in seen.points() {
        let (mut from_x, mut from_y) = (x - left, y - top);
        if mask.is_mirrored {
            from_x = width - 1 - from_x;
        }
        if mask.is_upside_down {
            from_y = height - 1 - from_y;
        }
        let is_hole = hole.at(from_x, from_y).is_some_and(|[.., alpha]| alpha > 0);
        if let Some(point) = texture.at_mut(x, y).filter(|_| is_hole) {
            *point = [0; 4];
        }
    }
    Ok(())
}
