//! Telling clients that furniture is called otherwise.

use polaris_game::furniture::Mount;
use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::reader::Entry;

const RENAMED: Header = Header::new(10047);

/// What some furniture is called from now on.
///
/// # Errors
///
/// [`WriteError`] when it is too much for a packet.
pub fn renamed(entries: &[Entry]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(RENAMED);
    packet.write_i32(0);
    packet.write_i32(i32::try_from(entries.len()).unwrap_or(i32::MAX));
    for entry in entries {
        packet.write_string(match entry.mount {
            Mount::Floor => "S",
            Mount::Wall => "I",
        })?;
        packet.write_i32(entry.id);
        for text in [&entry.classname, &entry.name, &entry.description] {
            packet.write_string(text)?;
        }
    }
    Packet::seal(packet)
}

/// Everything about furniture is to be fetched again.
///
/// # Errors
///
/// Never, as there is hardly anything in it.
pub fn all_is_new() -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(RENAMED);
    packet.write_i32(1);
    Packet::seal(packet)
}
