//! What a client is told of a code somebody hands in.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

const REFUSED: Header = Header::new(714);
const NOTE: Header = Header::new(934);
const TAKEN: Header = Header::new(3336);

/// Somebody has what the code is good for.
///
/// # Errors
///
/// Never.
pub fn taken() -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(TAKEN);
    packet.write_string("")?;
    packet.write_string("")?;
    Packet::seal(packet)
}

/// There is no such code.
///
/// # Errors
///
/// Never.
pub fn unknown() -> Result<Packet, WriteError> {
    refused("0")
}

/// Something is wrong with the code or with handing it in.
///
/// # Errors
///
/// Never.
pub fn failed() -> Result<Packet, WriteError> {
    refused("1")
}

fn refused(why: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(REFUSED);
    packet.write_string(why)?;
    Packet::seal(packet)
}

/// Somebody has handed this one in often enough.
///
/// # Errors
///
/// Never.
pub fn enough() -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(NOTE);
    packet.write_i32(0);
    packet.write_string("You have exceeded the limit for redeeming this voucher.")?;
    Packet::seal(packet)
}
