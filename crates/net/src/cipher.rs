//! What goes over a connection so that nobody on the way can read it, if the hotel has that on.
//!
//! Where the page is served without TLS, or where something on the way ends it, the hotel and the client can still
//! agree on a key of their own. The hotel says hello first with half of it, the client answers with the other half,
//! and from then on each message is sealed with AES. The hotel may sign its half, so that a client that knows its
//! public key can tell that nobody stands in between.
//!
//! There are two ways of sealing. A client that asks for [`PER_WAY`] when it connects gets a key for each way and a
//! count of what went over it, so that nothing can be sent twice, left out or sent back. One that does not gets one
//! key for both, which is what older clients know.

use std::fmt;

use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::agreement::{ECDH_P256, EphemeralPrivateKey, UnparsedPublicKey, agree_ephemeral};
use ring::digest::{Context, SHA256};
use ring::hkdf::{HKDF_SHA256, Salt};
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};

/// What a client asks for, among the subprotocols of a WebSocket, that knows a key for each way.
pub const PER_WAY: &str = "octane-ws-v2";

/// What a message begins with that is about the key.
const MAGIC: [u8; 4] = [0xC0, 0xDE, 0xC0, 0xDE];
const SERVER_HELLO: u8 = 1;
const CLIENT_HELLO: u8 = 2;
/// The longest half of a key a client may send.
const LONGEST_HALF: usize = 2048;

/// What the key of both ways is made for.
const BOTH_WAYS: &[u8] = b"nitro-ws-v1";
/// What the keys for each way are made for, and which way their messages say they go.
const TO_SERVER: (&[u8], u32) = (b"octane-ws-v2 c2s", 1);
const TO_CLIENT: (&[u8], u32) = (b"octane-ws-v2 s2c", 2);

/// What says of a public key that it is one on the curve P-256, before the point itself.
const POINT_ON_P256: [u8; 26] = [
    0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x02, 0x01, 0x06, 0x08, 0x2A,
    0x86, 0x48, 0xCE, 0x3D, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
];
/// What says the same of a private key, before the number itself.
const NUMBER_ON_P256: [u8; 35] = [
    0x30, 0x41, 0x02, 0x01, 0x00, 0x30, 0x13, 0x06, 0x07, 0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x02, 0x01,
    0x06, 0x08, 0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x03, 0x01, 0x07, 0x04, 0x27, 0x30, 0x25, 0x02, 0x01,
    0x01, 0x04, 0x20,
];

/// A public key as it is sent: what kind it is, and the point.
fn wrapped(point: &[u8]) -> Vec<u8> {
    [&POINT_ON_P256, point].concat()
}

/// The next field of something written in DER, if it is of this kind, and what comes after it.
fn field(kind: u8, der: &[u8]) -> Option<(&[u8], &[u8])> {
    let (&[found, short], rest) = der.split_first_chunk()?;
    if found != kind {
        return None;
    }
    let (length, rest) = match short {
        0..=0x7F => (usize::from(short), rest),
        0x81 => {
            let (&length, rest) = rest.split_first()?;
            (usize::from(length), rest)
        }
        _ => return None,
    };
    rest.split_at_checked(length)
}

/// The number in a private key on P-256 that is written as PKCS #8, with or without its public key in it.
fn number_in(pkcs8: &[u8]) -> Option<[u8; 32]> {
    const SEQUENCE: u8 = 0x30;
    const INTEGER: u8 = 0x02;
    const BYTES: u8 = 0x04;
    let (all, _) = field(SEQUENCE, pkcs8)?;
    let (_, rest) = field(INTEGER, all)?;
    let (curve, rest) = field(SEQUENCE, rest)?;
    if POINT_ON_P256.get(4..23) != Some(curve) {
        return None;
    }
    let (key, _) = field(BYTES, rest)?;
    let (key, _) = field(SEQUENCE, key)?;
    let (_, rest) = field(INTEGER, key)?;
    let (number, _) = field(BYTES, rest)?;
    let mut whole = [0; 32];
    let start = whole.len().checked_sub(number.len())?;
    whole.get_mut(start..)?.copy_from_slice(number);
    Some(whole)
}

/// What the hotel signs its half of a key with.
pub struct SigningKey(EcdsaKeyPair);

impl fmt::Debug for SigningKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SigningKey(<redacted>)")
    }
}

impl SigningKey {
    /// Reads one: its public key as a client is given it, and its private key as PKCS #8. `None` if it is none on
    /// P-256, or if one does not belong to the other.
    #[must_use]
    pub fn read(public: &[u8], private: &[u8]) -> Option<Self> {
        let point = public.strip_prefix(&POINT_ON_P256)?;
        let number = number_in(private)?;
        let key = EcdsaKeyPair::from_private_key_and_public_key(
            &ECDSA_P256_SHA256_FIXED_SIGNING,
            &number,
            point,
            &SystemRandom::new(),
        );
        key.ok().map(Self)
    }

    /// Makes one up. Its private key comes with it, as [`read`](Self::read) wants it.
    #[must_use]
    pub fn make() -> Option<(Self, Vec<u8>)> {
        let random = SystemRandom::new();
        let made = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &random).ok()?;
        let key =
            EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, made.as_ref(), &random);
        let private = [&NUMBER_ON_P256[..], &number_in(made.as_ref())?].concat();
        Some((Self(key.ok()?), private))
    }

    /// Its public key, as a client is given it.
    #[must_use]
    pub fn public(&self) -> Vec<u8> {
        wrapped(self.0.public_key().as_ref())
    }

    fn sign(&self, what: &[u8]) -> Option<Vec<u8>> {
        let signature = self.0.sign(&SystemRandom::new(), what).ok()?;
        Some(signature.as_ref().to_vec())
    }
}

/// The half of a key that the hotel has made up for one connection.
#[derive(Debug)]
pub(crate) struct Half {
    secret: EphemeralPrivateKey,
    /// The half as the client gets it.
    public: Vec<u8>,
}

impl Half {
    pub(crate) fn make() -> Option<Self> {
        let secret = EphemeralPrivateKey::generate(&ECDH_P256, &SystemRandom::new()).ok()?;
        let public = wrapped(secret.compute_public_key().ok()?.as_ref());
        Some(Self { secret, public })
    }

    /// What the client is told first, signed if there is something to sign it with.
    pub(crate) fn hello(&self, signs_with: Option<&SigningKey>) -> Option<Vec<u8>> {
        let mut hello = [&MAGIC[..], &[SERVER_HELLO]].concat();
        let signature = match signs_with {
            Some(key) => Some(key.sign(&self.public)?),
            None => None,
        };
        for part in [Some(&self.public), signature.as_ref()]
            .into_iter()
            .flatten()
        {
            hello.extend_from_slice(&u16::try_from(part.len()).ok()?.to_be_bytes());
            hello.extend_from_slice(part);
        }
        Some(hello)
    }

    /// What the connection is sealed with, now that the client has answered with its half.
    pub(crate) fn agree(self, answer: &[u8], is_per_way: bool) -> Option<Cipher> {
        let theirs = half_in(answer)?;
        let point = theirs.strip_prefix(&POINT_ON_P256)?;
        let point = UnparsedPublicKey::new(&ECDH_P256, point);
        let ours = self.public;
        agree_ephemeral(self.secret, &point, |secret| {
            if is_per_way {
                Cipher::per_way(secret, &ours, theirs)
            } else {
                Cipher::of_both_ways(secret)
            }
        })
        .ok()?
    }
}

/// The half in what a client answers. What follows it is not looked at.
fn half_in(answer: &[u8]) -> Option<&[u8]> {
    let rest = answer.strip_prefix(&MAGIC)?.strip_prefix(&[CLIENT_HELLO])?;
    let (length, rest) = rest.split_first_chunk()?;
    let length = usize::from(u16::from_be_bytes(*length));
    rest.get(..length)
        .filter(|half| (1..=LONGEST_HALF).contains(&half.len()))
}

/// What the messages of a connection are sealed with and opened again.
#[derive(Debug)]
pub struct Cipher(Keys);

#[derive(Debug)]
enum Keys {
    BothWays(Box<LessSafeKey>),
    PerWay(Box<[Way; 2]>),
}

/// One of the ways: what goes over it is sealed with this, and this much has.
#[derive(Debug)]
struct Way {
    key: LessSafeKey,
    number: u32,
    count: u64,
}

impl Way {
    /// What the next message over it has in front.
    fn next(&self) -> [u8; NONCE_LEN] {
        let mut mark = [0; NONCE_LEN];
        let (number, count) = mark.split_at_mut(4);
        number.copy_from_slice(&self.number.to_be_bytes());
        count.copy_from_slice(&self.count.to_be_bytes());
        mark
    }
}

/// The key that is made for something out of what both know.
fn key(secret: &[u8], parts: &[&[u8]]) -> Option<LessSafeKey> {
    let secret = Salt::new(HKDF_SHA256, &[]).extract(secret);
    let key = secret.expand(parts, &AES_256_GCM).ok()?;
    Some(LessSafeKey::new(UnboundKey::from(key)))
}

impl Cipher {
    /// One key for both ways, out of what both know.
    #[must_use]
    pub fn of_both_ways(secret: &[u8]) -> Option<Self> {
        let key = key(secret, &[BOTH_WAYS])?;
        Some(Self(Keys::BothWays(Box::new(key))))
    }

    /// A key for each way, out of what both know and the halves they sent each other: the hotel's and the client's.
    #[must_use]
    pub fn per_way(secret: &[u8], ours: &[u8], theirs: &[u8]) -> Option<Self> {
        let mut halves = Context::new(&SHA256);
        halves.update(ours);
        halves.update(theirs);
        let halves = halves.finish();
        let way = |(what, number): (&[u8], u32)| {
            Some(Way {
                key: key(secret, &[what, halves.as_ref()])?,
                number,
                count: 0,
            })
        };
        let ways = [way(TO_SERVER)?, way(TO_CLIENT)?];
        Some(Self(Keys::PerWay(Box::new(ways))))
    }

    /// Seals what goes to the client. `None` when it cannot be, and then nothing more may be sent.
    #[must_use]
    pub fn seal(&mut self, plain: &[u8]) -> Option<Vec<u8>> {
        let (key, mark) = match &mut self.0 {
            Keys::BothWays(key) => {
                let mut mark = [0; NONCE_LEN];
                SystemRandom::new().fill(&mut mark).ok()?;
                (&**key, mark)
            }
            Keys::PerWay(ways) => {
                let [_, sends] = &mut **ways;
                let mark = sends.next();
                sends.count = sends.count.checked_add(1)?;
                (&sends.key, mark)
            }
        };
        let mut sealed = plain.to_vec();
        let nonce = Nonce::assume_unique_for_key(mark);
        key.seal_in_place_append_tag(nonce, Aad::empty(), &mut sealed)
            .ok()?;
        Some([&mark[..], &sealed].concat())
    }

    /// Opens what came from the client. `None` when it is not what it should be, and then the connection is over.
    #[must_use]
    pub fn open(&mut self, sealed: &[u8]) -> Option<Vec<u8>> {
        let (mark, sealed) = sealed.split_first_chunk::<NONCE_LEN>()?;
        let mut plain = sealed.to_vec();
        let nonce = Nonce::assume_unique_for_key(*mark);
        let open = |key: &LessSafeKey, plain: &mut Vec<u8>| {
            let opened = key.open_in_place(nonce, Aad::empty(), plain).ok();
            opened.map(|opened| opened.len())
        };
        let length = match &mut self.0 {
            Keys::BothWays(key) => open(key, &mut plain)?,
            Keys::PerWay(ways) => {
                let [receives, _] = &mut **ways;
                if receives.next() != *mark {
                    return None;
                }
                let length = open(&receives.key, &mut plain)?;
                receives.count = receives.count.checked_add(1)?;
                length
            }
        };
        plain.truncate(length);
        Some(plain)
    }
}
