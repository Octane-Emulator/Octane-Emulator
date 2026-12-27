//! What clients are told of the effects somebody has. That they have a new one is among what the shop tells.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

const FOLLOW: Header = Header::new(2023);
const WORN: Header = Header::new(1959);

/// Somebody wears an effect of theirs, which lasts so many seconds, or for good.
///
/// # Errors
///
/// Never.
pub fn worn(number: i32, lasts: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(WORN);
    packet.write_i32(number);
    packet.write_i32(lasts);
    packet.write_bool(lasts <= 0);
    Packet::seal(packet)
}

/// The client is to follow a link, as if somebody had clicked it.
///
/// # Errors
///
/// [`WriteError`] when the link is too long.
pub fn follow(link: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(FOLLOW);
    packet.write_string(link)?;
    Packet::seal(packet)
}
