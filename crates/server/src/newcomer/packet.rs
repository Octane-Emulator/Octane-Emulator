//! What people who are new are told.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Mistake, Starter, StarterGift};
use crate::reception::records::Template;

const NOVELTY: Header = Header::new(3738);
const NOT_THROUGH: Header = Header::new(3639);
const GIFTS: Header = Header::new(3575);
const BEGINNING: Header = Header::new(9496);
const ADDRESS: Header = Header::new(612);
const ADDRESS_SAID: Header = Header::new(1815);

/// How new somebody is, as [`NewcomerCare::novelty`](super::NewcomerCare::novelty) says it.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn novelty(novelty: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(NOVELTY);
    packet.write_i32(novelty);
    Packet::seal(packet)
}

/// There is a gift for somebody yet.
///
/// # Errors
///
/// None that can happen: the packet is empty.
pub fn not_through() -> Result<Packet, WriteError> {
    Packet::seal(PacketWriter::new(NOT_THROUGH))
}

/// The gifts that somebody chooses one of.
///
/// # Errors
///
/// [`WriteError`] when they are too much for one packet.
pub fn gifts(gifts: &[StarterGift]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(GIFTS);
    // One choice, on the first day, at the third step of that.
    for number in [1, 1, 3] {
        packet.write_i32(number);
    }
    packet.write_i32(length(gifts.len()));
    for gift in gifts {
        packet.write_string(&gift.picture)?;
        packet.write_i32(1);
        let (piece, room) = match &gift.what {
            Starter::Piece(name) => (name.as_str(), ""),
            Starter::Room(number) => ("", number.as_str()),
        };
        packet.write_string(piece)?;
        packet.write_string(room)?;
    }
    Packet::seal(packet)
}

/// The rooms somebody can begin with, who is asked how they look as well.
///
/// # Errors
///
/// [`WriteError`] when they are too much for one packet.
pub fn beginning(rooms: &[Template]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(BEGINNING);
    packet.write_i32(length(rooms.len()));
    for room in rooms {
        packet.write_i32(room.id);
        packet.write_string(&room.title)?;
        packet.write_string(&room.description)?;
        packet.write_string(&room.thumbnail)?;
    }
    Packet::seal(packet)
}

/// Where somebody's mail goes, whether that is known to be theirs, and whether they can say another.
///
/// # Errors
///
/// [`WriteError`] when the address is too long.
pub fn address(address: &str, is_verified: bool, can_change: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ADDRESS);
    packet.write_string(address)?;
    packet.write_bool(is_verified);
    packet.write_bool(can_change);
    Packet::seal(packet)
}

/// What came of saying another.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn address_said(mistake: Option<Mistake>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ADDRESS_SAID);
    packet.write_i32(mistake.map_or(0, |mistake| mistake as i32));
    Packet::seal(packet)
}

/// How many there are, as it is written.
fn length(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}
