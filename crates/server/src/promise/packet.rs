//! What clients are told of promises.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Candidate, Promise};

const PICK: Header = Header::new(66);
const KEPT: Header = Header::new(740);
const STANDING: Header = Header::new(3370);

/// What somebody may promise on a statue, and how many seconds they would have for it.
///
/// # Errors
///
/// [`WriteError`] when it is more than fits in a packet.
pub fn pick(item: i32, candidates: &[Candidate], seconds: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(PICK, 16 + candidates.len() * 48);
    packet.write_i32(item);
    packet.write_i32(i32::try_from(candidates.len()).unwrap_or(i32::MAX));
    for candidate in candidates {
        packet.write_i32(candidate.achievement.id);
        packet.write_i32(candidate.at);
        packet.write_string(&candidate.achievement.badge(candidate.to))?;
        packet.write_i32(candidate.to);
        packet.write_i32(candidate.obstacle);
    }
    packet.write_i32(seconds);
    Packet::seal(packet)
}

/// What is promised on a statue, how far somebody is and has to be, and how many seconds they have left.
///
/// # Errors
///
/// [`WriteError`] when the badge is too long to send.
pub fn standing(promise: &Promise, far: (i32, i32), now: i64) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(STANDING, 64);
    packet.write_i32(promise.item);
    packet.write_i32(promise.achievement);
    packet.write_string(&promise.badge)?;
    packet.write_i32(far.0);
    packet.write_i32(far.1);
    let left = promise.until.saturating_sub(now).max(0);
    packet.write_i32(i32::try_from(left).unwrap_or(i32::MAX));
    Packet::seal(packet)
}

/// A promise was kept, on a statue of this name.
///
/// # Errors
///
/// [`WriteError`] when the badge is too long to send.
pub fn kept(statue: &str, badge: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(KEPT, 64);
    packet.write_string(statue)?;
    packet.write_string(badge)?;
    Packet::seal(packet)
}
