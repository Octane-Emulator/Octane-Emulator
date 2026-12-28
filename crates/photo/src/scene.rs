//! What a client says there is to see.

use serde_json::Value;

use crate::area::Corner;
use crate::number::{real, single, whole};

/// How much there may be in a scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Limits {
    /// Walls, floors and what else is flat.
    pub planes: usize,
    /// Drawings.
    pub sprites: usize,
    /// What is done to the picture in the end.
    pub filters: usize,
}

const CORNERS: usize = 4;
const MASKS: usize = 32;
const COLUMNS: usize = 64;
const CELLS: usize = 16;

/// Why a scene is none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NotAScene {
    /// It cannot be read.
    #[error("it cannot be read")]
    Malformed,
    /// There is more of something than there may be.
    #[error("it has too many {0}")]
    TooMany(&'static str),
}

/// What there is to see.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scene {
    pub(crate) planes: Vec<Plane>,
    pub(crate) sprites: Vec<Sprite>,
    pub(crate) filters: Vec<Filter>,
    /// The room it is in.
    pub room: i32,
    /// How many times as large as usual one sees what is in the middle.
    pub zoom: i32,
    /// When it was, as it is sealed.
    pub time: i64,
}

/// Something flat with four corners.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Plane {
    /// How far away it is.
    pub(crate) depth: f64,
    pub(crate) is_bottom_aligned: bool,
    pub(crate) colour: [u8; 3],
    /// Where it begins, the end of its width, the end of its height, and the corner across. One without all four is not seen.
    pub(crate) corners: Option<[Corner; CORNERS]>,
    /// What is on it, side by side: the names of drawings that come below each other. An empty one stands for the end.
    pub(crate) columns: Vec<Vec<String>>,
    /// Where there are holes in it.
    pub(crate) masks: Vec<Mask>,
}

/// A hole in something flat.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Mask {
    pub(crate) name: String,
    pub(crate) is_mirrored: bool,
    pub(crate) is_upside_down: bool,
    pub(crate) at: Corner,
}

/// A drawing somewhere.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Sprite {
    pub(crate) name: String,
    pub(crate) at: Corner,
    pub(crate) depth: f64,
    /// The shade it is in, or for some what it looks like on the whole.
    pub(crate) colour: Option<[u8; 3]>,
    pub(crate) opacity: u8,
    pub(crate) is_mirrored: bool,
    pub(crate) slant: f64,
    pub(crate) blend: String,
    pub(crate) palette: String,
    /// How large the client drew it, for one from elsewhere.
    pub(crate) size: (i32, i32),
}

/// Something that is done to the whole picture.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Filter {
    pub(crate) name: String,
    /// How much of it, of 255.
    pub(crate) strength: i32,
}

impl Scene {
    /// Reads what a client says.
    ///
    /// # Errors
    ///
    /// [`NotAScene`] when it is none, or when there is too much of it.
    pub fn read(text: &str, limits: Limits) -> Result<Self, NotAScene> {
        let scene: Value = serde_json::from_str(text).map_err(|_| NotAScene::Malformed)?;
        if !scene.is_object() {
            return Err(NotAScene::Malformed);
        }
        let of = Part(&scene);
        let planes = of.list("planes")?;
        let sprites = of.list("sprites")?;
        let filters = of.list("filters")?;
        for (what, list, most) in [
            ("planes", &planes, limits.planes),
            ("sprites", &sprites, limits.sprites),
            ("filters", &filters, limits.filters),
        ] {
            at_most(what, list.len(), most)?;
        }
        let room = of.integer("roomid", 0)?;
        if room < 0 {
            return Err(NotAScene::Malformed);
        }
        Ok(Self {
            planes: planes
                .into_iter()
                .map(Plane::read)
                .collect::<Result<_, _>>()?,
            sprites: sprites
                .into_iter()
                .map(Sprite::read)
                .collect::<Result<_, _>>()?,
            filters: filters
                .into_iter()
                .map(Filter::read)
                .collect::<Result<_, _>>()?,
            room,
            zoom: of.integer("zoom", 0)?,
            time: of.long("timestamp")?,
        })
    }
}

fn at_most(what: &'static str, count: usize, most: usize) -> Result<(), NotAScene> {
    if count > most {
        Err(NotAScene::TooMany(what))
    } else {
        Ok(())
    }
}

impl Plane {
    fn read(of: Part<'_>) -> Result<Self, NotAScene> {
        let corners = of.list("cornerPoints")?;
        at_most("corners", corners.len(), CORNERS)?;
        let corners = corners
            .into_iter()
            .map(Part::corner)
            .collect::<Result<Vec<_>, _>>()?;
        let masks = of.list("masks")?;
        at_most("masks", masks.len(), MASKS)?;
        let columns = of.list("texCols")?;
        at_most("columns", columns.len(), COLUMNS)?;
        let columns = columns.into_iter().map(|column| {
            let cells = match column.get("assetNames") {
                None => return Ok(Vec::new()),
                Some(Part(cells)) => cells.as_array().ok_or(NotAScene::Malformed)?,
            };
            at_most("cells", cells.len(), CELLS)?;
            let cells = cells
                .iter()
                .map(|cell| Part(cell).as_text().unwrap_or_default());
            Ok(cells.collect())
        });
        Ok(Self {
            depth: f64::from(single(of.number("z")?)),
            is_bottom_aligned: of.is("bottomAligned"),
            colour: colour(of.integer("color", 0)?),
            corners: corners.try_into().ok(),
            columns: columns.collect::<Result<_, _>>()?,
            masks: masks
                .into_iter()
                .map(Mask::read)
                .filter_map(Result::transpose)
                .collect::<Result<_, _>>()?,
        })
    }

    /// Whether something with a name that begins like this is on it.
    pub(crate) fn has(&self, start: &str) -> bool {
        self.columns
            .iter()
            .flatten()
            .any(|cell| cell.starts_with(start))
    }

    pub(crate) fn is_wall(&self) -> bool {
        self.has("wall_texture")
    }

    pub(crate) fn is_floor(&self) -> bool {
        self.has("floor_texture")
    }

    pub(crate) fn is_landscape(&self) -> bool {
        self.has("landscape_")
    }

    /// Its corners in turn.
    pub(crate) fn outline(&self) -> Option<[Corner; CORNERS]> {
        let [start, wide, high, across] = self.corners?;
        Some([start, wide, across, high])
    }
}

impl Mask {
    fn read(of: Part<'_>) -> Result<Option<Self>, NotAScene> {
        let name = of.text("name");
        let Some(at) = of.get("location").filter(|_| !name.is_empty()) else {
            return Ok(None);
        };
        Ok(Some(Self {
            name,
            is_mirrored: of.is("flipH"),
            is_upside_down: of.is("flipV"),
            at: at.corner()?,
        }))
    }
}

impl Sprite {
    fn read(of: Part<'_>) -> Result<Self, NotAScene> {
        let tint = of.integer("color", -1)?;
        Ok(Self {
            name: of.text("name"),
            at: of.corner()?,
            depth: of.number("z")?,
            colour: (tint != -1).then(|| colour(tint)),
            opacity: u8::try_from(of.integer("alpha", 255)?.clamp(0, 255)).unwrap_or(u8::MAX),
            is_mirrored: of.is("flipH"),
            slant: of.number("skew")?,
            blend: of.text("blendMode"),
            palette: of.text("paletteSourceName"),
            size: (of.integer("width", 0)?, of.integer("height", 0)?),
        })
    }

    /// Whether it is a picture from elsewhere.
    pub(crate) fn is_fetched(&self) -> bool {
        self.name.contains("//")
    }

    /// Whether the client says how large it drew it.
    pub(crate) fn is_from_outside(&self) -> bool {
        self.is_fetched() || self.name.starts_with(crate::assets::BADGE)
    }

    /// Whether its colour is what it looks like on the whole, and not the shade it is in.
    pub(crate) fn has_average(&self) -> bool {
        self.slant != 0.0 || self.is_from_outside()
    }
}

impl Filter {
    fn read(of: Part<'_>) -> Result<Self, NotAScene> {
        Ok(Self {
            name: of.text("name"),
            strength: of.integer("alpha", 0)?,
        })
    }
}

fn colour(number: i32) -> [u8; 3] {
    let [_, red, green, blue] = number.to_be_bytes();
    [red, green, blue]
}

/// A part of what a client says. What is missing in it is what it is when nothing is said.
#[derive(Clone, Copy)]
struct Part<'a>(&'a Value);

impl<'a> Part<'a> {
    fn get(self, name: &str) -> Option<Self> {
        self.0.get(name).filter(|value| !value.is_null()).map(Part)
    }

    /// The parts of a list that are something.
    fn list(self, name: &str) -> Result<Vec<Part<'a>>, NotAScene> {
        let Some(Part(list)) = self.get(name) else {
            return Ok(Vec::new());
        };
        let list = list.as_array().ok_or(NotAScene::Malformed)?;
        let list = list.iter().filter(|part| !part.is_null()).map(|part| {
            let is_right = part.is_object();
            is_right.then_some(Part(part)).ok_or(NotAScene::Malformed)
        });
        list.collect()
    }

    fn as_text(self) -> Option<String> {
        match self.0 {
            Value::String(text) => Some(text.clone()),
            Value::Number(number) => Some(number.to_string()),
            Value::Bool(is_so) => Some(is_so.to_string()),
            _ => None,
        }
    }

    fn text(self, name: &str) -> String {
        self.get(name).and_then(Self::as_text).unwrap_or_default()
    }

    fn is(self, name: &str) -> bool {
        match self.get(name) {
            Some(Part(Value::Bool(is_so))) => *is_so,
            Some(Part(Value::String(text))) => text.eq_ignore_ascii_case("true"),
            _ => false,
        }
    }

    fn number(self, name: &str) -> Result<f64, NotAScene> {
        let Some(Part(value)) = self.get(name) else {
            return Ok(0.0);
        };
        let number = value
            .as_f64()
            .or_else(|| value.as_str()?.trim().parse().ok());
        let number = number.filter(|number: &f64| number.is_finite());
        number.ok_or(NotAScene::Malformed)
    }

    fn long(self, name: &str) -> Result<i64, NotAScene> {
        let Some(Part(value)) = self.get(name) else {
            return Ok(0);
        };
        if let Some(number) = value.as_i64() {
            return Ok(number);
        }
        // One that is whole may be written as if it were not.
        let number = self.number(name)?;
        let nearest = whole(number);
        let is_whole = (real(nearest) - number).abs() <= 0.0;
        is_whole.then_some(nearest).ok_or(NotAScene::Malformed)
    }

    fn integer(self, name: &str, usual: i32) -> Result<i32, NotAScene> {
        if self.get(name).is_none() {
            return Ok(usual);
        }
        i32::try_from(self.long(name)?).map_err(|_| NotAScene::Malformed)
    }

    fn corner(self) -> Result<Corner, NotAScene> {
        Ok((self.integer("x", 0)?, self.integer("y", 0)?))
    }
}
