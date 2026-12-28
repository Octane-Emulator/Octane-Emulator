//! Doors and windows: what one sees through the holes in a wall.
//!
//! Things are drawn from the back to the front. That does not do for whoever stands in a doorway, who is behind the wall
//! and wider than the door. So a wall with holes is drawn once more after everything else, and what is behind it only
//! within the holes.

use crate::area::{Area, holds};
use crate::ink::Ink;
use crate::loader::Loader;
use crate::picture::Picture;
use crate::place::{Bounds, Stencil};
use crate::scene::{Plane, Scene, Sprite};
use crate::{Brief, Late, wall};

/// How much nearer than whoever is furthest away somebody may be to stand in the same doorway.
const SAME_DOORWAY: f64 = 0.5;

/// How much being further away counts when it is found out whom a drawing belongs to.
const DEPTH: f64 = 64.0;

/// How far from a doorway one can be to stand in it.
const REACH: i64 = 32;

/// How far from what is before a doorway nothing is seen of whoever stands in it.
const MARGIN: i64 = 10;

/// The holes of the walls, and who stands in one.
#[derive(Debug, Default)]
pub(crate) struct Doorways {
    /// The number of each wall with holes, and its holes.
    holes: Vec<(usize, Stencil)>,
    /// Whether each sprite is of somebody in a doorway.
    is_in: Vec<bool>,
}

impl Doorways {
    /// Finds them.
    pub(crate) fn find(
        scene: &Scene,
        loader: &mut Loader<'_>,
        brief: &Brief<'_>,
    ) -> Result<Self, Late> {
        let people = people(&scene.sprites, loader)?;
        let mut doorways = Self {
            holes: Vec::new(),
            is_in: vec![false; scene.sprites.len()],
        };
        for (index, plane) in scene.planes.iter().enumerate() {
            if !plane.is_wall() || plane.masks.is_empty() {
                continue;
            }
            loader.check()?;
            let Some(holes) = holes(plane, loader, brief)? else {
                continue;
            };
            let near = holes.bounds.wider(REACH);
            let mut here = Vec::new();
            for person in &people {
                if person.bounds.is_some_and(|bounds| bounds.meets(near))
                    && person.is_seen_in(&holes, loader)?
                {
                    here.push(person);
                }
            }
            let depths = here.iter().map(|person| person.depth());
            let furthest = depths.fold(f64::NEG_INFINITY, f64::max);
            for person in here {
                if furthest - person.depth() > SAME_DOORWAY {
                    continue;
                }
                for (of, _) in &person.sprites {
                    if let Some(is_in) = doorways.is_in.get_mut(*of) {
                        *is_in = true;
                    }
                }
            }
            doorways.holes.push((index, holes));
        }
        Ok(doorways)
    }

    /// Whether the sprite with this number is of somebody in a doorway.
    pub(crate) fn has(&self, index: usize) -> bool {
        self.is_in.get(index) == Some(&true)
    }

    /// Draws the walls with holes once more, and what is in those.
    pub(crate) fn draw(
        &self,
        scene: &Scene,
        canvas: &mut Picture,
        loader: &mut Loader<'_>,
        brief: &Brief<'_>,
        behind: [u8; 3],
    ) -> Result<(), Late> {
        let size = canvas.size();
        let backdrop = wall::backdrop(&scene.planes, size);
        let is_backdrop = |plane: &Plane| backdrop.is_some_and(|other| std::ptr::eq(other, plane));
        for (index, holes) in &self.holes {
            let Some(own) = scene.planes.get(*index) else {
                continue;
            };
            loader.check()?;
            // Whatever is a little wider than the hole is covered again.
            wall::draw(own, canvas, loader, brief)?;
            let [red, green, blue] = behind;
            for (x, y) in holes.bounds.points().filter(|&(x, y)| holes.has(x, y)) {
                if let Some(point) = canvas.at_mut(x, y) {
                    *point = [red, green, blue, u8::MAX];
                }
            }
            for view in wall::views(own, &scene.planes) {
                draw_within(canvas, holes, |layer| {
                    wall::draw(view, layer, loader, brief)
                })?;
            }
            let crosses = |plane: &Plane| {
                let outline = plane.outline();
                outline.is_some_and(|outline| Bounds::round(&outline).meets(holes.bounds))
            };
            let is_solid =
                |plane: &Plane| !is_backdrop(plane) && !wall::is_view(plane, &scene.planes);
            let floors = scene.planes.iter();
            let floors =
                floors.filter(|plane| plane.is_floor() && is_solid(plane) && crosses(plane));
            let mut floors: Vec<&Plane> = floors.collect();
            floors.sort_by(|one, other| other.depth.total_cmp(&one.depth));
            for floor in floors {
                draw_within(canvas, holes, |layer| {
                    wall::draw(floor, layer, loader, brief)
                })?;
            }
            // Clients have what is before a wall after it.
            let before = scene.planes.iter().skip(index + 1);
            let before =
                before.filter(|plane| !plane.is_floor() && is_solid(plane) && crosses(plane));
            let before: Vec<&Plane> = before.collect();
            let free = free(holes, &before, size);
            for (index, sprite) in scene.sprites.iter().enumerate() {
                if self.has(index) {
                    loader.check()?;
                    draw_within(canvas, &free, |layer| loader.draw(sprite, layer))?;
                }
            }
            for plane in before {
                if !plane.is_wall() || plane.masks.is_empty() {
                    draw_within(canvas, holes, |layer| {
                        wall::draw(plane, layer, loader, brief)
                    })?;
                }
            }
            let Some(outline) = own.outline() else {
                continue;
            };
            let bounds = Bounds::round(&outline);
            for (index, sprite) in scene.sprites.iter().enumerate() {
                if !self.has(index)
                    && sprite.depth < own.depth
                    && loader.bounds(sprite)?.meets(bounds)
                {
                    loader.draw(sprite, canvas)?;
                }
            }
        }
        Ok(())
    }
}

/// Draws something, and keeps what of it is in the holes.
fn draw_within(
    canvas: &mut Picture,
    holes: &Stencil,
    draw: impl FnOnce(&mut Picture) -> Result<(), Late>,
) -> Result<(), Late> {
    let mut layer = Picture::blank(canvas.size());
    draw(&mut layer)?;
    for (x, y) in holes.bounds.points().filter(|&(x, y)| holes.has(x, y)) {
        if let (Some(above), Some(below)) = (layer.at(x, y), canvas.at_mut(x, y)) {
            *below = Ink::PLAIN.lay(above, *below);
        }
    }
    Ok(())
}

/// The points of a photo at which there is a hole in a wall.
fn holes(
    plane: &Plane,
    loader: &mut Loader<'_>,
    brief: &Brief<'_>,
) -> Result<Option<Stencil>, Late> {
    let (Some(outline), Some(texture)) = (plane.outline(), wall::texture(plane, loader, brief)?)
    else {
        return Ok(None);
    };
    let Some(turn) = wall::turn(plane, &texture) else {
        return Ok(None);
    };
    let mut drawn = Picture::blank(brief.size);
    let area = Area::within(&outline, brief.size);
    drawn.draw_turned(&texture, turn, &area, Ink::PLAIN);
    let middle = |at: i64| crate::number::real(at) + 0.5;
    Ok(Stencil::of(brief.size, Bounds::round(&outline), |x, y| {
        drawn.at(x, y).is_some_and(|[.., alpha]| alpha == 0)
            && holds(&outline, middle(x), middle(y))
    }))
}

/// The part of a hole in which whoever stands there is seen, which nothing is before.
fn free(holes: &Stencil, before: &[&Plane], size: (i64, i64)) -> Stencil {
    let mut covered = Picture::blank(size);
    for outline in before.iter().filter_map(|plane| plane.outline()) {
        covered.fill(&Area::within(&outline, size), [u8::MAX; 4]);
    }
    let all = Bounds::new((0, 0), size);
    let is_covered = |x, y| covered.at(x, y).is_some_and(|[.., alpha]| alpha > 0);
    let covered = Stencil::of(size, all, is_covered).and_then(|covered| covered.grown(MARGIN));
    let is_free = |x, y| {
        let is_covered = covered.as_ref().is_some_and(|covered| covered.has(x, y));
        holes.has(x, y) && !is_covered
    };
    // With nothing left the emulator has all of it.
    Stencil::of(size, holes.bounds, is_free).unwrap_or_else(|| holes.clone())
}

/// All drawings of one person.
struct Person<'a> {
    sprites: Vec<(usize, &'a Sprite)>,
    bounds: Option<Bounds>,
    /// How far away they are, if a client says it.
    own_depth: Option<f64>,
    furthest: f64,
}

impl<'a> Person<'a> {
    fn new(own_depth: Option<f64>) -> Self {
        Self {
            sprites: Vec::new(),
            bounds: None,
            own_depth,
            furthest: f64::NEG_INFINITY,
        }
    }

    fn add(&mut self, sprite: (usize, &'a Sprite), bounds: Bounds) {
        self.sprites.push(sprite);
        self.furthest = self.furthest.max(sprite.1.depth);
        if !bounds.is_empty() {
            self.bounds = Some(self.bounds.map_or(bounds, |own| own.with(bounds)));
        }
    }

    fn depth(&self) -> f64 {
        self.own_depth.unwrap_or(self.furthest)
    }

    /// How little a drawing looks as if it were of this person.
    fn distance(&self, sprite: &Sprite, bounds: Bounds) -> f64 {
        let apart = self.bounds.map_or(0.0, |own| bounds.distance_squared(own));
        let further = if part(sprite) == Some(SHADOW) {
            0.0
        } else {
            (sprite.depth - self.depth()).abs() * DEPTH
        };
        apart + further
    }

    /// Whether somebody stands where one sees them through the holes: by their shadow, or else by their legs, or else by
    /// the lower part of whatever there is of them.
    fn is_seen_in(&self, holes: &Stencil, loader: &mut Loader<'_>) -> Result<bool, Late> {
        let is_shadow = |sprite: &Sprite| part(sprite) == Some(SHADOW);
        let is_leg = |sprite: &Sprite| part(sprite).is_some_and(|part| LEGS.contains(&part));
        for is_right in [is_shadow as fn(&Sprite) -> bool, is_leg] {
            let mut sprites = self
                .sprites
                .iter()
                .map(|(_, sprite)| *sprite)
                .filter(|sprite| is_right(sprite))
                .peekable();
            if sprites.peek().is_none() {
                continue;
            }
            for sprite in sprites {
                if is_seen(sprite, holes, None, loader)? {
                    return Ok(true);
                }
            }
            return Ok(false);
        }
        let feet = self.bounds.map(Bounds::feet);
        for (_, sprite) in &self.sprites {
            if is_seen(sprite, holes, feet, loader)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

const SHADOW: &str = "sd";
const LEGS: [&str; 4] = [SHADOW, "lg", "sh", "wa"];

/// What of somebody a drawing is of, by its name: the third word.
fn part(sprite: &Sprite) -> Option<&str> {
    sprite
        .name
        .split('_')
        .nth(2)
        .filter(|part| !part.is_empty())
}

/// How the names of drawings of people begin.
const WORN: [&str; 15] = [
    "avatar_", "h_", "hd_", "hr_", "ha_", "he_", "ea_", "fa_", "ch_", "cc_", "cp_", "ca_", "lg_",
    "sh_", "wa_",
];

/// Everybody there is, each with all of their drawings.
fn people<'a>(sprites: &'a [Sprite], loader: &mut Loader<'_>) -> Result<Vec<Person<'a>>, Late> {
    let mut people = Vec::new();
    let mut others = Vec::new();
    for (index, sprite) in sprites.iter().enumerate() {
        let is_worn = WORN.iter().any(|start| sprite.name.starts_with(start));
        if sprite.is_fetched() || !is_worn {
            continue;
        }
        let bounds = loader.bounds(sprite)?;
        // A client has one for each person that is nothing but where they are.
        if sprite.name.starts_with("avatar_") {
            let mut person = Person::new(Some(sprite.depth));
            person.add((index, sprite), bounds);
            people.push(person);
        } else {
            others.push(((index, sprite), bounds));
        }
    }
    if people.is_empty() && !others.is_empty() {
        let mut all = Person::new(None);
        for (sprite, bounds) in others {
            all.add(sprite, bounds);
        }
        return Ok(vec![all]);
    }
    for (sprite, bounds) in others {
        let distances = people
            .iter()
            .map(|person| person.distance(sprite.1, bounds));
        let nearest = distances
            .enumerate()
            .min_by(|(_, one), (_, other)| one.total_cmp(other));
        if let Some(person) = nearest.and_then(|(index, _)| people.get_mut(index)) {
            person.add(sprite, bounds);
        }
    }
    Ok(people)
}

/// Whether any point of a sprite is in the holes, and within some bounds if there are any.
fn is_seen(
    sprite: &Sprite,
    holes: &Stencil,
    within: Option<Bounds>,
    loader: &mut Loader<'_>,
) -> Result<bool, Late> {
    let Some(picture) = loader.sprite(sprite)? else {
        return Ok(false);
    };
    let bounds = loader.bounds(sprite)?;
    let mut shared = bounds.shared(holes.bounds);
    if let Some(within) = within {
        shared = shared.shared(within);
    }
    let mut points = shared.points().filter(|&(x, y)| holes.has(x, y));
    Ok(points.any(|(x, y)| {
        let mut from_x = x - bounds.x;
        if sprite.is_mirrored {
            from_x = bounds.width - 1 - from_x;
        }
        let point = picture.at(from_x, y - bounds.y);
        point.is_some_and(|[.., alpha]| alpha > 0)
    }))
}
