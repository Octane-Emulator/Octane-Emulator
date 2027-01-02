//! The Octane wire protocol.
//!
//! This crate is the boundary between the bytes a client sends and the types the emulator works
//! with, and nothing else: it has no runtime, no sockets and no state, so it can be tested
//! exhaustively and reused by tools as well as by the server.
//!
//! - [`frame`] delimits packets on the stream: a length prefix, a header, a body.
//! - [`PacketReader`] reads the fields of a body.
//! - [`PacketWriter`] builds a packet to send.
//! - [`Packet`] is a finished one, which any number of clients can be sent without copying it.
//!
//! ```
//! use octane_protocol::{Header, PacketReader, PacketWriter, frame};
//!
//! let mut packet = PacketWriter::new(Header::new(3005));
//! packet.write_i32(42);
//! packet.write_string("hello")?;
//! let bytes = packet.finish()?;
//!
//! let (decoded, consumed) = frame::decode(&bytes)?.expect("a whole frame");
//! assert_eq!(consumed, bytes.len());
//! assert_eq!(decoded.header, Header::new(3005));
//!
//! let mut reader = PacketReader::new(decoded.body);
//! assert_eq!(reader.read_i32()?, 42);
//! assert_eq!(reader.read_string()?, "hello");
//! assert!(reader.is_empty());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Fidelity
//!
//! Every byte here has to match what the existing client already speaks, so the reference
//! implementation's behaviour is reproduced rather than improved, and each place where it is not is
//! called out in the documentation:
//!
//! - all integers are big-endian, strings are a `u16` byte count then UTF-8, booleans are one byte
//!   that is true only when it equals `1`;
//! - invalid UTF-8 is replaced, never refused ([`PacketReader::read_string`]);
//! - reads past the end of a body yield an error instead of a silent zero, and the old tolerance is
//!   available where a handler needs it ([`PacketReader::read_string_clamped`]);
//! - a string too long for its `u16` length field is an error rather than a silently truncated
//!   length, which would corrupt the frame ([`PacketWriter::write_string`]);
//! - headers are unsigned here, where the reference implementation widens them as signed
//!   ([`Header`]).

mod header;
mod packet;
mod reader;
mod spelled;
mod writer;

pub mod frame;

pub use frame::{Frame, FrameError, MAX_BODY_LENGTH, MAX_FRAME_LENGTH};
pub use header::Header;
pub use packet::Packet;
pub use reader::{PacketReader, ReadError};
pub use spelled::Spelled;
pub use writer::{PacketWriter, WriteError};
