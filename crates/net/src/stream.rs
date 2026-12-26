//! Reassembling packets from a stream of WebSocket payloads.
//!
//! In the reference implementation the frame decoder sits *after* the WebSocket codec, so it reads
//! the payloads of WebSocket messages rather than raw TCP bytes. One payload therefore carries no
//! particular number of packets: it may hold several, or part of one, and a packet may be split
//! across any number of payloads. Treating one payload as one packet works until a client splits a
//! large one — a mistake that is invisible in testing against a well-behaved client and shows up in
//! production as a corrupted roster.
//!
//! This accumulator makes that explicit: payloads go in, whole packets come out.

use polaris_protocol::{Header, frame};

/// One packet, lifted out of the stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    /// Which packet it is.
    pub header: Header,
    /// Its body, without the length prefix or the header.
    pub body: Vec<u8>,
}

/// Buffers incoming bytes and yields whole packets.
///
/// The buffer cannot grow without bound: a frame longer than
/// [`frame::MAX_FRAME_LENGTH`](polaris_protocol::frame::MAX_FRAME_LENGTH) is refused by the decoder
/// as soon as its length prefix arrives, before the body is waited for, so a client cannot make the
/// server hold an arbitrary amount of memory by announcing a huge frame.
#[derive(Debug, Default)]
pub struct Packets {
    buffer: Vec<u8>,
}

impl Packets {
    /// An empty accumulator.
    #[must_use]
    pub const fn new() -> Self {
        Self { buffer: Vec::new() }
    }

    /// Adds the payload of one WebSocket message.
    pub fn push(&mut self, payload: &[u8]) {
        self.buffer.extend_from_slice(payload);
    }

    /// How many bytes are buffered, waiting for the rest of a packet.
    #[must_use]
    pub const fn buffered(&self) -> usize {
        self.buffer.len()
    }

    /// Takes the next whole packet, if one has arrived.
    ///
    /// `Ok(None)` means the packet is still incomplete — call again when more has arrived.
    ///
    /// # Errors
    ///
    /// A [`frame::FrameError`] means the stream is not a packet stream, and the connection cannot
    /// be recovered: the decoder has no way to resynchronise, because it cannot tell where the next
    /// frame would start. The caller's only correct response is to close the connection.
    pub fn pop(&mut self) -> Result<Option<Packet>, frame::FrameError> {
        let Some((frame, consumed)) = frame::decode(&self.buffer)? else {
            return Ok(None);
        };

        let packet = Packet {
            header: frame.header,
            body: frame.body.to_vec(),
        };

        // `consumed` is what the decoder reports it read, so it is always within the buffer.
        self.buffer.drain(..consumed.min(self.buffer.len()));

        Ok(Some(packet))
    }

    /// Takes the first byte of the stream without consuming it.
    ///
    /// Used once per connection for the cross-domain policy probe, which looks at the first byte a
    /// client sends.
    #[must_use]
    pub fn first(&self) -> Option<u8> {
        self.buffer.first().copied()
    }
}
