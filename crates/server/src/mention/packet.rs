//! What clients are told of who has named somebody.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::Mention;

const NAMED: Header = Header::new(4801);
const LIST: Header = Header::new(4802);
const PAGE: Header = Header::new(4803);

/// Somebody has just named whoever this goes to.
///
/// # Errors
///
/// [`WriteError`] when it does not fit in a packet.
pub fn named(mention: &Mention) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(NAMED);
    write(&mut packet, mention)?;
    Packet::seal(packet)
}

fn write(packet: &mut PacketWriter, mention: &Mention) -> Result<(), WriteError> {
    packet.write_i32(mention.id);
    packet.write_i32(mention.by);
    packet.write_string(&mention.name)?;
    packet.write_string(&mention.figure)?;
    packet.write_i32(mention.room);
    packet.write_string(&mention.room_name)?;
    packet.write_string(&mention.text)?;
    packet.write_i32(mention.kind);
    packet.write_i32(mention.at);
    Ok(())
}

/// Who has named them, the last one first, and whether there are more. It is the beginning of the list, or what comes
/// further back.
///
/// # Errors
///
/// [`WriteError`] when it does not fit in a packet.
pub fn list(mentions: &[Mention], has_more: bool, is_further: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(if is_further { PAGE } else { LIST });
    packet.write_i32(i32::try_from(mentions.len()).unwrap_or(i32::MAX));
    for mention in mentions {
        write(&mut packet, mention)?;
        packet.write_bool(mention.is_read);
    }
    packet.write_bool(has_more);
    Packet::seal(packet)
}
