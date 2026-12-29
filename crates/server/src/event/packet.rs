//! What a client is told of events in rooms.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::RoomEvent;
use crate::room::RoomRecord;

const WORDED: Header = Header::new(1759);
const EVENT: Header = Header::new(1840);
const PLACES: Header = Header::new(2468);
const MAY_HOST: Header = Header::new(2599);
const OVER: Header = Header::new(3479);

const SECONDS_IN_A_MINUTE: i64 = 60;

/// So many whole minutes, as the client takes them.
fn minutes(seconds: i64) -> i32 {
    let minutes = seconds.checked_div(SECONDS_IN_A_MINUTE).unwrap_or(0);
    i32::try_from(minutes).unwrap_or(i32::MAX)
}

/// In how many minutes something ends.
#[must_use]
pub fn left(event: &RoomEvent, now: i64) -> i32 {
    minutes(event.until.saturating_sub(now))
}

/// There is no event on in the room.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn none() -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(EVENT);
    // The event, whose it is, their name, the room, what kind it is, its name and what is said of
    // it, and when it began, when it ends and its category.
    packet.write_i32(-1);
    packet.write_i32(-1);
    packet.write_string("")?;
    packet.write_i32(0);
    packet.write_i32(0);
    packet.write_string("")?;
    packet.write_string("")?;
    packet.write_i32(0);
    packet.write_i32(0);
    packet.write_i32(0);
    Packet::seal(packet)
}

/// What is on in a room.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn on(room: &RoomRecord, event: &RoomEvent, now: i64) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(EVENT);
    packet.write_i32(room.id);
    packet.write_i32(room.owner_id);
    packet.write_string(&room.owner_name)?;
    packet.write_i32(room.id);
    packet.write_i32(1);
    packet.write_string(&event.title)?;
    packet.write_string(&event.text)?;
    packet.write_i32(minutes(now.saturating_sub(event.since)));
    packet.write_i32(left(event, now));
    packet.write_i32(event.category);
    Packet::seal(packet)
}

/// What is on in a room, or that nothing is.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn whatever_is_on(room: &RoomRecord, now: i64) -> Result<Packet, WriteError> {
    match room.event.as_ref().filter(|event| event.is_on(now)) {
        Some(event) => on(room, event, now),
        None => none(),
    }
}

/// The event is over.
///
/// # Errors
///
/// None that can happen: the packet has no body.
pub fn over() -> Result<Packet, WriteError> {
    Packet::seal(PacketWriter::with_capacity(OVER, 0))
}

/// Which text of an event has words in it that the hotel does not want to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// What it is called.
    Title,
    /// What is said of it.
    Text,
}

/// Tells somebody what became of a text of theirs.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn worded(part: Part, text: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(WORDED);
    packet.write_i32(match part {
        Part::Title => 0,
        Part::Text => 1,
    });
    packet.write_string(text)?;
    Packet::seal(packet)
}

/// Why nothing comes of what somebody wants with an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hitch {
    /// There is nobody in the room.
    NotInARoom,
    /// The room is not theirs.
    NotTheirs,
}

/// Tells somebody why nothing comes of it.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn may_not(why: Hitch) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(MAY_HOST);
    packet.write_bool(false);
    packet.write_i32(match why {
        Hitch::NotInARoom => 1,
        Hitch::NotTheirs => 2,
    });
    Packet::seal(packet)
}

/// The rooms that somebody can have an event in.
///
/// # Errors
///
/// [`WriteError`] when a name is too long to send, or there are more than fit in a packet.
pub fn places(rooms: &[(i32, String)]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PLACES);
    packet.write_bool(true);
    packet.write_i32(i32::try_from(rooms.len()).unwrap_or(i32::MAX));
    for (room, name) in rooms {
        packet.write_i32(*room);
        packet.write_string(name)?;
        packet.write_bool(true);
    }
    Packet::seal(packet)
}
