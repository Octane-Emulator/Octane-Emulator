//! Whether a request comes from who it says it does.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use ring::hmac;

use crate::whisper::heard::Heard;
use crate::whisper::unhex;

/// Somebody who may ask, and what.
#[derive(Clone)]
pub struct Key {
    /// What they are called.
    pub id: String,
    /// What they may ask.
    pub scopes: Vec<String>,
    secret: hmac::Key,
}

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Key({})", self.id)
    }
}

/// Reads who may ask: `id|secret|scope,scope`, one after another with a `;` in between. What is none of that is left
/// out, so that one mistake does not lock out everybody.
#[must_use]
pub fn keys(written: &str) -> HashMap<String, Key> {
    let mut keys = HashMap::new();
    for record in written
        .split(';')
        .filter(|record| !record.trim().is_empty())
    {
        let &[id, secret, scopes] = record.split('|').collect::<Vec<_>>().as_slice() else {
            tracing::warn!("cms.api.keys has something that is no id|secret|scopes");
            continue;
        };
        let id = id.trim();
        if id.is_empty() || secret.is_empty() {
            tracing::warn!(id, "cms.api.keys has a key without an id or a secret");
            continue;
        }
        if keys.contains_key(id) {
            tracing::warn!(id, "cms.api.keys has a key twice");
            continue;
        }
        let scopes = scopes.split(',').map(str::trim);
        let scopes: Vec<String> = scopes
            .filter(|scope| !scope.is_empty())
            .map(str::to_owned)
            .collect();
        if scopes.is_empty() {
            tracing::warn!(id, "cms.api.keys has a key that may do nothing");
        }
        let key = Key {
            id: id.to_owned(),
            scopes,
            secret: hmac::Key::new(hmac::HMAC_SHA256, secret.as_bytes()),
        };
        keys.insert(id.to_owned(), key);
    }
    keys
}

/// What a request says of itself.
#[derive(Debug, Clone, Copy)]
pub struct Signed<'a> {
    /// Who asks.
    pub key: &'a str,
    /// When, in seconds since 1970.
    pub at: &'a str,
    /// Something said only once.
    pub nonce: &'a str,
    /// That whoever asks knows the secret.
    pub signature: &'a str,
}

/// Why a request is not listened to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doubt {
    /// Something is missing.
    Missing,
    /// There is no such key.
    Unknown,
    /// It was long ago, or is yet to be.
    Time,
    /// It was said before.
    Again,
    /// It was signed with something else.
    Signature,
}

/// Checks who asks, and that they ask only once.
#[derive(Debug, Default)]
pub struct Notary(Mutex<Heard>);

impl Notary {
    /// Whose request this is. `off` is how many seconds their clock may differ from `now`, and what they said is
    /// remembered for `remembered` seconds.
    ///
    /// # Errors
    ///
    /// Why it is not listened to.
    pub fn check<'a>(
        &self,
        keys: &'a HashMap<String, Key>,
        signed: Signed<'_>,
        body: &str,
        now: i64,
        (off, remembered): (i64, i64),
    ) -> Result<&'a Key, Doubt> {
        let Signed {
            key: id,
            at,
            nonce,
            signature,
        } = signed;
        if [id, at, nonce, signature].map(str::trim).contains(&"") {
            return Err(Doubt::Missing);
        }
        let key = keys.get(id).ok_or(Doubt::Unknown)?;
        let when: i64 = at.trim().parse().map_err(|_| Doubt::Time)?;
        if when < now.saturating_sub(off) || when > now.saturating_add(off) {
            return Err(Doubt::Time);
        }
        let message = format!("{id}\n{at}\n{nonce}\n{body}");
        let signature = unhex(signature).ok_or(Doubt::Signature)?;
        hmac::verify(&key.secret, message.as_bytes(), &signature).map_err(|_| Doubt::Signature)?;
        // Only now, or anybody could fill what is remembered.
        let mut heard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if heard.is_new(format!("{id} {nonce}"), now, remembered) {
            Ok(key)
        } else {
            Err(Doubt::Again)
        }
    }
}
