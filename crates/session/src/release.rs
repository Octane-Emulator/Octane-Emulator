//! Which client builds the hotel will talk to.
//!
//! The release a client announces is attacker-controlled text that ends up in logs and
//! comparisons, so it is checked for shape before it is compared with anything.

/// The release allowed when a hotel has configured none.
pub const DEFAULT_ALLOWED: &str = "NITRO-3-6-0";

/// The longest release string accepted.
pub const MAX_LENGTH: usize = 64;

/// Trims a release as the reference implementation does before using it.
#[must_use]
pub fn normalize(release: &str) -> &str {
    release.trim()
}

/// Whether a release is one this hotel serves.
///
/// `configured` is the hotel's list, separated by `;` or `,`; an empty list means
/// [`DEFAULT_ALLOWED`]. Comparison ignores case.
///
/// A release is refused before it is compared unless it is non-empty, at most [`MAX_LENGTH`], and
/// made of letters, digits, `.`, `-` and `_`, starting with a letter or digit. The reference
/// implementation spells that as a regular expression; it is written out here to keep the crate
/// free of a regex dependency for one pattern.
#[must_use]
pub fn is_allowed(release: &str, configured: &str) -> bool {
    let release = normalize(release);

    if !is_well_formed(release) {
        return false;
    }

    let configured = configured.trim();
    let allowed = if configured.is_empty() {
        DEFAULT_ALLOWED
    } else {
        configured
    };

    allowed
        .split([';', ','])
        .map(str::trim)
        .any(|candidate| candidate.eq_ignore_ascii_case(release))
}

/// Whether a release has the shape of one at all.
fn is_well_formed(release: &str) -> bool {
    let mut characters = release.chars();

    let Some(first) = characters.next() else {
        return false;
    };
    if !first.is_ascii_alphanumeric() {
        return false;
    }
    if release.chars().count() > MAX_LENGTH {
        return false;
    }

    characters
        .all(|character| character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_'))
}
