//! JSON whose parts stay in the order they were in, as Gson keeps them. What somebody has written is still like that once
//! something has been added.

use std::fmt::{self, Formatter};

use serde::de::{MapAccess, SeqAccess, Visitor};
use serde::ser::{SerializeMap, SerializeSeq};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Number;

/// Ends a line for some who read it, so Gson does not write it as it is.
pub(crate) fn escaped(written: &str) -> String {
    written
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

/// A value, whose parts stay in the order they were in.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Json {
    Null,
    Bool(bool),
    Number(Number),
    Text(String),
    List(Vec<Self>),
    Object(Vec<(String, Self)>),
}

impl Json {
    /// A part of an object.
    pub(crate) fn get(&self, name: &str) -> Option<&Self> {
        let Self::Object(parts) = self else {
            return None;
        };
        parts
            .iter()
            .find_map(|(key, value)| (key == name).then_some(value))
    }

    /// Puts something in an object, in place of what is there by that name.
    pub(crate) fn put(&mut self, name: &str, value: Self) {
        if let Self::Object(parts) = self {
            match parts.iter_mut().find(|(key, _)| key == name) {
                Some((_, there)) => *there = value,
                None => parts.push((name.to_owned(), value)),
            }
        }
    }

    /// Takes a part out of an object.
    pub(crate) fn take_out(&mut self, name: &str) {
        if let Self::Object(parts) = self {
            parts.retain(|(key, _)| key != name);
        }
    }

    /// The same without what is nothing in an object, which the emulator leaves out of its files.
    pub(crate) fn without_nothing(&self) -> Self {
        match self {
            Self::Object(parts) => {
                let parts = parts.iter().filter(|(_, value)| *value != Self::Null);
                Self::Object(
                    parts
                        .map(|(key, value)| (key.clone(), value.without_nothing()))
                        .collect(),
                )
            }
            Self::List(list) => Self::List(list.iter().map(Self::without_nothing).collect()),
            _ => self.clone(),
        }
    }

    /// The whole number this is, or that a text of it or a list with nothing else in it has, as Gson reads it.
    pub(crate) fn whole(&self) -> Option<i32> {
        match self {
            Self::Text(text) => text.parse().ok(),
            Self::Number(number) => match number.as_i64() {
                // What does not fit loses what is in front, as in Java.
                Some(number) => {
                    let [a, b, c, d, ..] = number.to_le_bytes();
                    Some(i32::from_le_bytes([a, b, c, d]))
                }
                None => number.to_string().split('.').next()?.parse().ok(),
            },
            Self::List(list) => match list.as_slice() {
                [one] => one.whole(),
                _ => None,
            },
            Self::Null | Self::Bool(_) | Self::Object(_) => None,
        }
    }

    /// The text this is, or that is made of a number or of a list with nothing else in it.
    pub(crate) fn words(&self) -> Option<String> {
        match self {
            Self::Text(text) => Some(text.clone()),
            Self::Number(number) => Some(number.to_string()),
            Self::Bool(is) => Some(is.to_string()),
            Self::List(list) => match list.as_slice() {
                [one] => one.words(),
                _ => None,
            },
            Self::Null | Self::Object(_) => None,
        }
    }

    /// The things in a part of an object, if that is a list.
    pub(crate) fn list(&self, name: &str) -> &[Self] {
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
                let mut map = serializer.serialize_map(Some(parts.len()))?;
                for (key, value) in parts {
                    map.serialize_entry(key, value)?;
                }
                map.end()
            }
        }
    }
}

impl fmt::Display for Json {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let written = serde_json::to_string(self).map_err(|_| fmt::Error)?;
        f.write_str(&escaped(&written))
    }
}
