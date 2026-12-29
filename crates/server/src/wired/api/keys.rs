//! Who is let at the variables of a room.
//!
//! Keys are compared by their digests, and all of them whatever comes of the first, so that how long it takes says nothing. They
//! are never written down anywhere, and an answer never says one.

use polaris_game::furniture::wired::{WebKey, WebKeys};
use sha2::{Digest, Sha256};

use super::refusal::Refusal;

/// The digest of a key.
type Print = [u8; 32];

/// A key somebody has sent.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Presented {
    print: Print,
    /// Whether only the one for changing things will do.
    is_for_writing: bool,
}

/// All that somebody has sent. The first is the one that counts for how much they may ask.
pub(super) struct Bunch {
    first: Presented,
    others: Vec<Presented>,
}

/// What some keys are good for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Access {
    Read,
    Write,
}

fn print(key: &WebKey) -> Print {
    Sha256::digest(key.text()).into()
}

fn is_same(one: &Print, other: &Print) -> bool {
    let differs = one
        .iter()
        .zip(other)
        .fold(0, |all, (one, other)| all | (one ^ other));
    std::hint::black_box(differs) == 0
}

/// What a header says, if it says anything.
fn said(header: &str) -> Option<&str> {
    Some(header.trim()).filter(|header| !header.is_empty())
}

/// A key in the way any program can send one.
fn bearer<'a>(authorization: &'a str, other: &'a str) -> Option<&'a str> {
    let scheme = authorization.get(..7).filter(|_| authorization.len() > 7);
    if scheme.is_some_and(|scheme| scheme.eq_ignore_ascii_case("bearer ")) {
        return authorization.get(7..).map(str::trim);
    }
    said(other)
}

impl Bunch {
    /// The keys in the headers of a request.
    pub(super) fn read<'a>(header: impl Fn(&str) -> &'a str) -> Result<Self, Refusal> {
        let sent = [
            (said(header("x-wired-write-key")), true),
            (said(header("x-wired-read-key")), false),
            (bearer(header("authorization"), header("x-api-key")), false),
        ];
        let keys = sent.into_iter().filter_map(|(key, is_for_writing)| {
            let key = WebKey::read(key?).ok_or(Refusal::KeyInvalid);
            Some(key.map(|key| Presented {
                print: print(&key),
                is_for_writing,
            }))
        });
        let mut keys = keys.collect::<Result<Vec<_>, _>>()?.into_iter();
        Ok(Self {
            first: keys.next().ok_or(Refusal::KeyMissing)?,
            others: keys.collect(),
        })
    }

    /// What tells them apart from others without saying what they are.
    pub(super) fn mark(&self) -> [u8; 16] {
        std::array::from_fn(|index| self.first.print.get(index).copied().unwrap_or_default())
    }

    /// What they are good for with the keys of a box: nothing if any of them is not one of those.
    pub(super) fn open(&self, keys: &WebKeys) -> Option<Access> {
        let [read, write] = [&keys.read, &keys.write].map(|key| key.as_ref().map(print));
        let mut best = Access::Read;
        for sent in std::iter::once(&self.first).chain(&self.others) {
            let opens = |own: &Option<Print>| own.is_some_and(|own| is_same(&own, &sent.print));
            let (reads, writes) = (opens(&read), opens(&write));
            match (writes, reads) {
                (true, _) => best = Access::Write,
                (false, true) if !sent.is_for_writing => {}
                _ => return None,
            }
        }
        Some(best)
    }
}

#[cfg(test)]
mod tests {
    use super::{Access, Bunch, Refusal, WebKey, WebKeys};

    fn key(sign: &str) -> String {
        sign.repeat(WebKey::LENGTH)
    }

    fn opened(headers: &[(&str, &str)]) -> Result<Option<Access>, Refusal> {
        let own = WebKeys {
            read: WebKey::read(&key("r")),
            write: WebKey::read(&key("w")),
            ..WebKeys::default()
        };
        let header = |name: &str| {
            let found = headers.iter().find(|(own, _)| *own == name);
            found.map_or("", |(_, value)| *value)
        };
        Bunch::read(header).map(|keys| keys.open(&own))
    }

    #[test]
    fn every_key_that_is_sent_has_to_be_one_of_the_room() {
        let (read, write, other) = (key("r"), key("w"), key("o"));
        let own = [("x-wired-read-key", &*read), ("x-wired-write-key", &*write)];
        assert_eq!(opened(&own), Ok(Some(Access::Write)));
        assert_eq!(opened(&own[..1]), Ok(Some(Access::Read)));
        let with_other = [("x-wired-read-key", &*read), ("x-api-key", &*other)];
        assert_eq!(opened(&with_other), Ok(None));
        let wrong_way = [("x-wired-write-key", &*read)];
        assert_eq!(opened(&wrong_way), Ok(None));
        let either_way = [("x-wired-read-key", &*write)];
        assert_eq!(opened(&either_way), Ok(Some(Access::Write)));
    }

    #[test]
    fn a_key_can_be_sent_the_older_way() {
        let bearer = format!("bearer {}", key("w"));
        assert_eq!(
            opened(&[("authorization", &bearer)]),
            Ok(Some(Access::Write))
        );
        assert_eq!(
            opened(&[("authorization", "Basic x"), ("x-api-key", &key("r"))]),
            Ok(Some(Access::Read))
        );
        assert_eq!(opened(&[("x-api-key", " ")]), Err(Refusal::KeyMissing));
        assert_eq!(opened(&[("x-api-key", "short")]), Err(Refusal::KeyInvalid));
    }
}
