//! The client release allowlist.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use polaris_session::release::{self, DEFAULT_ALLOWED, MAX_LENGTH};

#[test]
fn a_hotel_that_configured_nothing_serves_the_default_release() {
    assert!(release::is_allowed(DEFAULT_ALLOWED, ""));
    assert!(release::is_allowed(DEFAULT_ALLOWED, "   "));
    assert!(!release::is_allowed("NITRO-9-9-9", ""));
}

#[test]
fn the_comparison_ignores_case_and_surrounding_space() {
    assert!(release::is_allowed("nitro-3-6-0", DEFAULT_ALLOWED));
    assert!(release::is_allowed("  NITRO-3-6-0  ", DEFAULT_ALLOWED));
}

#[test]
fn a_list_may_be_separated_by_either_mark() {
    let configured = "NITRO-3-6-0;NITRO-3-7-0, NITRO-4-0-0";

    assert!(release::is_allowed("NITRO-3-7-0", configured));
    assert!(release::is_allowed("NITRO-4-0-0", configured));
    assert!(!release::is_allowed("NITRO-5-0-0", configured));
}

/// The release is attacker-controlled text that ends up in logs and comparisons, so anything that
/// is not shaped like a release is refused before it is compared with anything.
#[test]
fn text_that_is_not_shaped_like_a_release_is_refused() {
    let configured = "NITRO-3-6-0";

    assert!(!release::is_allowed("", configured), "empty");
    assert!(!release::is_allowed("   ", configured), "only space");
    assert!(
        !release::is_allowed("-NITRO", configured),
        "leading punctuation"
    );
    assert!(!release::is_allowed(".NITRO", configured), "leading dot");
    assert!(!release::is_allowed("NITRO 3", configured), "inner space");
    assert!(!release::is_allowed("NITRO/3", configured), "slash");
    assert!(!release::is_allowed("NITRO\n3", configured), "newline");
    assert!(
        !release::is_allowed("NITRO;3", configured),
        "separator inside"
    );
}

#[test]
fn a_release_longer_than_the_limit_is_refused() {
    let configured = "A".repeat(MAX_LENGTH + 1);

    assert!(release::is_allowed(
        &"A".repeat(MAX_LENGTH),
        &"A".repeat(MAX_LENGTH)
    ));
    assert!(!release::is_allowed(&configured, &configured));
}

/// A release that is allowed by the list but malformed is still refused: the shape check comes
/// first, so a hotel cannot configure its way past it.
#[test]
fn a_malformed_release_is_refused_even_if_it_is_on_the_list() {
    assert!(!release::is_allowed("-BAD", "-BAD"));
}
