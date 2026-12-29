//! What clients are told of the video that is on in a room.

use std::collections::BTreeSet;

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::Showing;

const SHOWN: Header = Header::new(8001);
const WATCHERS: Header = Header::new(8002);
const ALLOWED: Header = Header::new(8003);

fn length(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}

/// This is on from now on.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn shown(showing: &Showing) -> Result<Packet, WriteError> {
    said(&showing.video, &showing.name, &showing.list)
}

/// Nothing is on any more. Whoever has ended it is named if they have done so by themselves.
///
/// # Errors
///
/// [`WriteError`] when the list is too long to send.
pub fn over(by: &str, list: &[String]) -> Result<Packet, WriteError> {
    said("", by, list)
}

fn said(video: &str, by: &str, list: &[String]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SHOWN);
    packet.write_string(video)?;
    packet.write_string(by)?;
    packet.write_i32(length(list.len()));
    for video in list {
        packet.write_string(video)?;
    }
    Packet::seal(packet)
}

/// Who has their window open.
///
/// # Errors
///
/// [`WriteError`] when there are more than a packet holds.
pub fn watchers(users: &BTreeSet<i32>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(WATCHERS);
    packet.write_i32(length(users.len()));
    for &user in users {
        packet.write_i32(user);
    }
    Packet::seal(packet)
}

/// Whether videos can be started in the room.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn allowed(are_allowed: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(ALLOWED, 4);
    packet.write_i32(are_allowed.into());
    Packet::seal(packet)
}
