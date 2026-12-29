//! What programs send along, and what they are told.
//!
//! They are taken at their word: a field nobody knows, one that is there twice, or anything after the end is not what they
//! meant, and nothing is done then.

use std::fmt;

use serde::de::{DeserializeSeed, Error as _, MapAccess, SeqAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserializer, Serialize, Serializer};

use super::refusal::Refusal;

/// How deep one thing may be in another, and how long a text or a name can be in the client's units.
const DEEPEST: usize = 4;
const LONGEST: usize = 256;

/// Something a program has sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Value {
    Nothing,
    Sign(bool),
    /// A number, if it is a whole one that fits.
    Number(Option<i32>),
    Text(String),
    List(Vec<Self>),
    Object(Object),
}

/// The fields of something, in the order they came in.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Object(Vec<(String, Value)>);

/// A whole number in a text, written as numbers are.
pub(super) fn whole(text: &str) -> Option<i32> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let is_plain = digits == "0" || !digits.starts_with('0');
    let is_number = !digits.is_empty() && digits.bytes().all(|sign| sign.is_ascii_digit());
    text.parse().ok().filter(|_| is_plain && is_number)
}

impl Value {
    /// The number a variable is to be. A text will do as well.
    pub(super) fn number(&self) -> Option<i32> {
        match self {
            Self::Number(number) => *number,
            Self::Text(text) => whole(text),
            _ => None,
        }
    }

    pub(super) fn text(&self) -> Result<&str, Refusal> {
        match self {
            Self::Text(text) => Ok(text),
            _ => Err(Refusal::Request),
        }
    }

    pub(super) fn list(&self) -> Result<&[Self], Refusal> {
        match self {
            Self::List(list) => Ok(list),
            _ => Err(Refusal::Request),
        }
    }

    pub(super) fn object(&self) -> Result<&Object, Refusal> {
        match self {
            Self::Object(object) => Ok(object),
            _ => Err(Refusal::Request),
        }
    }
}

impl Object {
    /// What a program has sent, which has to be an object and nothing after it.
    pub(super) fn read(body: &[u8]) -> Result<Self, Refusal> {
        let mut reader = serde_json::Deserializer::from_slice(body);
        let read = Reader { depth: 0 }.deserialize(&mut reader);
        let read = read.and_then(|value| reader.end().map(|()| value));
        match read {
            Ok(Value::Object(object)) => Ok(object),
            _ => Err(Refusal::Request),
        }
    }

    pub(super) fn get(&self, name: &str) -> Option<&Value> {
        let found = self.0.iter().find(|(other, _)| other == name);
        found.map(|(_, value)| value)
    }

    pub(super) fn fields(&self) -> &[(String, Value)] {
        &self.0
    }

    /// Whether there is nothing in it but these.
    pub(super) fn only(&self, names: &[&str]) -> Result<(), Refusal> {
        let is_known = |(name, _): &(String, Value)| names.contains(&name.as_str());
        if self.0.iter().all(is_known) {
            Ok(())
        } else {
            Err(Refusal::Request)
        }
    }

    /// The same with one field that has this in it.
    pub(super) fn with(name: &str, value: Value) -> Self {
        Self(vec![(name.to_owned(), value)])
    }
}

/// Reads something that is so deep in something else.
struct Reader {
    depth: usize,
}

impl Reader {
    fn within<E: serde::de::Error>(&self) -> Result<Self, E> {
        let depth = self.depth + 1;
        if depth > DEEPEST {
            return Err(E::custom("too deep"));
        }
        Ok(Self { depth })
    }
}

fn is_short(text: &str) -> bool {
    text.encode_utf16().count() <= LONGEST
}

impl<'de> DeserializeSeed<'de> for Reader {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Reader {
    type Value = Value;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("anything")
    }

    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Nothing)
    }

    fn visit_bool<E>(self, is_so: bool) -> Result<Value, E> {
        Ok(Value::Sign(is_so))
    }

    fn visit_i64<E>(self, number: i64) -> Result<Value, E> {
        Ok(Value::Number(i32::try_from(number).ok()))
    }

    fn visit_u64<E>(self, number: u64) -> Result<Value, E> {
        Ok(Value::Number(i32::try_from(number).ok()))
    }

    fn visit_f64<E>(self, number: f64) -> Result<Value, E> {
        // This is how nothing with a sign before it is read. Whatever else comes here is not whole, or far too great.
        let is_nothing = number == 0.0 && number.is_sign_negative();
        Ok(Value::Number(is_nothing.then_some(0)))
    }

    fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<Value, E> {
        if is_short(text) {
            Ok(Value::Text(text.to_owned()))
        } else {
            Err(E::custom("too long"))
        }
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Value, A::Error> {
        let mut list = Vec::new();
        while let Some(item) = items.next_element_seed(ReadIn(&self))? {
            list.push(item);
        }
        Ok(Value::List(list))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut fields: A) -> Result<Value, A::Error> {
        let mut object = Object::default();
        while let Some(name) = fields.next_key::<String>()? {
            if !is_short(&name) || object.get(&name).is_some() {
                return Err(A::Error::custom("a name that is too long, or there twice"));
            }
            let value = fields.next_value_seed(ReadIn(&self))?;
            object.0.push((name, value));
        }
        Ok(Value::Object(object))
    }
}

/// Reads something in what another reads.
struct ReadIn<'a>(&'a Reader);

impl<'de> DeserializeSeed<'de> for ReadIn<'_> {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        self.0.within()?.deserialize(deserializer)
    }
}

/// Fields that are written in this order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Fields<T>(pub(super) Vec<(String, T)>);

impl<T: Serialize> Serialize for Fields<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (name, value) in &self.0 {
            map.serialize_entry(name, value)?;
        }
        map.end()
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "the tests are to fail then")]
mod tests {
    use super::{Object, Value, whole};

    #[test]
    fn a_number_is_only_one_if_it_is_written_as_numbers_are() {
        for (text, number) in [("0", 0), ("-0", 0), ("12", 12), ("-2147483648", i32::MIN)] {
            assert_eq!(whole(text), Some(number));
        }
        for text in ["", "-", "+1", "01", "1.0", " 1", "2147483648", "x"] {
            assert_eq!(whole(text), None, "{text}");
        }
    }

    #[test]
    fn what_programs_send_has_to_be_an_object_and_nothing_else() {
        let good = Object::read(br#"{"value":"5","x":[1,1.5,-0]}"#).unwrap();
        assert_eq!(good.get("value").and_then(Value::number), Some(5));
        let numbers = [Some(1), None, Some(0)].map(Value::Number);
        assert_eq!(good.get("x").unwrap().list().unwrap(), numbers);
        for bad in [
            "",
            "[]",
            "5",
            "{",
            "{}x",
            "{} {}",
            r#"{"a":1,"a":2}"#,
            "{'a':1}",
            r#"{"a":[[[[1]]]]}"#,
            "{\"a\":\"\u{1}\"}",
        ] {
            assert!(Object::read(bad.as_bytes()).is_err(), "{bad}");
        }
        assert!(Object::read(b"{\"a\":\"\xff\"}").is_err());
        assert!(Object::read(br#"{"a":[[[1]]]}"#).is_ok());
        let long = format!(r#"{{"a":"{}"}}"#, "x".repeat(257));
        assert!(Object::read(long.as_bytes()).is_err());
    }
}
