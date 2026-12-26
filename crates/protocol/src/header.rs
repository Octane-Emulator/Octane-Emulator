//! Packet headers.

use core::fmt;

/// A packet header: the message id that follows a frame's length prefix.
///
/// # Signedness
///
/// The reference implementation reads this field into a Java `short` and widens it to an `int`, so
/// a header of 32 768 or more would reach its handler lookup as a negative number. Every header the
/// emulator defines is between 11 and 10 322, so no real packet is affected, and a header above the
/// signed range names no handler either way. This crate therefore uses the field's honest wire type,
/// an unsigned 16-bit integer, rather than reproducing the sign flip.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Header(u16);

impl Header {
    /// The header with this id.
    #[must_use]
    pub const fn new(id: u16) -> Self {
        Self(id)
    }

    /// The header's numeric id.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }
}

impl From<u16> for Header {
    fn from(id: u16) -> Self {
        Self(id)
    }
}

impl From<Header> for u16 {
    fn from(header: Header) -> Self {
        header.0
    }
}

impl fmt::Display for Header {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl fmt::Debug for Header {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Header({})", self.0)
    }
}
