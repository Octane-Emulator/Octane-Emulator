//! Reading the fields of a packet body.
//!
//! # Tolerance
//!
//! The reference implementation's reader swallows every failure: past the end of the buffer it
//! hands back `0`, `false` or `""` and carries on, so a truncated packet reaches its handler
//! looking like a valid one full of zeroes. That hides real bugs, but handlers have been written
//! against it for years, so the behaviour has to stay reachable.
//!
//! It is reachable here, just never by accident: every read returns a [`Result`], and a caller that
//! wants the old behaviour asks for it in writing.
//!
//! ```
//! # use polaris_protocol::PacketReader;
//! let mut reader = PacketReader::new(&[]);
//! assert!(reader.read_i32().is_err());               // strict, the default
//! assert_eq!(reader.read_i32().unwrap_or_default(), 0); // the reference implementation's answer
//! ```
//!
//! Strings are the one case the pattern does not cover: a short buffer makes the reference
//! implementation return *as much of the string as arrived*, not an empty one. That is
//! [`PacketReader::read_string_clamped`].

use std::borrow::Cow;

/// Why a field could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ReadError {
    /// The body ended before the field did.
    #[error("packet body is exhausted: {wanted} bytes wanted, {remaining} left")]
    Truncated {
        /// How many bytes the field needed.
        wanted: usize,
        /// How many were left.
        remaining: usize,
    },
}

/// A cursor over a packet body.
#[derive(Debug, Clone)]
pub struct PacketReader<'a> {
    body: &'a [u8],
    at: usize,
}

impl<'a> PacketReader<'a> {
    /// A reader over a packet body, positioned at its first byte.
    ///
    /// `body` excludes the frame's length prefix and header; [`crate::frame::decode`] hands over
    /// exactly this.
    #[must_use]
    pub const fn new(body: &'a [u8]) -> Self {
        Self { body, at: 0 }
    }

    /// How many bytes are left to read.
    #[must_use]
    pub const fn remaining(&self) -> usize {
        self.body.len().saturating_sub(self.at)
    }

    /// True when every byte has been read.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.remaining() == 0
    }

    /// How many bytes have been read so far.
    #[must_use]
    pub const fn position(&self) -> usize {
        self.at
    }

    /// The bytes not yet read, without consuming them.
    #[must_use]
    pub fn peek_rest(&self) -> &'a [u8] {
        self.body.get(self.at..).unwrap_or_default()
    }

    /// Takes a fixed-size array of bytes.
    fn take<const N: usize>(&mut self) -> Result<[u8; N], ReadError> {
        let truncated = || ReadError::Truncated {
            wanted: N,
            remaining: self.remaining(),
        };
        let end = self.at.checked_add(N).ok_or_else(truncated)?;
        let slice = self.body.get(self.at..end).ok_or_else(truncated)?;
        // `get` returned a range of exactly N bytes, so the conversion holds.
        let array: [u8; N] = slice.try_into().map_err(|_| truncated())?;
        self.at = end;
        Ok(array)
    }

    /// Takes `count` bytes.
    ///
    /// # Errors
    ///
    /// [`ReadError::Truncated`] when fewer than `count` bytes are left.
    pub fn read_bytes(&mut self, count: usize) -> Result<&'a [u8], ReadError> {
        let truncated = || ReadError::Truncated {
            wanted: count,
            remaining: self.remaining(),
        };
        let end = self.at.checked_add(count).ok_or_else(truncated)?;
        let slice = self.body.get(self.at..end).ok_or_else(truncated)?;
        self.at = end;
        Ok(slice)
    }

    /// Reads one byte.
    ///
    /// # Errors
    ///
    /// [`ReadError::Truncated`] when the body is exhausted.
    pub fn read_u8(&mut self) -> Result<u8, ReadError> {
        self.take::<1>().map(|[byte]| byte)
    }

    /// Reads a signed 16-bit integer.
    ///
    /// # Errors
    ///
    /// [`ReadError::Truncated`] when fewer than two bytes are left.
    pub fn read_i16(&mut self) -> Result<i16, ReadError> {
        self.take().map(i16::from_be_bytes)
    }

    /// Reads an unsigned 16-bit integer.
    ///
    /// Useful for fields the reference implementation reads as a signed short and then masks, such
    /// as a string's length.
    ///
    /// # Errors
    ///
    /// [`ReadError::Truncated`] when fewer than two bytes are left.
    pub fn read_u16(&mut self) -> Result<u16, ReadError> {
        self.take().map(u16::from_be_bytes)
    }

    /// Reads a signed 32-bit integer.
    ///
    /// # Errors
    ///
    /// [`ReadError::Truncated`] when fewer than four bytes are left.
    pub fn read_i32(&mut self) -> Result<i32, ReadError> {
        self.take().map(i32::from_be_bytes)
    }

    /// Reads a 64-bit float.
    ///
    /// The reference implementation's reader has no such method — no incoming packet carries a
    /// double — but its writer emits them, so this is here to read back what was written.
    ///
    /// # Errors
    ///
    /// [`ReadError::Truncated`] when fewer than eight bytes are left.
    pub fn read_f64(&mut self) -> Result<f64, ReadError> {
        self.take().map(f64::from_be_bytes)
    }

    /// Reads a boolean: one byte, true only when it is exactly `1`.
    ///
    /// Every other value is false, as in the reference implementation — `2` is not an error.
    ///
    /// # Errors
    ///
    /// [`ReadError::Truncated`] when the body is exhausted.
    pub fn read_bool(&mut self) -> Result<bool, ReadError> {
        self.read_u8().map(|byte| byte == 1)
    }

    /// Reads a string: an unsigned 16-bit byte count, then that many bytes of UTF-8.
    ///
    /// Invalid UTF-8 is replaced rather than refused, matching Java's `new String(bytes, UTF_8)`;
    /// the result borrows from the body when it is already valid UTF-8.
    ///
    /// # Errors
    ///
    /// [`ReadError::Truncated`] when the body ends before the length field or the announced bytes.
    /// For the reference implementation's behaviour on a truncated string, which is to return the
    /// part that did arrive, use [`PacketReader::read_string_clamped`].
    pub fn read_string(&mut self) -> Result<Cow<'a, str>, ReadError> {
        let length = usize::from(self.read_u16()?);
        let bytes = self.read_bytes(length)?;
        Ok(String::from_utf8_lossy(bytes))
    }

    /// Reads a string the way the reference implementation does, never failing.
    ///
    /// A missing length field reads as zero and an announced length longer than the body is clamped
    /// to what is left, so a truncated string yields the part that arrived. Use this only where a
    /// handler was written against that behaviour; prefer [`PacketReader::read_string`].
    pub fn read_string_clamped(&mut self) -> Cow<'a, str> {
        let length = usize::from(self.read_u16().unwrap_or_default());
        let take = length.min(self.remaining());
        let bytes = self.read_bytes(take).unwrap_or_default();
        String::from_utf8_lossy(bytes)
    }
}
