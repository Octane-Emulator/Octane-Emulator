//! The cross-domain policy probe.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use polaris_net::{CROSS_DOMAIN_POLICY, FirstByte, classify};

#[test]
fn an_angle_bracket_is_a_policy_request() {
    assert_eq!(classify(b'<'), FirstByte::PolicyRequest);
}

/// A game frame begins with a four byte length, so its first byte is almost always zero; nothing
/// but `<` may be mistaken for a policy request.
#[test]
fn everything_else_is_a_game_connection() {
    for byte in 0..=u8::MAX {
        if byte == b'<' {
            continue;
        }
        assert_eq!(classify(byte), FirstByte::Game, "byte {byte:#04x}");
    }
}

/// Flash reads the policy up to a NUL, so the terminator is part of the contract, not a detail.
#[test]
fn the_policy_is_nul_terminated() {
    let (last, rest) = CROSS_DOMAIN_POLICY
        .split_last()
        .expect("the policy is not empty");

    assert_eq!(*last, 0, "the document ends with a NUL");
    assert!(!rest.contains(&0), "and holds no other NUL");
}

#[test]
fn the_policy_is_the_reference_implementation_document() {
    let text = std::str::from_utf8(CROSS_DOMAIN_POLICY).expect("the policy is UTF-8");

    assert_eq!(
        text,
        "<?xml version=\"1.0\"?>\n  <!DOCTYPE cross-domain-policy SYSTEM \
         \"/xml/dtds/cross-domain-policy.dtd\">\n  <cross-domain-policy>\n  \
         <allow-access-from domain=\"*\" to-ports=\"1-31111\" />\n  </cross-domain-policy>\0"
    );
}
