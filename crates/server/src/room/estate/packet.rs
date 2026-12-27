//! What a client is told of rooms as things to have.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

const FAVOURITES: Header = Header::new(151);
const MAY_CREATE: Header = Header::new(378);
const SCORE: Header = Header::new(482);
const SAVED: Header = Header::new(948);
const CREATED: Header = Header::new(1304);
const NOTICE: Header = Header::new(1992);
const FAVOURITE: Header = Header::new(2524);
const CHANGED: Header = Header::new(3297);
const CHOOSE_CATEGORY: Header = Header::new(3896);

/// Which rooms are somebody's favourites, and how many may be.
///
/// # Errors
///
/// None that can happen: nobody has that many.
pub fn favourites(rooms: &[i32], most: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(FAVOURITES);
    packet.write_i32(most);
    packet.write_i32(i32::try_from(rooms.len()).unwrap_or(i32::MAX));
    for &room in rooms {
        packet.write_i32(room);
    }
    Packet::seal(packet)
}

/// A room is one of somebody's favourites from now on, or no longer.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn favourite(room: i32, is_one: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(FAVOURITE);
    packet.write_i32(room);
    packet.write_bool(is_one);
    Packet::seal(packet)
}

/// Whether somebody who has this many rooms may have another.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn may_create(rooms: i32, most: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(MAY_CREATE);
    packet.write_i32(i32::from(rooms >= most));
    packet.write_i32(most);
    Packet::seal(packet)
}

/// Somebody has a new room.
///
/// # Errors
///
/// [`WriteError`] when the name is too long to send.
pub fn created(room: i32, name: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CREATED);
    packet.write_i32(room);
    packet.write_string(name)?;
    Packet::seal(packet)
}

/// Asks the owner of a new room what it is to be listed under.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn choose_category() -> Result<Packet, WriteError> {
    // The other number is for a room that is not new.
    number(CHOOSE_CATEGORY, 1)
}

/// Shows a notice that the client has the words for.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn notice(name: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(NOTICE);
    packet.write_string(name)?;
    // What to fill in, of which there is nothing.
    packet.write_i32(0);
    Packet::seal(packet)
}

/// How many have liked a room, and whether somebody still may.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn score(score: i32, may_like: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SCORE);
    packet.write_i32(score);
    packet.write_bool(may_like);
    Packet::seal(packet)
}

/// Tells those in a room that something about it has changed.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn changed(room: i32) -> Result<Packet, WriteError> {
    number(CHANGED, room)
}

/// Tells whoever has changed something about a room that it is done.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn saved(room: i32) -> Result<Packet, WriteError> {
    number(SAVED, room)
}

fn number(header: Header, number: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(header);
    packet.write_i32(number);
    Packet::seal(packet)
}
