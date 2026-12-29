//! What clients are told of badges.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::Insignia;
use crate::badge::packet::rarity;

const ALL: Header = Header::new(717);
const ONE: Header = Header::new(3228);

/// All the badges somebody has, and where they wear some.
///
/// # Errors
///
/// [`WriteError`] when a code is too long to send.
pub fn all(badges: &[Insignia]) -> Result<Packet, WriteError> {
    let count = |count: usize| i32::try_from(count).unwrap_or(i32::MAX);
    let mut packet = PacketWriter::new(ALL);
    packet.write_i32(count(badges.len()));
    for badge in badges {
        packet.write_i32(badge.id);
        packet.write_string(&badge.code)?;
        packet.write_i32(badge.owners);
        packet.write_i32(rarity(badge.owners));
    }
    let worn = badges.iter().filter(|badge| badge.slot > 0);
    packet.write_i32(count(worn.clone().count()));
    for badge in worn {
        packet.write_i32(badge.slot);
        packet.write_string(&badge.code)?;
    }
    Packet::seal(packet)
}

/// How rare a badge is, and which number it has as somebody's own, or 0.
///
/// # Errors
///
/// [`WriteError`] when its code is too long to send.
pub fn one(id: i32, code: &str, owners: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ONE);
    packet.write_i32(id);
    packet.write_string(code)?;
    packet.write_i32(owners);
    packet.write_i32(rarity(owners));
    Packet::seal(packet)
}
