//! Building a packet to send.
//!
//! A writer starts with the frame's length placeholder and header already in place and appends
//! fields to it, so finishing a packet patches four bytes instead of copying the body — the same
//! shape as the reference implementation, without its silent failure modes.
//!
//! Two of its methods are not ported: `appendChar` and `appendChars` write UTF-16 code units and
//! have no call site anywhere in the emulator.

use crate::{Header, frame};

/// Why a packet could not be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WriteError {
    /// A string's UTF-8 encoding is longer than its 16-bit length field can describe.
    ///
    /// The reference implementation writes the low 16 bits of the length instead, which puts a
    /// frame on the wire that no reader can parse.
    #[error("string is {bytes} bytes, more than the {max} a 16-bit length field can describe", max = u16::MAX)]
    StringTooLong {
        /// The string's length in UTF-8 bytes.
        bytes: usize,
    },
    /// The finished packet is larger than the protocol allows.
    #[error(
        "packet is {bytes} bytes, more than the {max} byte maximum",
        max = frame::MAX_FRAME_LENGTH
    )]
    FrameTooLong {
        /// The whole frame's length, prefix included.
        bytes: usize,
    },
}

/// Builds one packet.
#[derive(Debug, Clone)]
pub struct PacketWriter {
    /// The frame so far: a four byte length placeholder, the header, then the body.
    buffer: Vec<u8>,
    header: Header,
}

/// Bytes in the length prefix, which the finished frame does not count.
const LENGTH_PREFIX: usize = 4;

impl PacketWriter {
    /// A writer for a packet with this header and an empty body.
    #[must_use]
    pub fn new(header: Header) -> Self {
        Self::with_capacity(header, 32)
    }

    /// As [`PacketWriter::new`], with room for `capacity` bytes of body reserved up front.
    #[must_use]
    pub fn with_capacity(header: Header, capacity: usize) -> Self {
        let mut buffer = Vec::with_capacity(LENGTH_PREFIX + 2 + capacity);
        buffer.extend_from_slice(&[0, 0, 0, 0]);
        buffer.extend_from_slice(&header.get().to_be_bytes());
        Self { buffer, header }
    }

    /// The packet's header.
    #[must_use]
    pub const fn header(&self) -> Header {
        self.header
    }

    /// How many bytes the body holds so far.
    #[must_use]
    pub const fn body_len(&self) -> usize {
        self.buffer.len().saturating_sub(LENGTH_PREFIX + 2)
    }

    /// The body so far.
    #[must_use]
    pub fn body(&self) -> &[u8] {
        self.buffer.get(LENGTH_PREFIX + 2..).unwrap_or_default()
    }

    /// Appends one byte.
    pub fn write_u8(&mut self, value: u8) {
        self.buffer.push(value);
    }

    /// Appends a signed 16-bit integer.
    pub fn write_i16(&mut self, value: i16) {
        self.buffer.extend_from_slice(&value.to_be_bytes());
    }

    /// Appends an unsigned 16-bit integer.
    pub fn write_u16(&mut self, value: u16) {
        self.buffer.extend_from_slice(&value.to_be_bytes());
    }

    /// Appends a signed 32-bit integer.
    pub fn write_i32(&mut self, value: i32) {
        self.buffer.extend_from_slice(&value.to_be_bytes());
    }

    /// Appends a 64-bit float, big-endian IEEE 754.
    ///
    /// The bits are written as they are, which is what Netty's `writeDouble` does
    /// (`Double.doubleToRawLongBits`). Java's `DataOutputStream` would collapse every NaN to one
    /// canonical pattern instead; no packet carries a NaN, but the difference is worth knowing if
    /// this is ever compared with what a `DataOutputStream` writes.
    pub fn write_f64(&mut self, value: f64) {
        self.buffer.extend_from_slice(&value.to_be_bytes());
    }

    /// Appends a boolean as one byte: `1` for true, `0` for false.
    pub fn write_bool(&mut self, value: bool) {
        self.buffer.push(u8::from(value));
    }

    /// Appends a boolean as a 32-bit integer, `1` or `0`.
    ///
    /// Some packets carry their flags this way; the reference implementation spells it
    /// `appendInt(Boolean)`.
    pub fn write_bool_as_i32(&mut self, value: bool) {
        self.write_i32(i32::from(value));
    }

    /// Appends bytes with no length prefix of their own.
    pub fn write_raw(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
    }

    /// Appends a string: its UTF-8 length as an unsigned 16-bit integer, then its bytes.
    ///
    /// # Errors
    ///
    /// [`WriteError::StringTooLong`] when the encoded string needs more than 65 535 bytes. The
    /// reference implementation truncates the length field instead and emits an unparsable frame.
    pub fn write_string(&mut self, value: &str) -> Result<(), WriteError> {
        let bytes = value.as_bytes();
        let length = u16::try_from(bytes.len())
            .map_err(|_| WriteError::StringTooLong { bytes: bytes.len() })?;
        self.write_u16(length);
        self.buffer.extend_from_slice(bytes);
        Ok(())
    }

    /// Finishes the packet and returns the framed bytes, length prefix included.
    ///
    /// # Errors
    ///
    /// [`WriteError::FrameTooLong`] when the packet exceeds [`frame::MAX_FRAME_LENGTH`], which a
    /// peer would have to refuse. Reaching it means a packet was built wrongly, not that a client
    /// misbehaved.
    pub fn finish(self) -> Result<Vec<u8>, WriteError> {
        self.finish_within(frame::MAX_FRAME_LENGTH)
    }

    /// The same for a packet that may be as long as `most` bytes, prefix included. What a client sends is held
    /// to the ceiling; what a browser is told is not.
    ///
    /// # Errors
    ///
    /// [`WriteError::FrameTooLong`] when it is longer.
    pub fn finish_within(mut self, most: usize) -> Result<Vec<u8>, WriteError> {
        let total = self.buffer.len();
        if total > most {
            return Err(WriteError::FrameTooLong { bytes: total });
        }
        let announced = u32::try_from(total - LENGTH_PREFIX)
            .map_err(|_| WriteError::FrameTooLong { bytes: total })?;
        let prefix = announced.to_be_bytes();
        // The buffer always holds at least the four placeholder bytes, written by the constructor.
        if let Some(slot) = self.buffer.get_mut(..LENGTH_PREFIX) {
            slot.copy_from_slice(&prefix);
        }
        Ok(self.buffer)
    }
}
