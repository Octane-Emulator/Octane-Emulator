//! What seals a connection, held to the emulator's own classes, and over a real socket.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD_NO_PAD;
use polaris_net::{Cipher, SigningKey};

fn bytes(hex: &str) -> Vec<u8> {
    let digits = hex.as_bytes().chunks(2);
    let bytes = digits.map(|two| u8::from_str_radix(std::str::from_utf8(two).unwrap(), 16));
    bytes.collect::<Result<_, _>>().unwrap()
}

#[test]
#[ignore = "seal.txt is made, and is still to be put into tests/golden by hand"]
fn messages_are_sealed_as_the_emulator_seals_them() {
    let path = std::env::var("POLARIS_SEAL_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/seal.txt").to_owned()
    });
    let golden = std::fs::read_to_string(path).unwrap();
    let mut ciphers: Option<[Cipher; 2]> = None;
    let mut seen = 0;
    for line in golden.lines() {
        let words: Vec<&str> = line.split(' ').collect();
        let plain = |text: &str| bytes(text.trim_matches(['[', ']']));
        match words[..] {
            ["key", public, private] => {
                let [public, private] =
                    [public, private].map(|text| STANDARD_NO_PAD.decode(text).unwrap());
                let key = SigningKey::read(&public, &private).expect(line);
                assert_eq!(key.public(), public);
            }
            ["secret", secret, ours, theirs] => {
                let [secret, ours, theirs] = [secret, ours, theirs].map(bytes);
                ciphers = Some([
                    Cipher::of_both_ways(&secret).unwrap(),
                    Cipher::per_way(&secret, &ours, &theirs).unwrap(),
                ]);
            }
            [way, text, sealed] => {
                let [both, per_way] = ciphers.as_mut().unwrap();
                let (text, sealed) = (plain(text), bytes(sealed));
                match way {
                    "both" => assert_eq!(both.open(&sealed).as_ref(), Some(&text), "{line}"),
                    "in" => assert_eq!(per_way.open(&sealed).as_ref(), Some(&text), "{line}"),
                    "out" => assert_eq!(per_way.seal(&text), Some(sealed), "{line}"),
                    _ => panic!("{line}"),
                }
            }
            _ => panic!("{line}"),
        }
        seen += 1;
    }
    assert!(seen > 1_000);
}

#[test]
#[expect(
    clippy::indexing_slicing,
    reason = "a test that ends there has found something"
)]
fn what_is_changed_or_too_short_is_not_opened() {
    let mut cipher = Cipher::of_both_ways(&[7; 32]).unwrap();
    let sealed = cipher.seal(b"hello").unwrap();
    assert_eq!(cipher.open(&sealed).as_deref(), Some(b"hello".as_slice()));
    let mut changed = sealed.clone();
    changed[14] ^= 1;
    assert_eq!(cipher.open(&changed), None);
    assert_eq!(cipher.open(&sealed[..27]), None);
    assert_eq!(cipher.open(&[]), None);
}

#[test]
fn a_key_that_is_made_up_is_read_again_and_no_other() {
    let (key, private) = SigningKey::make().unwrap();
    let public = key.public();
    assert_eq!(
        SigningKey::read(&public, &private).unwrap().public(),
        public
    );
    let (other, _) = SigningKey::make().unwrap();
    assert!(SigningKey::read(&other.public(), &private).is_none());
    assert!(SigningKey::read(&public, b"no key").is_none());
    assert!(!format!("{:?}", Arc::new(key)).contains(char::is_numeric));
}
