//! Getting the drawings for one photo.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use crate::assets::Assets;
use crate::ink::{Blend, Ink};
use crate::library::coloured;
use crate::number::real;
use crate::picture::Picture;
use crate::place::Bounds;
use crate::scene::Sprite;
use crate::turn::Turn;
use crate::{Area, Fetch, Fetching, Late};

/// The largest side a client can have drawn a picture from elsewhere with.
const LARGEST: i32 = 1024;

/// Gets drawings, and remembers those it has got from elsewhere.
pub(crate) struct Loader<'a> {
    pub(crate) assets: &'a Assets,
    fetching: Option<Fetching<'a>>,
    fetched: HashMap<String, Option<Arc<Picture>>>,
    resized: HashMap<(String, i32, i32), Arc<Picture>>,
    pub(crate) until: Instant,
}

impl<'a> Loader<'a> {
    pub(crate) fn new(assets: &'a Assets, fetching: Option<Fetching<'a>>, until: Instant) -> Self {
        Self {
            assets,
            fetching,
            fetched: HashMap::new(),
            resized: HashMap::new(),
            until,
        }
    }

    /// Whether there is still time.
    pub(crate) fn check(&self) -> Result<(), Late> {
        if Instant::now() > self.until {
            Err(Late)
        } else {
            Ok(())
        }
    }

    /// The drawing with this name, which may be an address.
    pub(crate) fn picture(&mut self, name: &str) -> Result<Option<Arc<Picture>>, Late> {
        if !name.contains("//") {
            self.check()?;
            return Ok(self.assets.picture(name));
        }
        if let Some(picture) = self.fetched.get(name) {
            return Ok(picture.clone());
        }
        let Some(fetching) = &mut self.fetching else {
            return Ok(None);
        };
        if fetching.most == 0 || Instant::now() > fetching.until {
            return Ok(None);
        }
        fetching.most -= 1;
        let address = if name.starts_with("//") {
            format!("http:{name}")
        } else {
            name.to_owned()
        };
        let until = fetching.until.min(self.until);
        let picture = fetching.by.fetch(&address, until).and_then(|file| {
            let picture = Picture::read_small(&file, fetching.largest);
            picture
                .inspect_err(|error| tracing::debug!(address, %error, "is no picture"))
                .ok()
        });
        let picture = picture.map(Arc::new);
        self.fetched.insert(name.to_owned(), picture.clone());
        self.check()?;
        Ok(picture)
    }

    /// The drawing of a sprite, as large as the client drew it.
    pub(crate) fn sprite(&mut self, sprite: &Sprite) -> Result<Option<Arc<Picture>>, Late> {
        let Some(picture) = self.picture(&sprite.name)? else {
            return Ok(None);
        };
        let (width, height) = sprite.size;
        let is_other = picture.size() != (width.into(), height.into());
        if !sprite.is_from_outside() || !can_be_drawn(sprite.size) || !is_other {
            return Ok(Some(picture));
        }
        let key = (sprite.name.clone(), width, height);
        let resized = self
            .resized
            .entry(key)
            .or_insert_with(|| Arc::new(picture.resized((width.into(), height.into()))));
        Ok(Some(Arc::clone(resized)))
    }

    /// Where a sprite is. One without a drawing is a single point.
    pub(crate) fn bounds(&mut self, sprite: &Sprite) -> Result<Bounds, Late> {
        let size = self
            .sprite(sprite)?
            .map_or((1, 1), |picture| picture.size());
        Ok(Bounds::new(at(sprite), size))
    }

    /// Draws a sprite.
    pub(crate) fn draw(&mut self, sprite: &Sprite, canvas: &mut Picture) -> Result<(), Late> {
        let Some(mut picture) = self.sprite(sprite)?.or_else(|| block(sprite)) else {
            return Ok(());
        };
        if sprite.is_mirrored {
            picture = Arc::new(picture.mirrored());
        }
        if !sprite.palette.is_empty()
            && !sprite.is_from_outside()
            && let Some(palette) = self.assets.palette(&sprite.name, &sprite.palette)
        {
            picture = Arc::new(coloured(&picture.redrawn(), &palette));
        }
        let shade = sprite.colour.filter(|&colour| colour != [u8::MAX; 3]);
        if let Some(shade) = shade.filter(|_| !sprite.has_average()) {
            picture = Arc::new(shaded(&picture.redrawn(), shade));
        }
        let ink = Ink {
            opacity: sprite.opacity,
            blend: Blend::named(&sprite.blend),
        };
        let (x, y) = at(sprite);
        if sprite.slant == 0.0 {
            canvas.draw(&picture, (x, y), ink);
            return Ok(());
        }
        let down = if sprite.is_mirrored {
            sprite.slant
        } else {
            -sprite.slant
        };
        let (x, y) = (real(x), real(y + (picture.size().1 >> 1)));
        let turn = Turn {
            row: (1.0, down),
            column: (0.0, 1.0),
            start: (x, x * down + y),
        };
        let all = Area::all(canvas.size());
        canvas.draw_turned(&picture, turn, &all, ink);
        Ok(())
    }
}

fn at(sprite: &Sprite) -> (i64, i64) {
    (sprite.at.0.into(), sprite.at.1.into())
}

fn can_be_drawn((width, height): (i32, i32)) -> bool {
    (1..=LARGEST).contains(&width) && (1..=LARGEST).contains(&height)
}

/// What stands for a picture that cannot be had: all of it in the colour that it is on the whole.
fn block(sprite: &Sprite) -> Option<Arc<Picture>> {
    let [red, green, blue] = sprite.colour.filter(|_| sprite.has_average())?;
    let (width, height) = Some(sprite.size).filter(|&size| can_be_drawn(size))?;
    let size = (width.into(), height.into());
    Some(Arc::new(Picture::plain(size, [red, green, blue, u8::MAX])))
}

/// A picture in the shade of a colour.
fn shaded(picture: &Picture, [red, green, blue]: [u8; 3]) -> Picture {
    let share = |colour: u8, of: u8| {
        let share = (u16::from(colour) * u16::from(of)).div_euclid(255);
        u8::try_from(share).unwrap_or(u8::MAX)
    };
    let points = picture.points.iter().map(|&point| match point {
        [.., 0] => point,
        [own_red, own_green, own_blue, alpha] => [
            share(own_red, red),
            share(own_green, green),
            share(own_blue, blue),
            alpha,
        ],
    });
    picture.with(points.collect())
}

impl std::fmt::Debug for dyn Fetch + '_ {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Fetch")
    }
}
