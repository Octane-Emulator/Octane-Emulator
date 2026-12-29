//! Reading what comes with something that is asked, as leniently as the emulator does.
//!
//! Websites are written in languages that care little whether something is a number or a text that looks like one. A
//! number may come as a text, a text as a number, and what is empty is as if it was not there. What cannot be read at
//! all fails the whole of it, and before that is known nothing is said of what is wrong with the rest. Of what is wrong
//! only one thing is said: about the field whose name comes first in the alphabet.

use std::collections::BTreeMap;
use std::str::FromStr;

use serde_json::{Map, Value};

use super::Reply;
use crate::navigator::trim;
use crate::soundboard::folder::is_blank;

/// What comes with something that is asked.
pub(super) struct Data<'a> {
    fields: &'a Map<String, Value>,
    /// What is wrong with which field.
    faults: BTreeMap<&'static str, &'static str>,
    is_garbled: bool,
}

/// How long a text is, as the emulator counts.
fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// A number as somebody has written it.
fn written(text: &str) -> Option<f64> {
    let text = trim(text);
    // Java writes some of its numbers with their kind behind them.
    let digits = text.strip_suffix(['d', 'D', 'f', 'F']).unwrap_or(text);
    let is_number = digits.contains(|sign: char| sign.is_ascii_digit());
    digits.parse().ok().filter(|_| is_number)
}

/// This as a whole number, if it is one.
fn whole<N: FromStr>(number: f64) -> Option<N> {
    // Writing it out is the one way that rounds nothing off.
    let is_whole = number.is_finite() && number.fract() == 0.0 && number.abs() < 1e19;
    is_whole.then(|| format!("{number:.0}"))?.parse().ok()
}

fn number(value: &Value) -> Option<i32> {
    match value {
        Value::Number(number) => match number.as_i64() {
            Some(number) => i32::try_from(number).ok(),
            None => whole(number.as_f64()?),
        },
        Value::String(text) => match text.parse() {
            Ok(number) => Some(number),
            Err(_) => whole(written(text)?),
        },
        _ => None,
    }
}

impl<'a> Data<'a> {
    pub(super) const fn new(fields: &'a Map<String, Value>) -> Self {
        Self {
            fields,
            faults: BTreeMap::new(),
            is_garbled: false,
        }
    }

    /// What is read of a field that is there.
    fn read<T>(&mut self, name: &str, read: impl FnOnce(&Value) -> Option<T>) -> Option<T> {
        let read = read(self.fields.get(name)?);
        self.is_garbled |= read.is_none();
        read
    }

    /// Notes what is wrong with a field, if it is not as it should be.
    pub(super) fn insist(&mut self, is_right: bool, name: &'static str, fault: &'static str) {
        if !is_right {
            self.faults.entry(name).or_insert(fault);
        }
    }

    /// A number, or this if there is none.
    pub(super) fn number(&mut self, name: &str, otherwise: i32) -> i32 {
        let read = self.read(name, |value| match value {
            Value::Null => Some(otherwise),
            value => number(value),
        });
        read.unwrap_or(otherwise)
    }

    /// A number that may be longer than others, or zero.
    pub(super) fn long(&mut self, name: &str) -> i64 {
        let read = self.read(name, |value| match value {
            Value::Null => Some(0),
            Value::Number(number) => number.as_i64().or_else(|| whole(number.as_f64()?)),
            Value::String(text) => text.parse().ok().or_else(|| whole(written(text)?)),
            _ => None,
        });
        read.unwrap_or_default()
    }

    /// A number, if there is one.
    pub(super) fn some_number(&mut self, name: &str) -> Option<i32> {
        let read = self.read(name, |value| match value {
            Value::Null => Some(None),
            value => number(value).map(Some),
        });
        read.flatten()
    }

    /// Texts, if there are any. One that is said to be nothing is empty.
    pub(super) fn texts(&mut self, name: &str) -> Option<Vec<String>> {
        let read = self.read(name, |value| match value {
            Value::Null => Some(None),
            Value::Array(texts) => {
                let texts = texts.iter().map(|text| match text {
                    Value::Null => Some(String::new()),
                    Value::String(text) => Some(text.clone()),
                    Value::Number(_) | Value::Bool(_) => Some(text.to_string()),
                    _ => None,
                });
                texts.collect::<Option<Vec<_>>>().map(Some)
            }
            _ => None,
        });
        read.flatten()
    }

    /// A number above zero.
    pub(super) fn positive(&mut self, name: &'static str, fault: &'static str) -> i32 {
        let number = self.number(name, 0);
        self.insist(number > 0, name, fault);
        number
    }

    /// Whose number is asked for.
    pub(super) fn user(&mut self) -> i32 {
        self.positive("user_id", "invalid user")
    }

    /// Whether something is so. What does not say yes says no.
    pub(super) fn flag(&mut self, name: &str) -> bool {
        self.some_flag(name).unwrap_or(false)
    }

    /// Whether something is so, if that is said.
    pub(super) fn some_flag(&mut self, name: &str) -> Option<bool> {
        let read = self.read(name, |value| match value {
            Value::Null => Some(None),
            Value::Bool(is_so) => Some(Some(*is_so)),
            Value::String(text) => Some(Some(text.eq_ignore_ascii_case("true"))),
            _ => None,
        });
        read.flatten()
    }

    /// A text, or this if there is none. One that is said to be nothing is that.
    pub(super) fn text(&mut self, name: &str, otherwise: Option<&str>) -> Option<String> {
        let otherwise = otherwise.map(str::to_owned);
        if !self.fields.contains_key(name) {
            return otherwise;
        }
        let read = self.read(name, |value| match value {
            Value::Null => Some(None),
            Value::String(text) => Some(Some(text.clone())),
            Value::Number(_) | Value::Bool(_) => Some(Some(value.to_string())),
            _ => None,
        });
        read.flatten()
    }

    /// A text of at most so many signs.
    pub(super) fn short(
        &mut self,
        name: &'static str,
        otherwise: Option<&str>,
        most: usize,
        fault: &'static str,
    ) -> Option<String> {
        let text = self.text(name, otherwise);
        let fits = text.as_ref().is_none_or(|text| length(text) <= most);
        self.insist(fits, name, fault);
        text
    }

    /// The same, and there has to be something in it.
    pub(super) fn words(&mut self, name: &'static str, most: usize, fault: &'static str) -> String {
        let text = self.short(name, None, most, fault).unwrap_or_default();
        self.insist(!is_blank(&text), name, fault);
        text
    }

    /// A text that is an address on the web, or nothing.
    pub(super) fn link(&mut self, name: &'static str, fault: &'static str) -> Option<String> {
        let link = self.short(name, Some(""), 2048, fault);
        let is_one = |link: &str| {
            let rest = link
                .strip_prefix("http://")
                .or_else(|| link.strip_prefix("https://"));
            let ends_line = ['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'];
            link.is_empty()
                || rest.is_some_and(|rest| !rest.is_empty() && !rest.contains(ends_line))
        };
        self.insist(link.as_deref().is_none_or(is_one), name, fault);
        link
    }

    /// Whether everything could be read and was right.
    pub(super) fn verdict(&self) -> Result<(), Reply> {
        if self.is_garbled {
            return Err(Reply::failed());
        }
        let fault = self.faults.values().next();
        fault.map_or(Ok(()), |fault| Err(Reply::refused(*fault)))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::number;

    #[test]
    fn a_number_is_one_however_it_is_written() {
        for (written, meant) in [
            (json!(5), Some(5)),
            (json!("5"), Some(5)),
            (json!(" 5.0 "), Some(5)),
            (json!("1e2"), Some(100)),
            (json!("5d"), Some(5)),
            (json!(-0.0), Some(0)),
            (json!(5.5), None),
            (json!(2_147_483_648_u32), None),
            (json!("2147483647"), Some(i32::MAX)),
            (json!("inf"), None),
            (json!("five"), None),
            (json!(""), None),
            (json!(true), None),
        ] {
            assert_eq!(number(&written), meant, "{written}");
        }
    }
}
