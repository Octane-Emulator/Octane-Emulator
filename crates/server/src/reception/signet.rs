//! What the hotel signs its half of a key with, when it seals what goes over its connections.

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use base64::Engine;
use base64::alphabet::STANDARD;
use base64::engine::general_purpose::{GeneralPurpose, STANDARD_NO_PAD};
use base64::engine::{DecodePaddingMode, GeneralPurposeConfig};
use polaris_net::SigningKey;

use super::care::Secret;
use crate::house::Settings;
use crate::store::Store;

const PUBLIC: &str = "crypto.ws.signing.public_key";
const PRIVATE: &str = "crypto.ws.signing.private_key";

/// Whoever wrote it may have filled it up at the end, or not.
const READS: GeneralPurpose = GeneralPurpose::new(
    &STANDARD,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

/// Whether what goes over the connections is sealed.
#[derive(Debug, Clone)]
pub struct SealingCare {
    /// Whether it is.
    pub is_on: bool,
    /// Whether the hotel signs its half of the key.
    pub signs: bool,
    /// What with.
    pub signet: Arc<Signet>,
}

impl SealingCare {
    /// Reads it from the settings.
    #[must_use]
    pub fn new(settings: &Settings) -> Self {
        Self {
            is_on: settings.flag("crypto.ws.enabled", false),
            signs: settings.flag("crypto.ws.signing.enabled", false),
            signet: Arc::new(Signet {
                public: settings.text("crypto.ws.signing.public_key", ""),
                private: Secret(settings.text("crypto.ws.signing.private_key", "")),
                known: Mutex::new(None),
            }),
        }
    }
}

/// The key the hotel signs with. It is made up, and written down, the first time it is needed.
pub struct Signet {
    public: String,
    private: Secret,
    known: Mutex<Option<Known>>,
}

/// The key, and how the public one is written.
type Known = (Arc<SigningKey>, String);

impl fmt::Debug for Signet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Signet(<redacted>)")
    }
}

impl Signet {
    /// The key and how its public one is written, or `None` if none could be made.
    pub fn key(&self, store: &dyn Store) -> Option<Known> {
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        if known.is_none() {
            *known = self.given().or_else(|| made(store));
        }
        known.clone()
    }

    fn given(&self) -> Option<Known> {
        if self.public.is_empty() || self.private.0.is_empty() {
            return None;
        }
        let public = READS.decode(&self.public).ok();
        let private = READS.decode(&self.private.0).ok();
        let key = public
            .zip(private)
            .and_then(|(public, private)| SigningKey::read(&public, &private));
        if key.is_none() {
            tracing::error!("the key to sign with is no key, so another is made");
        }
        Some((Arc::new(key?), self.public.clone()))
    }
}

/// Makes one up. One that cannot be written down is used all the same: a client that knew the last one is told another
/// after the hotel has been closed.
fn made(store: &dyn Store) -> Option<Known> {
    let (key, private) = SigningKey::make()?;
    let public = STANDARD_NO_PAD.encode(key.public());
    let private = STANDARD_NO_PAD.encode(private);
    match store.keep_settings(&[(PUBLIC, public.clone()), (PRIVATE, private)]) {
        Ok(()) => tracing::info!("a key to sign with was made up"),
        Err(error) => tracing::error!(%error, "the key to sign with is not written down"),
    }
    Some((Arc::new(key), public))
}
