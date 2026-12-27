//! What a page shows to be believed: a few words with a signature under them.
//!
//! There are two. One lets a page come back for a month and is good for one time, for it is changed for
//! the next whenever it is used. The other lets it ask for things for a day. Both are bound to the
//! password somebody had when they got it, so a new password ends them. They are the emulator's, letter
//! for letter in what they say, so a page that has one of its tokens keeps it.

use std::sync::{Mutex, OnceLock, PoisonError};

use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD_NO_PAD, URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use super::care::Secret;
use crate::store::{Store, StoreError};

const LONGEST: usize = 2048;
/// `{"alg":"HS256","typ":"JWT"}`
const KIND: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9";

/// What is said in a token that lets a page come back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Return {
    /// Who.
    #[serde(rename = "sub")]
    pub user: i32,
    /// All that followed on one login.
    #[serde(rename = "fid")]
    pub family: String,
    /// How many there have been of those.
    #[serde(rename = "v")]
    pub version: i32,
    /// When it was given, in seconds since 1970.
    #[serde(rename = "iat", default)]
    pub given: i64,
    /// Until when it is good.
    #[serde(rename = "exp")]
    pub until: i64,
    typ: String,
    /// What it has to do with their password.
    #[serde(rename = "cred")]
    pub credential: String,
}

impl Return {
    /// Says this.
    #[must_use]
    pub fn new(
        (user, credential): (i32, String),
        (family, version): (String, i32),
        (given, until): (i64, i64),
    ) -> Self {
        Self {
            user,
            family,
            version,
            given,
            until,
            typ: "refresh".to_owned(),
            credential,
        }
    }
}

/// What is said in a token that lets a page ask for things.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pass {
    /// Who.
    #[serde(rename = "sub")]
    pub user: i32,
    /// When it was given, in seconds since 1970.
    #[serde(rename = "iat", default)]
    pub given: i64,
    /// Until when it is good.
    #[serde(rename = "exp")]
    pub until: i64,
    typ: String,
    /// How often all of theirs have been called in.
    #[serde(rename = "ver")]
    pub version: i64,
    /// What it has to do with their password.
    #[serde(rename = "cred")]
    pub credential: String,
}

impl Pass {
    /// Says this.
    #[must_use]
    pub fn new(
        (user, credential): (i32, String),
        version: i64,
        (given, until): (i64, i64),
    ) -> Self {
        Self {
            user,
            given,
            until,
            typ: "access".to_owned(),
            version,
            credential,
        }
    }
}

/// Something that can be said in a token.
pub trait Word: Serialize + for<'a> Deserialize<'a> {
    /// Whether it is good at this time.
    fn is_good(&self, now: i64) -> bool;
}

impl Word for Return {
    fn is_good(&self, now: i64) -> bool {
        self.typ == "refresh" && self.until > now
    }
}

impl Word for Pass {
    fn is_good(&self, now: i64) -> bool {
        self.typ == "access" && self.until > now && self.user > 0 && self.version >= 0
    }
}

/// What tokens are signed with.
#[derive(Debug)]
pub struct Seal {
    setting: &'static str,
    given: Secret,
    made: OnceLock<Secret>,
    /// Held while one is made up, so that there are not two.
    making: Mutex<()>,
}

impl Seal {
    /// Signs with this, or with something made up that is written down under this setting.
    #[must_use]
    pub const fn new(setting: &'static str, given: Secret) -> Self {
        Self {
            setting,
            given,
            made: OnceLock::new(),
            making: Mutex::new(()),
        }
    }

    /// Whatever it is. It is made up the first time it is needed.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it cannot be written down, for then nobody would be known after a restart.
    pub fn key(&self, store: &dyn Store) -> Result<Key<'_>, StoreError> {
        if !self.given.0.is_empty() {
            return Ok(Key(&self.given.0));
        }
        let making = self.making.lock();
        let making = making.unwrap_or_else(PoisonError::into_inner);
        if self.made.get().is_none() {
            let mut bytes = [0; 48];
            getrandom::fill(&mut bytes).map_err(|error| StoreError::Column {
                column: self.setting,
                problem: error.to_string(),
            })?;
            let secret = STANDARD_NO_PAD.encode(bytes);
            store.keep_settings(&[(self.setting, secret.clone())])?;
            tracing::info!(setting = self.setting, "a secret to sign with was made up");
            self.made.get_or_init(|| Secret(secret));
        }
        drop(making);
        Ok(Key(self.made.get().map_or("", |Secret(made)| made)))
    }
}

/// A secret to sign with.
#[derive(Clone, Copy)]
pub struct Key<'a>(&'a str);

impl std::fmt::Debug for Key<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Key(<redacted>)")
    }
}

impl Key<'_> {
    fn signer(self, what: &[u8]) -> Option<Hmac<Sha256>> {
        // A key may be of any length, so there is always one.
        let mut signer = Hmac::<Sha256>::new_from_slice(self.0.as_bytes()).ok()?;
        signer.update(what);
        Some(signer)
    }

    fn sign(self, what: &[u8]) -> String {
        self.signer(what).map_or_else(String::new, |signer| {
            URL_SAFE_NO_PAD.encode(signer.finalize().into_bytes())
        })
    }

    /// What somebody's password has to do with their tokens. It says nothing of the password.
    #[must_use]
    pub fn credential(self, user: i32, password: &str) -> String {
        self.sign(format!("{user}\0{password}").as_bytes())
    }

    /// Writes a token.
    #[must_use]
    pub fn write(self, word: &impl Word) -> String {
        let said = serde_json::to_vec(word).unwrap_or_default();
        let said = format!("{KIND}.{}", URL_SAFE_NO_PAD.encode(said));
        let signature = self.sign(said.as_bytes());
        format!("{said}.{signature}")
    }

    /// Reads a token, if it is one of ours and still good.
    #[must_use]
    pub fn read<W: Word>(self, token: &str, now: i64) -> Option<W> {
        if token.len() > LONGEST {
            return None;
        }
        let (said, signature) = token.rsplit_once('.')?;
        let (_, word) = said.split_once('.')?;
        let signature = URL_SAFE_NO_PAD.decode(signature).ok()?;
        self.signer(said.as_bytes())?
            .verify_slice(&signature)
            .ok()?;
        let word = URL_SAFE_NO_PAD.decode(word).ok()?;
        let word: W = serde_json::from_slice(&word).ok()?;
        word.is_good(now).then_some(word)
    }
}

#[cfg(test)]
mod tests {
    use super::{Key, Pass, Return};

    /// Written by the emulator's own `RememberJwtService`.
    const ITS_OWN: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOjcsImZpZCI6IjExMTExMTExLTIyMjItMzMzMy00NDQ0LTU1NTU1NTU1NTU1NSIsInYiOjMsImlhdCI6MTAwMCwiZXhwIjoyMDAwLCJ0eXAiOiJyZWZyZXNoIiwiY3JlZCI6Ik5LSU9QQldabE15LTVqYllqVzEtSUYxeENlVzl5RVJzQkEyWW42WVlTWjAifQ.ylb7i3sFFGtD14Zhz-7egLHGef084yQyxsSDBc-QtKU";
    const KEY: Key<'_> = Key("a secret");

    fn its_word() -> Return {
        let family = "11111111-2222-3333-4444-555555555555".to_owned();
        let credential = KEY.credential(7, "$2a$12$hash");
        Return::new((7, credential), (family, 3), (1000, 2000))
    }

    #[test]
    fn a_token_is_the_emulators_letter_for_letter() {
        assert_eq!(KEY.write(&its_word()), ITS_OWN);
        assert_eq!(KEY.read(ITS_OWN, 1999), Some(its_word()));
    }

    #[test]
    fn a_token_is_believed_only_when_all_of_it_is_right() {
        let read = |key: Key<'_>, token: &str, now| key.read::<Return>(token, now);
        assert_eq!(read(KEY, ITS_OWN, 2000), None, "it is over");
        assert_eq!(read(Key("another"), ITS_OWN, 1000), None);
        assert_eq!(
            read(KEY, &ITS_OWN.replace("eyJzdWIiOjc", "eyJzdWIiOjg"), 1000),
            None
        );
        for token in ["", "a.b", "a.b.c", &format!("{ITS_OWN}.x")] {
            assert_eq!(read(KEY, token, 1000), None, "{token}");
        }
        assert_eq!(
            KEY.read::<Pass>(ITS_OWN, 1000),
            None,
            "it is for something else"
        );
    }

    #[test]
    fn a_pass_is_read_as_it_was_written() {
        let pass = Pass::new((7, "x".to_owned()), 4, (1000, 2000));
        assert_eq!(KEY.read(&KEY.write(&pass), 1500), Some(pass.clone()));
        assert_eq!(KEY.read::<Return>(&KEY.write(&pass), 1500), None);
    }
}
