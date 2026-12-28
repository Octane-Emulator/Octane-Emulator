//! What a client is told of it.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Cinema, Showing};

const SHOWING: Header = Header::new(8001);
const WATCHERS: Header = Header::new(8002);
const MAY_SHOW: Header = Header::new(8003);

/// What is on in a room.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn showing(showing: &Showing) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SHOWING);
    packet.write_string(&showing.video)?;
    packet.write_string(&showing.by)?;
    packet.write_i32(i32::try_from(showing.next.len()).unwrap_or(i32::MAX));
    for item in &showing.next {
        packet.write_string(item)?;
    }
    Packet::seal(packet)
}

/// Who is watching.
///
/// # Errors
///
/// [`WriteError`] when it is too many to send.
pub fn watchers(cinema: &Cinema) -> Result<Packet, WriteError> {
    let watchers = cinema.watchers();
    let mut packet = PacketWriter::new(WATCHERS);
    packet.write_i32(i32::try_from(watchers.len()).unwrap_or(i32::MAX));
    for user in watchers {
        packet.write_i32(user);
    }
    Packet::seal(packet)
}

/// Whether anything can be put on in a room.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn may_show(may: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(MAY_SHOW);
    packet.write_i32(may.into());
    Packet::seal(packet)
}
