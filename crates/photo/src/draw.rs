//! The picture of a scene.

use crate::assets::Assets;
use crate::doorway::Doorways;
use crate::loader::Loader;
use crate::picture::Picture;
use crate::scene::{Plane, Scene, Sprite};
use crate::{Brief, Late, filter, wall};

/// The most times as large as usual that something is shown.
const CLOSEST: i32 = 4;

/// Something to draw: a plane, or a sprite with its number.
enum Layer<'a> {
    Plane(&'a Plane),
    Sprite(usize, &'a Sprite),
}

impl Scene {
    /// Draws it.
    ///
    /// # Errors
    ///
    /// [`Late`] when that takes longer than it may.
    pub fn draw(&self, assets: &Assets, brief: &Brief<'_>) -> Result<Picture, Late> {
        let mut loader = Loader::new(assets, brief.fetching, brief.until);
        let backdrop = wall::backdrop(&self.planes, brief.size);
        let behind = backdrop.map_or(brief.background, |plane| plane.colour);
        let [red, green, blue] = behind;
        let mut photo = Picture::plain(brief.size, [red, green, blue, u8::MAX]);

        let doorways = Doorways::find(self, &mut loader, brief)?;
        let planes = self.planes.iter().skip(usize::from(backdrop.is_some()));
        let planes = planes.map(|plane| (plane.depth, Layer::Plane(plane)));
        let sprites = self.sprites.iter().enumerate();
        let sprites = sprites.map(|(index, sprite)| (sprite.depth, Layer::Sprite(index, sprite)));
        let mut layers: Vec<(f64, Layer<'_>)> = planes.chain(sprites).collect();
        layers.sort_by(|(one, _), (other, _)| other.total_cmp(one));
        for (_, layer) in layers {
            loader.check()?;
            match layer {
                Layer::Plane(plane) => wall::draw(plane, &mut photo, &mut loader, brief)?,
                Layer::Sprite(index, _) if doorways.has(index) => {}
                Layer::Sprite(_, sprite) => loader.draw(sprite, &mut photo)?,
            }
        }
        doorways.draw(self, &mut photo, &mut loader, brief, behind)?;

        for filter in &self.filters {
            loader.check()?;
            filter::recolour(&mut photo, filter);
        }
        for filter in self
            .filters
            .iter()
            .filter(|filter| filter::is_overlay(filter))
        {
            loader.check()?;
            if let Some(picture) = assets.overlay(&filter.name) {
                filter::lay(&mut photo, filter, &picture);
            }
        }
        Ok(photo.closer(self.zoom))
    }
}

impl Picture {
    /// What is in the middle, so many times as large.
    fn closer(self, times: i32) -> Self {
        if times <= 1 {
            return self;
        }
        let times = i64::from(times.min(CLOSEST));
        let (width, height) = self.size();
        let part = (width.div_euclid(times), height.div_euclid(times));
        let corner = ((width - part.0) >> 1, (height - part.1) >> 1);
        let mut middle = Self::blank(part);
        middle.copy(&self, (-corner.0, -corner.1));
        middle.resized((width, height))
    }
}
