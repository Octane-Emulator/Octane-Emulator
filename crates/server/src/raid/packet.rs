//! What a client is told of it.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Look, Saved};
use crate::shop::notice::notice;

const SAVED: Header = Header::new(958);
const MAY_PROTECT: Header = Header::new(2671);
const PROTECTION: Header = Header::new(3877);

fn write_look(packet: &mut PacketWriter, look: &Look) {
    let guard = &look.guard;
    packet.write_bool(guard.is_on);
    packet.write_i32(guard.sensitivity);
    packet.write_i32(guard.bans.into());
    packet.write_i32(guard.bans_for);
    packet.write_bool(guard.keeps_out);
    packet.write_i32(guard.keeps_out_for);
    packet.write_i32(guard.keeps_out_from);
    packet.write_bool(look.is_raided);
    packet.write_i32(look.last_raid);
}

/// Whether somebody may have a room protected, for which there is a button then.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn may_protect(room: i32, may: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(MAY_PROTECT);
    packet.write_i32(room);
    packet.write_bool(may);
    Packet::seal(packet)
}

/// How a room is protected.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn protection(room: i32, look: &Look) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PROTECTION);
    packet.write_i32(room);
    write_look(&mut packet, look);
    Packet::seal(packet)
}

/// What came of saving that, and how it is protected now.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn saved(room: i32, what: Saved, look: &Look) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SAVED);
    packet.write_i32(room);
    packet.write_i32(what as i32);
    write_look(&mut packet, look);
    Packet::seal(packet)
}

/// Tells the owner of a room that it is raided, and where they can have it protected if it is not.
///
/// # Errors
///
/// [`WriteError`] when the room is called too much to send.
pub fn alarm(room: i32, name: &str, is_protected: bool) -> Result<Packet, WriteError> {
    if is_protected {
        return notice("raid.protection.active_alert", &[("roomname", name)]);
    }
    let link = format!("navigator/raidprotection/{room}");
    notice(
        "raid.protection.shadow_alert",
        &[
            ("roomname", name),
            ("linkTitle", "raid.protection.shadow_alert.link"),
            ("linkUrl", &link),
        ],
    )
}
