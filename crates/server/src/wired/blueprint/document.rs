//! What is in a code: a blueprint as JSON.
//!
//! The names are the emulator's, and so is what is left out, what stands for something that is not there, and what it takes
//! for a number or a text though it is written as something else.

use std::fmt;
use std::marker::PhantomData;

use polaris_game::furniture::wired::{Blueprint, DrawnBox, DrawnPiece, Family, Form, Pick};
use serde::de::value::MapAccessDeserializer;
use serde::de::{Error, IgnoredAny, MapAccess, SeqAccess, Unexpected, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

use super::Status;
use crate::wired::form;

const FORMAT: &str = "octane.wired.setup";
const VERSION: i32 = 1;

/// How long the name of something can be, and what clients call a family, in the client's units.
const LONGEST_NAME: usize = 100;
const LONGEST_FAMILY: usize = 20;

/// How far something can be from the corner.
const FARTHEST: u32 = 255;

/// How many digits there are at most in the number of something that is picked.
const DIGITS: usize = 5;

/// A blueprint.
#[derive(Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Document {
    format: Words,
    /// Nothing is the only one there is.
    version: Option<Number>,
    anchor_x: Number,
    anchor_y: Number,
    boxes: List<Option<Named<Box>>>,
    furni: List<Option<Named<Piece>>>,
}

/// A box on it.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Box {
    #[serde(rename = "type")]
    name: Words,
    holder: Words,
    dx: Number,
    dy: Number,
    rot: Number,
    fresh: Flag,
    ints: List<Item>,
    text: Words,
    picks: List<Words>,
    picks2: List<Words>,
    furni_sources: List<Item>,
    user_sources: List<Item>,
    variables: List<Words>,
    delay: Number,
    quantifier: Number,
    filter: Flag,
    invert: Flag,
}

/// Something else on it.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Piece {
    #[serde(rename = "type")]
    name: Words,
    dx: Number,
    dy: Number,
    n: Number,
}

/// A number, which can be written as a text. One that is not there is `0`.
#[derive(Debug, Clone, Copy, Default, Serialize)]
#[serde(transparent)]
struct Number(i32);

/// One of several numbers, all of which have to be there.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(transparent)]
struct Item(i32);

/// Something that is so or not, which can be written as a text.
#[derive(Debug, Clone, Copy, Default, Serialize)]
#[serde(transparent)]
struct Flag(bool);

/// A text, which can be written as a number, or none.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(transparent)]
struct Words(Option<String>);

/// Several things. Of more than anybody needs it is only known how many there are, so that nobody can have the hotel remember
/// a million of them.
#[derive(Debug, Clone, Serialize)]
#[serde(transparent)]
struct List<T> {
    items: Vec<T>,
    #[serde(skip)]
    count: usize,
}

impl<T> Default for List<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            count: 0,
        }
    }
}

impl<T> FromIterator<T> for List<T> {
    fn from_iter<I: IntoIterator<Item = T>>(items: I) -> Self {
        let items: Vec<T> = items.into_iter().collect();
        let count = items.len();
        Self { items, count }
    }
}

impl<T> List<T> {
    fn iter(&self) -> std::slice::Iter<'_, T> {
        self.items.iter()
    }

    /// Whether there are no more than so many.
    fn fits(&self, most: i32) -> bool {
        i32::try_from(self.count).is_ok_and(|count| count <= most)
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for List<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Any<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for Any<T> {
            type Value = List<T>;

            fn expecting(&self, expected: &mut fmt::Formatter<'_>) -> fmt::Result {
                expected.write_str("a list")
            }

            fn visit_unit<E: Error>(self) -> Result<List<T>, E> {
                Ok(List::default())
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut all: A) -> Result<List<T>, A::Error> {
                let mut list = List::default();
                while list.count <= Blueprint::MOST_PIECES
                    && let Some(item) = all.next_element()?
                {
                    list.items.push(item);
                    list.count += 1;
                }
                while all.next_element::<IgnoredAny>()?.is_some() {
                    list.count += 1;
                }
                Ok(list)
            }
        }

        from.deserialize_any(Any(PhantomData))
    }
}

impl Default for Document {
    fn default() -> Self {
        Self {
            format: Words::of(FORMAT),
            version: Some(Number(VERSION)),
            anchor_x: Number(0),
            anchor_y: Number(0),
            boxes: List::default(),
            furni: List::default(),
        }
    }
}

impl Words {
    fn of(text: &str) -> Self {
        Self(Some(text.to_owned()))
    }

    fn as_str(&self) -> &str {
        self.0.as_deref().unwrap_or_default()
    }

    fn length(&self) -> usize {
        self.as_str().encode_utf16().count()
    }
}

/// Something with a name for each thing about it. Without those it would be read as well, as a list of them in the same order.
#[derive(Debug, Serialize)]
#[serde(transparent)]
struct Named<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Named<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Any<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for Any<T> {
            type Value = Named<T>;

            fn expecting(&self, expected: &mut fmt::Formatter<'_>) -> fmt::Result {
                expected.write_str("things with names")
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Named<T>, A::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(Named)
            }
        }

        from.deserialize_any(Any(PhantomData))
    }
}

/// Whatever a number, a text or something that is so or not can be written as.
enum Loose {
    Nothing,
    Number(i64),
    Fraction(f64),
    Flag(bool),
    Words(String),
}

impl<'de> Deserialize<'de> for Loose {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Any;

        impl Visitor<'_> for Any {
            type Value = Loose;

            fn expecting(&self, expected: &mut fmt::Formatter<'_>) -> fmt::Result {
                expected.write_str("a number, a text or a flag")
            }

            fn visit_unit<E: Error>(self) -> Result<Loose, E> {
                Ok(Loose::Nothing)
            }

            fn visit_i64<E: Error>(self, number: i64) -> Result<Loose, E> {
                Ok(Loose::Number(number))
            }

            fn visit_u64<E: Error>(self, number: u64) -> Result<Loose, E> {
                Ok(Loose::Number(i64::try_from(number).unwrap_or(i64::MAX)))
            }

            fn visit_f64<E: Error>(self, number: f64) -> Result<Loose, E> {
                Ok(Loose::Fraction(number))
            }

            fn visit_bool<E: Error>(self, flag: bool) -> Result<Loose, E> {
                Ok(Loose::Flag(flag))
            }

            fn visit_str<E: Error>(self, text: &str) -> Result<Loose, E> {
                Ok(Loose::Words(text.to_owned()))
            }
        }

        from.deserialize_any(Any)
    }
}

impl Loose {
    /// The whole number it is, if it is any that a client can have.
    fn number(&self) -> Option<i32> {
        let whole = |number: f64| {
            let is_whole = number.fract() == 0.0 && number.abs() <= f64::from(i32::MAX);
            is_whole.then(|| format!("{number:.0}").parse().ok())?
        };
        match self {
            Self::Number(number) => i32::try_from(*number).ok(),
            Self::Fraction(number) => whole(*number),
            Self::Words(text) => text
                .parse()
                .ok()
                .or_else(|| text.parse().ok().and_then(whole)),
            Self::Nothing | Self::Flag(_) => None,
        }
    }
}

fn no_number<E: Error>() -> E {
    E::invalid_value(Unexpected::Other("something else"), &"a whole number")
}

impl<'de> Deserialize<'de> for Number {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let loose = Loose::deserialize(from)?;
        if matches!(loose, Loose::Nothing) {
            return Ok(Self::default());
        }
        loose.number().map(Self).ok_or_else(no_number)
    }
}

impl<'de> Deserialize<'de> for Item {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let loose = Loose::deserialize(from)?;
        loose.number().map(Self).ok_or_else(no_number)
    }
}

impl<'de> Deserialize<'de> for Flag {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        match Loose::deserialize(from)? {
            Loose::Nothing => Ok(Self(false)),
            Loose::Flag(flag) => Ok(Self(flag)),
            Loose::Words(text) => Ok(Self(text.eq_ignore_ascii_case("true"))),
            Loose::Number(_) | Loose::Fraction(_) => Err(Error::invalid_type(
                Unexpected::Other("a number"),
                &"a flag",
            )),
        }
    }
}

impl<'de> Deserialize<'de> for Words {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        Ok(Self(match Loose::deserialize(from)? {
            Loose::Nothing => None,
            Loose::Number(number) => Some(number.to_string()),
            Loose::Fraction(number) => Some(number.to_string()),
            Loose::Flag(flag) => Some(flag.to_string()),
            Loose::Words(text) => Some(text),
        }))
    }
}

/// The name something has that is picked, by what it is and its place.
fn picked(pick: Pick) -> Words {
    Words(Some(match pick {
        Pick::Box(place) => format!("b{place}"),
        Pick::Piece(place) => format!("f{place}"),
    }))
}

/// What is picked by such a name. There can be some that mean nothing, which are not picked.
fn pick(name: &Words) -> Option<Pick> {
    let name = name.as_str();
    let place = name.get(1..)?;
    let is_place = (1..=DIGITS).contains(&place.len()) && place.bytes().all(|d| d.is_ascii_digit());
    let place = place.parse().ok().filter(|_| is_place)?;
    match name.get(..1)? {
        "b" => Some(Pick::Box(place)),
        "f" => Some(Pick::Piece(place)),
        _ => None,
    }
}

fn items(numbers: &[i32]) -> List<Item> {
    numbers.iter().copied().map(Item).collect()
}

fn numbers(items: &List<Item>) -> Vec<i32> {
    items.iter().map(|Item(number)| *number).collect()
}

/// Whether two numbers say how far something can be from the corner.
fn is_near(offset: (i32, i32)) -> bool {
    offset.0.unsigned_abs() <= FARTHEST && offset.1.unsigned_abs() <= FARTHEST
}

impl Box {
    fn of(drawn: &DrawnBox) -> Self {
        let empty = Form::default();
        let form = drawn.form.as_ref().unwrap_or(&empty);
        let picks = |picks: &[Pick]| picks.iter().copied().map(picked).collect();
        Self {
            name: Words::of(&drawn.name),
            holder: Words::of(&drawn.family),
            dx: Number(drawn.offset.0),
            dy: Number(drawn.offset.1),
            rot: Number(drawn.rotation),
            fresh: Flag(drawn.is_fresh),
            ints: items(&form.numbers),
            text: Words::of(&form.text),
            picks: picks(&drawn.picks),
            picks2: picks(&drawn.second_picks),
            furni_sources: items(&form.furni_sources),
            user_sources: items(&form.user_sources),
            variables: form.variables.iter().map(|name| Words::of(name)).collect(),
            delay: Number(form.delay),
            quantifier: Number(form.quantifier),
            filter: Flag(form.narrows),
            invert: Flag(form.inverts),
        }
    }

    /// Whether it is a form that a client could send, for a box that could be there.
    fn is_sound(&self) -> bool {
        let name = self.name.as_str();
        let is_named = !name.trim().is_empty() && self.name.length() <= LONGEST_NAME;
        let has_family = self.holder.0.is_some() && self.holder.length() <= LONGEST_FAMILY;
        if !is_named || !has_family || !is_near((self.dx.0, self.dy.0)) {
            return false;
        }
        let families = [
            Family::Trigger,
            Family::Effect,
            Family::Condition,
            Family::Extra,
            Family::Selector,
            Family::Maker,
        ];
        let is_family = |family: &Family| family.title() == self.holder.as_str();
        let mut variables = self.variables.iter();
        self.fresh.0
            || (families.iter().any(is_family)
                && self.ints.fits(form::NUMBERS)
                && self.text.length() <= form::TEXT_LENGTH
                && self.picks.fits(form::PICKS)
                && self.picks2.fits(form::PICKS)
                && self.furni_sources.fits(form::FURNI_SOURCES)
                && self.user_sources.fits(form::USER_SOURCES)
                && self.variables.fits(form::VARIABLES)
                && variables.all(|name| name.length() <= form::NAME_LENGTH))
    }

    fn drawn(&self) -> DrawnBox {
        let cut = |words: &Words, most| crate::chat::shorten(words.as_str(), most).to_owned();
        let picks = |names: &List<Words>| names.iter().filter_map(pick).collect();
        let form = self.is_sound().then(|| Form {
            numbers: numbers(&self.ints),
            text: self.text.as_str().to_owned(),
            furni_sources: numbers(&self.furni_sources),
            user_sources: numbers(&self.user_sources),
            variables: self
                .variables
                .iter()
                .map(|name| name.as_str().to_owned())
                .collect(),
            delay: self.delay.0,
            quantifier: self.quantifier.0,
            narrows: self.filter.0,
            inverts: self.invert.0,
            ..Form::default()
        });
        DrawnBox {
            name: cut(&self.name, LONGEST_NAME),
            family: cut(&self.holder, LONGEST_FAMILY),
            offset: (self.dx.0, self.dy.0),
            rotation: self.rot.0,
            is_fresh: self.fresh.0,
            form,
            picks: picks(&self.picks),
            second_picks: picks(&self.picks2),
        }
    }
}

impl Piece {
    fn of(drawn: &DrawnPiece) -> Self {
        Self {
            name: Words::of(&drawn.name),
            dx: Number(drawn.offset.0),
            dy: Number(drawn.offset.1),
            n: Number(i32::try_from(drawn.below).unwrap_or(i32::MAX)),
        }
    }

    /// Something that could be in a room, or nothing.
    fn drawn(&self) -> Option<DrawnPiece> {
        let offset = (self.dx.0, self.dy.0);
        let name = self.name.0.as_ref()?;
        let is_sound = self.name.length() <= LONGEST_NAME && is_near(offset);
        Some(DrawnPiece {
            name: name.clone(),
            offset,
            below: usize::try_from(self.n.0).ok().filter(|_| is_sound)?,
        })
    }
}

impl Document {
    pub(super) fn of(blueprint: &Blueprint) -> Self {
        let boxes = blueprint
            .boxes
            .iter()
            .map(|drawn| Some(Named(Box::of(drawn))));
        let pieces = blueprint.pieces.iter();
        let pieces = pieces.map(|piece| piece.as_ref().map(|piece| Named(Piece::of(piece))));
        Self {
            anchor_x: Number(blueprint.corner.0),
            anchor_y: Number(blueprint.corner.1),
            boxes: boxes.collect(),
            furni: pieces.collect(),
            ..Self::default()
        }
    }

    pub(super) fn written(&self) -> String {
        super::report::written(self)
    }

    /// # Errors
    ///
    /// Why it is none that can be built.
    pub(super) fn read(text: &str) -> Result<Self, Status> {
        let document = serde_json::from_str(text);
        let Named(document): Named<Self> = document.map_err(|_| Status::Unreadable)?;
        if document.format.as_str() != FORMAT {
            Err(Status::Unreadable)
        } else if document.version.is_some_and(|version| version.0 != VERSION) {
            Err(Status::Unknown)
        } else if document.boxes.count > Blueprint::MOST_BOXES
            || document.furni.count > Blueprint::MOST_PIECES
        {
            Err(Status::TooMany)
        } else {
            Ok(document)
        }
    }

    pub(super) fn drawn(&self) -> Blueprint {
        let nothing = Box::default();
        let boxes = self.boxes.iter();
        let boxes = boxes.map(|drawn| {
            drawn
                .as_ref()
                .map_or(&nothing, |Named(drawn)| drawn)
                .drawn()
        });
        let pieces = self.furni.iter();
        let pieces = pieces.map(|piece| piece.as_ref().and_then(|Named(piece)| piece.drawn()));
        Blueprint {
            corner: (self.anchor_x.0, self.anchor_y.0),
            boxes: boxes.collect(),
            pieces: pieces.collect(),
        }
    }
}
