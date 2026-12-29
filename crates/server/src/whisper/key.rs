//! The keys that requests are encrypted with: the hotel's own, and what follows from it and that of a page.

use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use p256::elliptic_curve::ecdh::diffie_hellman;
use p256::elliptic_curve::ops::Reduce;
use p256::elliptic_curve::sec1::ToSec1Point;
use p256::{FieldBytes, PublicKey, Scalar, SecretKey};
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::digest::{SHA1_FOR_LEGACY_USE_ONLY, SHA256, digest};

use super::READS;

/// What a public key on P-256 begins with in X.509, before the point itself.
const X509: [u8; 26] = [
    0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a,
    0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
];
/// What goes into a key besides the secret two keys have.
const PURPOSE: &[u8] = b"nitro-secure-assets-v1";

/// The hotel's own key, which lasts as long as it is open, or for as long as its owner has written down a secret.
pub struct OwnKey {
    secret: SecretKey,
    public: Vec<u8>,
    mark: String,
}

impl fmt::Debug for OwnKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "OwnKey({})", self.mark)
    }
}

impl OwnKey {
    /// The key that goes with this secret, which is the same as the emulator makes of it. Without a secret, or with that
    /// of the example, it is made up.
    #[must_use]
    pub fn of(secret: &str) -> Option<Self> {
        if is_no_secret(secret) {
            for _ in 0..8 {
                let mut bytes = [0; 32];
                getrandom::fill(&mut bytes).ok()?;
                if let Ok(secret) = SecretKey::from_slice(&bytes) {
                    return Some(Self::with(secret));
                }
            }
            return None;
        }
        let mut chance = Chance::of(digest(&SHA256, secret.as_bytes()).as_ref())?;
        (0..128).find_map(|_| {
            let mut bytes = [chance.next()?, chance.next()?].concat();
            // The first byte counts least there.
            bytes.reverse();
            let (high, low) = bytes.split_at_checked(8)?;
            let high = [&[0; 24], high].concat();
            // What there is too much of is worth 2^256 each, which is one more than the most that fits.
            let [high, low, most] = [high.as_slice(), low, &[0xFF; 32]].map(|bytes| {
                let bytes = FieldBytes::try_from(bytes).ok()?;
                Some(<Scalar as Reduce<FieldBytes>>::reduce(&bytes))
            });
            let scalar = high? * (most? + Scalar::ONE) + low?;
            let secret = SecretKey::from_bytes(&scalar.to_bytes()).ok()?;
            Some(Self::with(secret))
        })
    }

    fn with(secret: SecretKey) -> Self {
        let point = secret.public_key().to_sec1_point(false);
        let public = [&X509, point.as_bytes()].concat();
        let mark = mark(&public);
        Self {
            secret,
            public,
            mark,
        }
    }

    /// The public one, as a page is told it.
    #[must_use]
    pub fn public(&self) -> String {
        STANDARD.encode(&self.public)
    }

    /// Something short a page can tell it by.
    #[must_use]
    pub fn mark(&self) -> &str {
        &self.mark
    }

    /// The key for what is said between the hotel and a page. There is none if that of the page is not on the curve.
    #[must_use]
    pub fn with_page(&self, page: &PageKey) -> Option<SharedKey> {
        let page = PublicKey::from_sec1_bytes(&page.0).ok()?;
        let secret = diffie_hellman(self.secret.to_nonzero_scalar(), page.as_affine());
        let key = digest(
            &SHA256,
            &[secret.raw_secret_bytes().as_slice(), PURPOSE].concat(),
        );
        Some(SharedKey {
            mark: mark(key.as_ref()),
            key: LessSafeKey::new(UnboundKey::new(&AES_256_GCM, key.as_ref()).ok()?),
        })
    }
}

/// Whether this is what the example has, which everybody knows, or nothing.
fn is_no_secret(secret: &str) -> bool {
    let secret = secret.trim().to_lowercase();
    let rest = secret.strip_prefix("change");
    secret.is_empty() || rest.is_some_and(|rest| rest.starts_with(['-', '_', ' ']))
}

/// The public key of a page, which has the right form. Whether it is on the curve is not known yet.
#[derive(Debug, Clone)]
pub struct PageKey(Vec<u8>);

impl PageKey {
    /// Reads one, as a page sends it.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let bytes = READS.decode(text).ok()?;
        let point = bytes.strip_prefix(&X509)?;
        (point.len() == 65 && point.first() == Some(&4)).then(|| Self(point.to_vec()))
    }
}

/// What the hotel and one page encrypt with.
pub struct SharedKey {
    key: LessSafeKey,
    mark: String,
}

impl fmt::Debug for SharedKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SharedKey({})", self.mark)
    }
}

impl SharedKey {
    /// Something short a page can tell it by.
    #[must_use]
    pub fn mark(&self) -> &str {
        &self.mark
    }

    /// Encrypts something, with what it takes to read it again in front.
    #[must_use]
    pub fn close(&self, plain: &[u8]) -> Option<Vec<u8>> {
        let mut nonce = [0; NONCE_LEN];
        getrandom::fill(&mut nonce).ok()?;
        let mut sealed = plain.to_vec();
        self.key
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::empty(),
                &mut sealed,
            )
            .ok()?;
        Some([&nonce[..], &sealed].concat())
    }

    /// Reads what the page has encrypted, unless somebody else has.
    #[must_use]
    pub fn open(&self, sealed: &[u8]) -> Option<Vec<u8>> {
        let (nonce, sealed) = sealed.split_first_chunk()?;
        let mut plain = sealed.to_vec();
        let nonce = Nonce::assume_unique_for_key(*nonce);
        let length = self
            .key
            .open_in_place(nonce, Aad::empty(), &mut plain)
            .ok()?
            .len();
        plain.truncate(length);
        Some(plain)
    }
}

/// The beginning of a hash of a key, which is enough to tell it from another.
fn mark(key: &[u8]) -> String {
    let hash = digest(&SHA256, key);
    hex(hash.as_ref().get(..8).unwrap_or_default())
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().saturating_mul(2));
    for byte in bytes {
        for half in [byte >> 4, byte & 15] {
            text.extend(char::from_digit(u32::from(half), 16));
        }
    }
    text
}

/// Java's `SHA1PRNG`, which always goes on the same way from the same beginning.
struct Chance([u8; 20]);

impl Chance {
    fn of(seed: &[u8]) -> Option<Self> {
        Some(Self(short(seed)?))
    }

    fn next(&mut self) -> Option<[u8; 20]> {
        let told = short(&self.0)?;
        let mut carry: i32 = 1;
        let mut is_same = true;
        for (state, told) in self.0.iter_mut().zip(told) {
            // They are added with a sign, and so is what is carried.
            let sum = i32::from(state.cast_signed()) + i32::from(told.cast_signed()) + carry;
            let [byte, ..] = sum.to_le_bytes();
            is_same &= *state == byte;
            *state = byte;
            carry = sum >> 8;
        }
        if is_same && let Some(first) = self.0.first_mut() {
            *first = first.wrapping_add(1);
        }
        Some(told)
    }
}

fn short(bytes: &[u8]) -> Option<[u8; 20]> {
    let hash = digest(&SHA1_FOR_LEGACY_USE_ONLY, bytes);
    hash.as_ref().try_into().ok()
}
