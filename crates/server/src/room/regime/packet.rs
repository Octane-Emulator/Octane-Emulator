//! What clients are told of who may do what in a room.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

const RIGHTS_LIST: Header = Header::new(1284);
const RIGHTS_TAKEN: Header = Header::new(1327);
const BANNED_LIST: Header = Header::new(1869);
const RIGHTS_GIVEN: Header = Header::new(2088);
const ROOM_MUTED: Header = Header::new(2533);
const PARDONED: Header = Header::new(3429);

/// Somebody on a list: their number and their name.
pub type Named = (i32, String);

/// Who has been given rights in a room.
///
/// # Errors
///
/// [`WriteError`] when a name is too long to send.
pub fn right_holders(room: i32, people: &[Named]) -> Result<Packet, WriteError> {
    list(RIGHTS_LIST, room, people)
}

/// Who is banned from a room. The reference implementation sends nothing when nobody is.
///
/// # Errors
///
/// [`WriteError`] when a name is too long to send.
pub fn banned(room: i32, people: &[Named]) -> Result<Packet, WriteError> {
    list(BANNED_LIST, room, people)
}

fn list(header: Header, room: i32, people: &[Named]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(header);
    packet.write_i32(room);
    packet.write_i32(i32::try_from(people.len()).unwrap_or(i32::MAX));
    for (user, name) in people {
        packet.write_i32(*user);
        packet.write_string(name)?;
    }
    Packet::seal(packet)
}

/// Somebody has rights in a room now.
///
/// # Errors
///
/// [`WriteError`] when the name is too long to send.
pub fn given(room: i32, user: i32, name: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(RIGHTS_GIVEN);
    packet.write_i32(room);
    packet.write_i32(user);
    packet.write_string(name)?;
    Packet::seal(packet)
}

/// Somebody has no rights in a room any more.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn taken(room: i32, user: i32) -> Result<Packet, WriteError> {
    about(RIGHTS_TAKEN, room, user)
}

/// Somebody is not banned from a room any more.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn pardoned(room: i32, user: i32) -> Result<Packet, WriteError> {
    about(PARDONED, room, user)
}

fn about(header: Header, room: i32, user: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(header);
    packet.write_i32(room);
    packet.write_i32(user);
    Packet::seal(packet)
}

/// Whether nobody but those with rights may speak in the room.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn room_muted(is_muted: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ROOM_MUTED);
    packet.write_bool(is_muted);
    Packet::seal(packet)
}
