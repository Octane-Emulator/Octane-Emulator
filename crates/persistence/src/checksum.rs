//! A fingerprint of a migration's text, so a migration that changed after it ran can be noticed.
//!
//! A migration is a promise about what was done to a database. Editing one that has already run
//! breaks that promise silently: the database holds what the old text did, and every reader of the
//! file believes the new text. The fingerprint is what turns that into a startup failure instead.
//!
//! # What is normalised, and why
//!
//! Only what a checkout or an editor changes without anyone meaning to:
//!
//! - **Carriage returns.** A repository checked out on Windows can have every line end `\r\n` where
//!   the same file on the build machine ends `\n`. Without this, moving between the two invalidates
//!   every migration at once, and the obvious remedy — stop checking the fingerprints — is the
//!   worst possible one.
//! - **Blank space at the end of the file.** Editors add and remove a final newline freely. A
//!   hotel's startup must not depend on whether somebody's editor did.
//!
//! Nothing else: whitespace inside the file is part of the text, because a change to it may be a
//! change to a string literal in an `INSERT`.

use std::fmt;

/// The fingerprint of a migration's text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Checksum(u64);

impl Checksum {
    /// The fingerprint as a number, for storing alongside the migration that was applied.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }

    /// Reads back a fingerprint recorded earlier.
    #[must_use]
    pub const fn from_raw(raw: u64) -> Self {
        Self(raw)
    }
}

/// Prints as hexadecimal, which is how a fingerprint is worth reading.
impl fmt::Display for Checksum {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

/// The offset basis of FNV-1a, 64-bit.
const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
/// The prime of FNV-1a, 64-bit.
const PRIME: u64 = 0x0000_0100_0000_01b3;

/// Fingerprints a migration's text.
///
/// FNV-1a, chosen because it is a few lines rather than a dependency and is being asked to notice
/// an accident — an edited migration — rather than to withstand somebody constructing a collision.
/// Anybody who can edit the migrations can edit the recorded fingerprints too, so a stronger
/// function here would guard nothing a hotel does not already have to trust.
#[must_use]
pub fn of(text: &str) -> Checksum {
    let mut hash = OFFSET_BASIS;

    for byte in normalized(text) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(PRIME);
    }

    Checksum(hash)
}

/// The bytes a fingerprint is taken over: carriage returns dropped, trailing blank space ignored.
fn normalized(text: &str) -> impl Iterator<Item = u8> + '_ {
    text.trim_end_matches(['\n', '\r', ' ', '\t'])
        .bytes()
        .filter(|byte| *byte != b'\r')
}
