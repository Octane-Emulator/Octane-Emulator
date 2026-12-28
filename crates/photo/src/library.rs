//! A set of drawings that belong together, such as all of one piece of furniture.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use polaris_badge::Pixel;
use serde_json::{Map, Value};

use crate::bundle::{self, BundleError};
use crate::ink::Ink;
use crate::number::{count, rounded, whole};
use crate::picture::Picture;

/// The 256 colours that something drawn in numbers takes.
pub(crate) type Palette = Vec<[u8; 3]>;

/// How much of a file is read, and how large a picture in it may be.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Bounds {
    /// The longest file, and the longest one in it, in bytes.
    pub(crate) longest: u64,
    /// The most points a sheet has.
    pub(crate) largest: u64,
}

impl Bounds {
    /// Reads a picture from a file.
    pub(crate) fn picture(self, file: &Path) -> Option<Picture> {
        let bytes = fs::read(file).ok()?;
        Picture::read_small(&bytes, self.largest).ok()
    }
}

/// Where a picture is on the sheet.
#[derive(Debug, Clone, Copy)]
struct Frame {
    at: (i64, i64),
    size: (i64, i64),
    /// It lies on its side there.
    is_turned: bool,
    /// How large it is with the empty room round it, and where in that it goes.
    whole: Option<((i64, i64), (i64, i64))>,
}

/// A set of drawings.
#[derive(Debug)]
pub(crate) struct Library {
    name: String,
    /// The drawings that are another one under a name of their own.
    sources: HashMap<String, Option<String>>,
    frames: HashMap<String, Frame>,
    palettes: Vec<(String, Option<String>, Palette)>,
    sheet: Option<Picture>,
    /// The folder with a file for each, for a set that has no sheet.
    loose: Option<(PathBuf, Bounds)>,
}

impl Library {
    /// Reads the set in a file or a folder. There is none where there is no such thing.
    pub(crate) fn open(path: &Path, bounds: Bounds) -> Result<Option<Self>, BundleError> {
        if path.is_dir() {
            return Self::open_folder(path, bounds);
        }
        if !path.is_file() {
            return Ok(None);
        }
        if fs::metadata(path)?.len() > bounds.longest {
            return Err(BundleError::TooLong);
        }
        Self::read(&fs::read(path)?, &stem(path), bounds).map(Some)
    }

    /// Reads the set in a bundle, which is called this if it does not say what it is called.
    pub(crate) fn read(file: &[u8], name: &str, bounds: Bounds) -> Result<Self, BundleError> {
        let bundle = bundle::open(file, bounds.longest)?;
        let sheet = bundle
            .sheet
            .map(|sheet| Picture::read_small(&sheet, bounds.largest));
        let own = text(&bundle.description, "documentClass").unwrap_or(bundle.name);
        let name = if own.is_empty() { name } else { &own };
        let mut library = Self::described(&bundle.description, name)?;
        library.sheet = sheet.transpose()?;
        Ok(library)
    }

    fn open_folder(folder: &Path, bounds: Bounds) -> Result<Option<Self>, BundleError> {
        let files = fs::read_dir(folder)?.filter_map(Result::ok);
        let files = files.map(|file| file.path());
        let mut files: Vec<PathBuf> = files
            .filter(|file| file.extension().is_some_and(|ending| ending == "json"))
            .collect();
        // The one that says it is a description of drawings comes before any other.
        let is_right = |file: &PathBuf| file.to_string_lossy().ends_with(".asset.json");
        files.sort_by_key(|file| (!is_right(file), file.clone()));
        let Some(file) = files.first() else {
            return Ok(None);
        };
        if fs::metadata(file)?.len() > bounds.longest {
            return Ok(None);
        }
        let description = serde_json::from_str(&fs::read_to_string(file)?)?;
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        let mut library = Self::described(&description, &name)?;
        library.loose = Some((folder.to_owned(), bounds));
        Ok(Some(library))
    }

    fn described(description: &Value, name: &str) -> Result<Self, BundleError> {
        if !description.is_object() {
            return Err(BundleError::Malformed);
        }
        let own = text(description, "name").filter(|own| !own.is_empty());
        let assets = objects(description.get("assets"));
        let frames = description
            .get("spritesheet")
            .and_then(|sheet| sheet.get("frames"));
        let palettes = objects(description.get("palettes"));
        Ok(Self {
            name: own.unwrap_or_else(|| name.to_owned()),
            sources: assets
                .map(|(name, asset)| (name.clone(), text(asset, "source")))
                .collect(),
            frames: objects(frames)
                .filter_map(|(name, frame)| {
                    Some((without_ending(name).to_owned(), Frame::read(frame)?))
                })
                .collect(),
            palettes: palettes
                .map(|(name, palette)| {
                    let colours = palette.get("rgb").and_then(Value::as_array);
                    (name.clone(), text(palette, "source"), colours_of(colours))
                })
                .collect(),
            sheet: None,
            loose: None,
        })
    }

    /// Whether there is a drawing with this name in it.
    pub(crate) fn has(&self, name: &str) -> bool {
        self.sources.contains_key(name) || self.frame(name).is_some()
    }

    /// About how many bytes it takes to have it at hand.
    pub(crate) fn weight(&self) -> usize {
        let sheet = self.sheet.as_ref().map_or(0, Picture::weight);
        sheet + 256 * (self.sources.len() + self.frames.len()) + 1024 * self.palettes.len()
    }

    /// The drawing with this name, with the empty room round it. It is not mirrored if it should be: whoever draws it knows.
    pub(crate) fn picture(&self, name: &str) -> Option<Picture> {
        let source = self.sources.get(name).cloned().flatten();
        let source = source.filter(|source| !source.is_empty());
        let source = source.as_deref().unwrap_or(name);
        if let Some(frame) = self.frame(source) {
            return self.sheet.as_ref()?.cut(frame);
        }
        let (folder, bounds) = self.loose.as_ref()?;
        if !is_safe(source) {
            return None;
        }
        let own = format!("{}_{source}.png", self.name);
        let plain = format!("{source}.png");
        let images = folder.join("images");
        let mut files = [
            images.join(&own),
            folder.join(&own),
            images.join(&plain),
            folder.join(&plain),
        ]
        .into_iter();
        let is_there = |file: &PathBuf| file.starts_with(folder) && file.is_file();
        bounds.picture(&files.find(is_there)?)
    }

    /// The palette with this name, or one that is made from what has this name.
    pub(crate) fn palette(&self, name: &str) -> Option<&Palette> {
        if name.is_empty() {
            return None;
        }
        let mut palettes = self.palettes.iter();
        let own = palettes.clone().find(|(own, ..)| own == name);
        own.or_else(|| palettes.find(|(_, source, _)| source.as_deref() == Some(name)))
            .map(|(.., colours)| colours)
    }

    fn frame(&self, name: &str) -> Option<Frame> {
        let own = self.frames.get(&format!("{}_{name}", self.name));
        own.or_else(|| self.frames.get(name)).copied()
    }
}

impl Frame {
    fn read(value: &Value) -> Option<Self> {
        let frame = value.get("frame").filter(|frame| frame.is_object())?;
        let pair = |of: Option<&Value>, names: [&str; 2]| {
            let [first, second] = names.map(|name| of.map_or(0, |of| integer(of, name)));
            (first, second)
        };
        let size = pair(value.get("sourceSize"), ["w", "h"]);
        let is_cut = is_true(value, "trimmed") && size.0 > 0 && size.1 > 0;
        Some(Self {
            at: pair(Some(frame), ["x", "y"]),
            size: pair(Some(frame), ["w", "h"]),
            is_turned: is_true(value, "rotated"),
            whole: is_cut.then(|| (size, pair(value.get("spriteSourceSize"), ["x", "y"]))),
        })
    }
}

impl Picture {
    /// The drawing at some place of a sheet.
    fn cut(&self, frame: Frame) -> Option<Self> {
        let (width, height) = frame.size;
        if width <= 0 || height <= 0 {
            return None;
        }
        let (x, y) = (frame.at.0.max(0), frame.at.1.max(0));
        let (across, down) = if frame.is_turned {
            (height, width)
        } else {
            (width, height)
        };
        let (own_width, own_height) = self.size();
        let (across, down) = if x + across > own_width || y + down > own_height {
            if frame.is_turned {
                return None;
            }
            (across.min(own_width - x), down.min(own_height - y))
        } else {
            (across, down)
        };
        if across <= 0 || down <= 0 {
            return None;
        }
        // One on its side has its first column at the top, from right to left.
        let size = if frame.is_turned {
            (down, across)
        } else {
            (across, down)
        };
        let mut drawing = Self::blank(size);
        for (row, points) in (0..size.1).zip(drawing.points.chunks_exact_mut(count(size.0))) {
            for (column, point) in (0..size.0).zip(points) {
                let (from_x, from_y) = if frame.is_turned {
                    (across - 1 - row, column)
                } else {
                    (column, row)
                };
                *point = self.at(x + from_x, y + from_y).unwrap_or_default();
            }
        }
        let Some((whole, to)) = frame.whole else {
            return Some(drawing);
        };
        let mut padded = Self::blank(whole);
        let fits = to.0 >= 0 && to.1 >= 0 && to.0 + size.0 <= whole.0 && to.1 + size.1 <= whole.1;
        if fits {
            padded.copy(&drawing, to);
        } else {
            padded.draw(&drawing, to, Ink::PLAIN);
        }
        Some(padded)
    }
}

/// Whether a name can be the name of a drawing, and leads nowhere else.
pub(crate) fn is_safe(name: &str) -> bool {
    /// The longest one there is.
    const LONGEST: usize = 200;
    let is_plain =
        |sign: char| sign.is_ascii_alphanumeric() || matches!(sign, '_' | '.' | '@' | '-');
    (1..=LONGEST).contains(&name.len()) && name.chars().all(is_plain) && !name.contains("..")
}

/// The name of a file without its ending.
fn stem(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    without_ending(&name).to_owned()
}

fn without_ending(name: &str) -> &str {
    match name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => name,
    }
}

fn objects(value: Option<&Value>) -> impl Iterator<Item = (&String, &Value)> {
    let all = value.and_then(Value::as_object);
    let all = all.into_iter().flat_map(Map::iter);
    all.filter(|(_, value)| value.is_object())
}

/// A text, or a number or a truth in words.
pub(crate) fn text(value: &Value, name: &str) -> Option<String> {
    match value.get(name)? {
        Value::String(text) => Some(text.clone()),
        value @ (Value::Number(_) | Value::Bool(_)) => Some(value.to_string()),
        _ => None,
    }
}

fn integer(value: &Value, name: &str) -> i64 {
    let number = value.get(name).and_then(Value::as_f64).unwrap_or(0.0);
    rounded(number).clamp(i32::MIN.into(), i32::MAX.into())
}

fn is_true(value: &Value, name: &str) -> bool {
    match value.get(name) {
        Some(Value::Bool(is_so)) => *is_so,
        Some(Value::String(text)) => text.eq_ignore_ascii_case("true"),
        _ => false,
    }
}

/// The colours of a palette. Those it does not have are black.
fn colours_of(colours: Option<&Vec<Value>>) -> Palette {
    let part = |value: Option<&Value>| {
        let number = value.and_then(Value::as_f64).unwrap_or(0.0);
        let [low, ..] = whole(number).to_le_bytes();
        low
    };
    let colours = colours.into_iter().flatten().map(|colour| {
        let parts = colour.as_array().filter(|parts| parts.len() >= 3);
        parts.map_or([0; 3], |parts| {
            let mut parts = parts.iter();
            [part(parts.next()), part(parts.next()), part(parts.next())]
        })
    });
    colours.chain(std::iter::repeat([0; 3])).take(256).collect()
}

/// A drawing whose points are numbers of colours, in those colours.
pub(crate) fn coloured(picture: &Picture, palette: &Palette) -> Picture {
    let points = picture.points.iter().map(|&point| {
        let [_, number, _, alpha]: Pixel = point;
        if alpha == 0 {
            return point;
        }
        let colour = palette.get(usize::from(number)).copied();
        let [red, green, blue] = colour.unwrap_or_default();
        [red, green, blue, alpha]
    });
    picture.with(points.collect())
}
