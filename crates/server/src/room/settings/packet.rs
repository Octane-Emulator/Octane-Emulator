//! What a client is told of how a room is set.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::Complaint;
use crate::room::{Chat, RoomRecord};

const CHAT: Header = Header::new(1191);
const SETTINGS: Header = Header::new(1498);
const REFUSED: Header = Header::new(1555);
const CHOOSE_CATEGORY: Header = Header::new(3896);

/// How a room is set, for whoever may see it.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn settings(room: &RoomRecord) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SETTINGS);
    packet.write_i32(room.id);
    packet.write_string(&room.name)?;
    packet.write_string(&room.description)?;
    packet.write_i32(room.access.number());
    packet.write_i32(room.category);
    packet.write_i32(room.max_users);
    // How many it could be for, which the reference implementation says is the same.
    packet.write_i32(room.max_users);
    packet.write_i32(i32::try_from(room.tags.len()).unwrap_or(i32::MAX));
    for tag in &room.tags {
        packet.write_string(tag)?;
    }
    packet.write_i32(room.trade_mode);
    for is_set in [
        room.allows_pets,
        room.feeds_pets,
        room.allows_walkthrough,
        room.hides_walls,
    ] {
        packet.write_i32(is_set.into());
    }
    packet.write_i32(room.wall_thickness);
    packet.write_i32(room.floor_thickness);
    write_chat(&mut packet, room.chat);
    packet.write_bool(false);
    packet.write_i32(room.moderation.mute);
    packet.write_i32(room.moderation.kick);
    packet.write_i32(room.moderation.ban);
    packet.write_i32(room.allows_underpass.into());
    packet.write_i32(room.silences_pets.into());
    packet.write_i32(room.leaves_by_door.into());
    packet.write_i32(room.idling.sleeps.into());
    packet.write_i32(room.idling.sleeps_after);
    packet.write_i32(room.idling.leaves.into());
    packet.write_i32(room.idling.leaves_after);
    packet.write_bool(room.is_locked_for_loans);
    packet.write_i32(room.group.as_ref().map_or(0, |group| group.id));
    packet.write_bool(!room.password.is_empty());
    Packet::seal(packet)
}

/// How chat works in a room from now on.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn chat(room: &RoomRecord) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CHAT);
    write_chat(&mut packet, room.chat);
    Packet::seal(packet)
}

fn write_chat(packet: &mut PacketWriter, chat: Chat) {
    for number in [
        chat.mode,
        chat.weight,
        chat.speed,
        chat.distance,
        chat.protection,
    ] {
        packet.write_i32(number);
    }
}

/// Tells somebody that a room cannot be set like that, and why.
///
/// # Errors
///
/// [`WriteError`] when what it is about is too long to send.
pub fn refused(room: i32, why: Complaint, about: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(REFUSED);
    packet.write_i32(room);
    packet.write_i32(match why {
        Complaint::NoPassword => 5,
        Complaint::Name => 7,
        Complaint::UnwantedName => 8,
        Complaint::UnwantedDescription => 10,
        Complaint::UnwantedTag => 11,
        Complaint::ReservedTag => 12,
        Complaint::LongTag => 13,
        Complaint::Time => 16,
    });
    packet.write_string(about)?;
    Packet::seal(packet)
}

/// Asks for another category for a room that has just been set to one that it cannot be under.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn choose_category() -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CHOOSE_CATEGORY);
    // The other number is for a new room.
    packet.write_i32(2);
    Packet::seal(packet)
}
