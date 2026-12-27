//! What clients are told of the effects somebody has. That they have a new one is among what the shop tells.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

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
