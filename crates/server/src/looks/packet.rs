//! What clients are told of looks.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::Look;

const PROFILE_CHANGED: Header = Header::new(876);
const WARDROBE: Header = Header::new(3315);

/// The looks somebody keeps.
///
/// # Errors
///
/// [`WriteError`] when a figure is too long to send.
pub fn wardrobe(looks: &[Look]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(WARDROBE);
    packet.write_i32(1);
    packet.write_i32(i32::try_from(looks.len()).unwrap_or(i32::MAX));
    for look in looks {
        packet.write_i32(look.slot);
        packet.write_string(&look.figure)?;
        packet.write_string(look.gender.letter())?;
    }
    Packet::seal(packet)
}

/// Whoever looks at somebody's profile is to ask for it again.
///
/// # Errors
///
/// Never.
pub fn profile_changed(user: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PROFILE_CHANGED);
    packet.write_i32(user);
    Packet::seal(packet)
}
