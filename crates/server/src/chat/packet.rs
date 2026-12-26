//! What a client is told of its own user's chat. What is said in a room is the room's to tell.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

const IGNORED: Header = Header::new(126);
const SILENCED: Header = Header::new(566);
const MUTED: Header = Header::new(826);

/// Whom they ignore.
///
/// # Errors
///
/// [`WriteError`] when there are too many of them to send.
pub fn ignored(users: &[i32]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(IGNORED, 4 + users.len() * 4);
    packet.write_i32(i32::try_from(users.len()).unwrap_or(i32::MAX));
    for &user in users {
        packet.write_i32(user);
    }
    Packet::seal(packet)
}

/// Has the client take no more lines for so many seconds, and count them down.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn silenced(seconds: i32) -> Result<Packet, WriteError> {
    count_down(SILENCED, seconds)
}

/// How many more seconds they are muted for, for the client to say so.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn muted(seconds: i32) -> Result<Packet, WriteError> {
    count_down(MUTED, seconds)
}

fn count_down(header: Header, seconds: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(header, 4);
    packet.write_i32(seconds);
    Packet::seal(packet)
}
