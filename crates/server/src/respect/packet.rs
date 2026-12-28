//! What clients are told of what people say of themselves.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

const TAGS: Header = Header::new(1255);

/// What whoever goes by this number in a room says of themselves, as it is kept.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn tags(unit: i32, tags: &str) -> Result<Packet, WriteError> {
    let tags = super::tags_of(tags);
    let mut packet = PacketWriter::new(TAGS);
    packet.write_i32(unit);
    packet.write_i32(i32::try_from(tags.len()).unwrap_or(i32::MAX));
    for tag in &tags {
        packet.write_string(tag)?;
    }
    Packet::seal(packet)
}
