//! The frame codec: how packets are delimited on the wire.
//!
//! A frame is a big-endian `u32` length, then that many bytes: a big-endian `u16` header followed
//! by the packet body.
//!
//! ```text
//! +--------------+----------+------------------+
//! | length: u32  | hdr: u16 | body: length - 2 |
//! +--------------+----------+------------------+
//!  \-- not counted by length --/
//! ```
//!
//! The length counts the header and the body, but not itself — the reference implementation writes
//! a zero placeholder, appends the packet, then patches the field with `total - 4`.
//!
//! [`decode`] reproduces Netty's `LengthFieldBasedFrameDecoder` as the emulator configures it,
//! including the order of its checks: an over-long frame is refused as soon as its length field
//! arrives, before waiting for the rest of the bytes, so a client cannot make the server buffer
//! gigabytes by announcing them.

use crate::Header;

/// Bytes in the length prefix.
const LENGTH_PREFIX: usize = 4;

/// Bytes in the header that follows the prefix.
const HEADER_LEN: usize = 2;

/// The largest frame accepted, length prefix included.
///
/// The reference implementation sizes this after the largest camera packet: a 320×320 image at four
/// bytes a pixel is 409 600 bytes, plus 8 192 for overhead.
pub const MAX_FRAME_LENGTH: usize = 417_792;

/// The largest packet body accepted, in bytes.
pub const MAX_BODY_LENGTH: usize = MAX_FRAME_LENGTH - LENGTH_PREFIX - HEADER_LEN;

/// One decoded frame, borrowing the body from the input buffer.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Frame<'a> {
    /// The message id.
    pub header: Header,
    /// The packet body, without the header.
    pub body: &'a [u8],
}

impl core::fmt::Debug for Frame<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Frame")
            .field("header", &self.header)
            .field("body_len", &self.body.len())
            .finish()
    }
}

/// Why a stream of bytes is not a valid frame.
///
/// Either of these means the peer is not speaking the protocol: the connection should be closed
/// rather than resynchronised, because there is no way to tell where the next frame begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FrameError {
    /// The announced frame is larger than [`MAX_FRAME_LENGTH`].
    #[error("frame announces {announced} bytes, more than the {MAX_FRAME_LENGTH} byte maximum")]
    TooLong {
        /// The total frame length the prefix announced, prefix included.
        announced: u64,
    },
    /// The frame is too short to hold a header.
    #[error("frame holds {length} bytes, too few for a {HEADER_LEN} byte header")]
    NoHeader {
        /// How many bytes the frame announced after its prefix.
        length: usize,
    },
}

/// Decodes the first frame in `input`.
///
/// Returns the frame and how many bytes of `input` it occupied, or `Ok(None)` when `input` does not
/// hold a whole frame yet and the caller should read more.
///
/// # Errors
///
/// [`FrameError::TooLong`] when the length prefix exceeds [`MAX_FRAME_LENGTH`], and
/// [`FrameError::NoHeader`] when the frame is too short to hold a header. Both are fatal for the
/// connection.
pub fn decode(input: &[u8]) -> Result<Option<(Frame<'_>, usize)>, FrameError> {
    let [b0, b1, b2, b3, rest @ ..] = input else {
        return Ok(None);
    };
    let announced = u32::from_be_bytes([*b0, *b1, *b2, *b3]);

    // Netty adds the prefix back in before comparing against the maximum, and refuses an over-long
    // frame before checking whether its bytes have arrived.
    let total = u64::from(announced) + LENGTH_PREFIX as u64;
    if total > MAX_FRAME_LENGTH as u64 {
        return Err(FrameError::TooLong { announced: total });
    }
    // The cast cannot truncate: `total` is at most MAX_FRAME_LENGTH, which is a `usize`.
    let length =
        usize::try_from(announced).map_err(|_| FrameError::TooLong { announced: total })?;

    let Some(frame) = rest.get(..length) else {
        return Ok(None);
    };

    let [h0, h1, body @ ..] = frame else {
        return Err(FrameError::NoHeader { length });
    };

    Ok(Some((
        Frame {
            header: Header::new(u16::from_be_bytes([*h0, *h1])),
            body,
        },
        LENGTH_PREFIX + length,
    )))
}

/// Writes a framed packet into `out`: the length prefix, the header, then `body`.
///
/// # Errors
///
/// [`FrameError::TooLong`] when the body would push the frame past [`MAX_FRAME_LENGTH`].
pub fn encode_into(out: &mut Vec<u8>, header: Header, body: &[u8]) -> Result<(), FrameError> {
    let length = HEADER_LEN + body.len();
    let total = length as u64 + LENGTH_PREFIX as u64;
    if total > MAX_FRAME_LENGTH as u64 {
        return Err(FrameError::TooLong { announced: total });
    }
    // Fits in a u32: `total` is at most MAX_FRAME_LENGTH.
    let announced = u32::try_from(length).map_err(|_| FrameError::TooLong { announced: total })?;

    out.reserve(LENGTH_PREFIX + length);
    out.extend_from_slice(&announced.to_be_bytes());
    out.extend_from_slice(&header.get().to_be_bytes());
    out.extend_from_slice(body);
    Ok(())
}
