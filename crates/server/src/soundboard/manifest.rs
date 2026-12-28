//! The list the client finds sounds in, `SoundData.json`. Somebody writes in it by hand as well, so what is not ours stays
//! as and where it was.

use std::fmt::{self, Formatter};
use std::io;
use std::path::{Path, PathBuf};

use serde::de::{MapAccess, SeqAccess, Visitor};
use serde::ser::{SerializeMap, SerializeSeq};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Number;
use serde_json::ser::PrettyFormatter;

use super::folder::SyncError;

/// A value, whose parts stay in the order they were in.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Json {
    Null,
    Bool(bool),
    Number(Number),
    Text(String),
    List(Vec<Self>),
    Object(Vec<(String, Self)>),
}

impl Json {
    /// A part of an object.
    pub(super) fn get(&self, name: &str) -> Option<&Self> {
        let Self::Object(parts) = self else {
            return None;
        };
        parts
            .iter()
            .find_map(|(key, value)| (key == name).then_some(value))
    }

    /// Puts something in an object, in place of what is there by that name.
    pub(super) fn put(&mut self, name: &str, value: Self) {
        if let Self::Object(parts) = self {
            match parts.iter_mut().find(|(key, _)| key == name) {
                Some((_, there)) => *there = value,
                None => parts.push((name.to_owned(), value)),
            }
        }
    }

    /// The text of a part of an object, if there is such a part. One that is a number is one as well.
    pub(super) fn text(&self, name: &str) -> Result<Option<String>, SyncError> {
        Ok(Some(match self.get(name) {
            None => return Ok(None),
            Some(Self::Text(text)) => text.clone(),
            Some(Self::Number(number)) => number.to_string(),
            Some(Self::Bool(is)) => is.to_string(),
            Some(Self::Null | Self::List(_) | Self::Object(_)) => {
                return Err(SyncError::NoText(name.to_owned()));
            }
        }))
    }

    /// The things in a part of an object, if that is a list.
    pub(super) fn list(&self, name: &str) -> &[Self] {
        match self.get(name) {
            Some(Self::List(list)) => list,
            _ => &[],
        }
    }
}

impl<'de> Deserialize<'de> for Json {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Reader;

        impl<'de> Visitor<'de> for Reader {
            type Value = Json;

            fn expecting(&self, f: &mut Formatter<'_>) -> fmt::Result {
                f.write_str("JSON")
            }

            fn visit_unit<E>(self) -> Result<Json, E> {
                Ok(Json::Null)
            }

            fn visit_bool<E>(self, is: bool) -> Result<Json, E> {
                Ok(Json::Bool(is))
            }

            fn visit_i64<E>(self, number: i64) -> Result<Json, E> {
                Ok(Json::Number(number.into()))
            }

            fn visit_u64<E>(self, number: u64) -> Result<Json, E> {
                Ok(Json::Number(number.into()))
            }

            fn visit_f64<E>(self, number: f64) -> Result<Json, E> {
                Ok(Number::from_f64(number).map_or(Json::Null, Json::Number))
            }

            fn visit_str<E>(self, text: &str) -> Result<Json, E> {
                Ok(Json::Text(text.to_owned()))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Json, A::Error> {
                let mut list = Vec::new();
                while let Some(one) = seq.next_element()? {
                    list.push(one);
                }
                Ok(Json::List(list))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Json, A::Error> {
                let mut object = Json::Object(Vec::new());
                while let Some((key, value)) = map.next_entry::<String, Json>()? {
                    object.put(&key, value);
                }
                Ok(object)
            }
        }

        deserializer.deserialize_any(Reader)
    }
}

impl Serialize for Json {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Null => serializer.serialize_unit(),
            Self::Bool(is) => serializer.serialize_bool(*is),
            Self::Number(number) => number.serialize(serializer),
            Self::Text(text) => serializer.serialize_str(text),
            Self::List(list) => {
                let mut seq = serializer.serialize_seq(Some(list.len()))?;
                for one in list {
                    seq.serialize_element(one)?;
                }
                seq.end()
            }
            Self::Object(parts) => {
                // What is nothing is left out, as the emulator does.
                let parts = parts.iter().filter(|(_, value)| *value != Self::Null);
                let mut map = serializer.serialize_map(Some(parts.clone().count()))?;
                for (key, value) in parts {
                    map.serialize_entry(key, value)?;
                }
                map.end()
            }
        }
    }
}

/// Reads the list. One that is not there is one with nothing in it.
pub(super) fn read(path: &Path) -> Result<Json, SyncError> {
    if !path.exists() {
        let categories = ("categories".to_owned(), Json::List(Vec::new()));
        return Ok(Json::Object(vec![categories]));
    }
    let text = std::fs::read_to_string(path)?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let manifest: Json = serde_json::from_str(text).map_err(SyncError::Unreadable)?;
    match manifest {
        Json::Object(_) => Ok(manifest),
        _ => Err(SyncError::NoObject(path.to_owned())),
    }
}

/// Writes the list, and keeps the one from before beside it. Until it is all written nothing of the old one is gone.
pub(super) fn write(path: &Path, manifest: &Json) -> Result<(), SyncError> {
    let mut written = Vec::new();
    let format = PrettyFormatter::with_indent(b"    ");
    let mut serializer = serde_json::Serializer::with_formatter(&mut written, format);
    manifest
        .serialize(&mut serializer)
        .map_err(SyncError::Unreadable)?;
    let mut text = String::from_utf8(written)
        .map_err(io::Error::other)?
        // They end a line for some who read it.
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029");
    text.push('\n');
    if path.exists() {
        if std::fs::read_to_string(path)?.contains("\r\n") {
            text = text.replace('\n', "\r\n");
        }
        std::fs::copy(path, beside(path, ".bak"))?;
    }
    let whole = beside(path, ".tmp");
    std::fs::write(&whole, text)?;
    Ok(std::fs::rename(whole, path)?)
}

/// A file in the same folder that is called the same, with this after it.
fn beside(path: &Path, ending: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(ending);
    path.with_file_name(name)
}
