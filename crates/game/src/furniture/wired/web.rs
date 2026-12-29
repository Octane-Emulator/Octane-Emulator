//! The keys by which programs get at the variables of a room over the web.
//!
//! An extra holds them for the room it stands in: one with which they can be read, and one with which they can be changed as
//! well. Nobody but whoever has the box ever sees them, and they are only good as long as it is theirs.

use std::fmt;

use crate::furniture::ItemId;

/// A key. It is never shown where anybody could write it down by mistake.
#[derive(Clone, PartialEq, Eq)]
pub struct WebKey(String);

impl WebKey {
    /// How long one is.
    pub const LENGTH: usize = 43;

    /// A key somebody has written, if it is one: letters, digits, `-` and `_`.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let is_plain = |sign: u8| sign.is_ascii_alphanumeric() || matches!(sign, b'-' | b'_');
        let is_one = text.len() == Self::LENGTH && text.bytes().all(is_plain);
        is_one.then(|| Self(text.to_owned()))
    }

    /// The key as it is written. It is for whoever has the box and for the database.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for WebKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("WebKey(..)")
    }
}

/// The keys a box holds, and what can be done with them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WebKeys {
    /// The box they were made for, and whose it was then, if anybody has said so.
    pub of: Option<(ItemId, i32)>,
    /// The one for reading.
    pub read: Option<WebKey>,
    /// The one for changing things too.
    pub write: Option<WebKey>,
    /// Whether that one can take variables from everybody at once.
    pub clears: bool,
}

impl WebKeys {
    /// The same for a box of somebody. There are none if they were made for another, or for somebody else.
    #[must_use]
    pub fn bound_to(self, id: ItemId, owner: i32) -> Self {
        let of = Some((id, owner));
        if self.of == of && owner > 0 && id.get() > 0 {
            Self {
                clears: self.clears && self.write.is_some(),
                ..self
            }
        } else {
            Self {
                of,
                ..Self::default()
            }
        }
    }

    /// The same once whoever has them has sent in a form. A key they send is not looked at, for a form can only have one
    /// forgotten: by sending nothing in its place.
    #[must_use]
    pub(super) fn after(&self, text: &str, clears: bool) -> Self {
        let (read, write) = text.split_once('\t').unwrap_or((text, ""));
        let kept = |key: &Option<WebKey>, sent: &str| key.clone().filter(|_| !sent.is_empty());
        let write = kept(&self.write, write);
        Self {
            of: self.of,
            read: kept(&self.read, read),
            clears: clears && write.is_some(),
            write,
        }
    }

    /// The same with a new key in place of one of them.
    #[must_use]
    pub(crate) fn with(self, key: WebKey, is_for_reading: bool) -> Self {
        if is_for_reading {
            Self {
                read: Some(key),
                ..self
            }
        } else {
            Self {
                write: Some(key),
                ..self
            }
        }
    }

    /// What their form has on it for whoever has them, or for anybody else.
    pub(super) fn on_a_form(&self, is_theirs: bool) -> String {
        let text = |key: &Option<WebKey>| {
            let key = key.as_ref().filter(|_| is_theirs);
            key.map_or(String::new(), |key| key.text().to_owned())
        };
        format!("{}\t{}", text(&self.read), text(&self.write))
    }
}

#[cfg(test)]
mod tests {
    use super::{ItemId, WebKey, WebKeys};

    fn key(sign: char) -> Option<WebKey> {
        WebKey::read(&sign.to_string().repeat(WebKey::LENGTH))
    }

    #[test]
    fn a_key_has_so_many_plain_signs() {
        assert!(key('a').is_some() && key('_').is_some() && key('-').is_some());
        assert!(key('+').is_none() && key('é').is_none());
        assert!(WebKey::read("a").is_none());
        assert_eq!(format!("{:?}", key('a')), "Some(WebKey(..))");
    }

    #[test]
    fn a_form_can_only_have_a_key_forgotten() {
        let keys = WebKeys {
            of: Some((ItemId::new(5), 7)),
            read: key('r'),
            write: key('w'),
            clears: false,
        };
        assert_eq!(keys.after("x\ty", true).read, keys.read);
        assert!(keys.after("x\ty", true).clears);
        let without = keys.after("x\t", true);
        assert_eq!((without.write, without.clears), (None, false));
        assert_eq!(keys.after("x", false).write, None);
        assert_eq!(keys.on_a_form(false), "\t");
    }

    #[test]
    fn keys_are_good_for_one_box_and_one_owner() {
        let keys = WebKeys {
            of: Some((ItemId::new(5), 7)),
            read: key('r'),
            ..WebKeys::default()
        };
        assert_eq!(keys.clone().bound_to(ItemId::new(5), 7).read, key('r'));
        assert_eq!(keys.clone().bound_to(ItemId::new(6), 7).read, None);
        assert_eq!(keys.bound_to(ItemId::new(5), 8).read, None);
    }
}
