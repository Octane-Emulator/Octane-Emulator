//! What a client is told only because a website has asked for it.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

const POPUP: Header = Header::new(3945);

/// Shows a picture large.
///
/// # Errors
///
/// [`WriteError`] when its address is too long to send.
pub fn popup(picture: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(POPUP);
    packet.write_string(picture)?;
    Packet::seal(packet)
}
