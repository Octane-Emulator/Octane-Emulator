//! What clients are told of what everybody works for together.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{CrowdState, Goal, Share, Won};

const PROGRESS: Header = Header::new(2525);
const CROWD: Header = Header::new(2737);
const WON: Header = Header::new(3319);
const CHOSEN: Header = Header::new(1435);

fn count(length: usize) -> i32 {
    i32::try_from(length).unwrap_or(i32::MAX)
}

/// How far everybody has come, and what somebody has done for it. Without a goal it is one that is over.
///
/// # Errors
///
/// [`WriteError`] when it does not fit in a packet.
pub fn progress(goal: Option<&Goal>, share: Share, now: i64) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PROGRESS);
    let Some(goal) = goal else {
        packet.write_bool(true);
        for _ in 0..6 {
            packet.write_i32(0);
        }
        packet.write_string("")?;
        packet.write_i32(0);
        packet.write_i32(0);
        return Packet::seal(packet);
    };
    packet.write_bool(goal.is_over(now));
    packet.write_i32(share.score);
    packet.write_i32(share.rank);
    packet.write_i32(goal.score);
    packet.write_i32(count(goal.level()));
    packet.write_i32(goal.left());
    packet.write_i32(goal.percent());
    packet.write_string(&goal.code)?;
    let left = i64::from(goal.until).saturating_sub(now).max(0);
    packet.write_i32(i32::try_from(left).unwrap_or(i32::MAX));
    packet.write_i32(count(goal.limits.len()));
    for limit in &goal.limits {
        packet.write_i32(*limit);
    }
    Packet::seal(packet)
}

/// How it stands with everybody being in at the same time.
///
/// # Errors
///
/// [`WriteError`] when it does not fit in a packet.
pub fn crowd(state: CrowdState, people: usize, goal: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CROWD);
    packet.write_i32(match state {
        CrowdState::Off => 0,
        CrowdState::Waiting => 1,
        CrowdState::There => 2,
        CrowdState::Rewarded => 3,
    });
    packet.write_i32(count(people));
    packet.write_i32(goal);
    Packet::seal(packet)
}

/// What somebody has won and not fetched yet.
///
/// # Errors
///
/// [`WriteError`] when it does not fit in a packet.
pub fn won(prizes: &[Won]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(WON);
    packet.write_i32(count(prizes.len()));
    for prize in prizes {
        packet.write_i32(prize.goal);
        packet.write_string(&prize.code)?;
        packet.write_i32(prize.rank);
        packet.write_string(&prize.reward)?;
        packet.write_bool(prize.is_badge);
        packet.write_string(&prize.name)?;
    }
    Packet::seal(packet)
}

/// Whether what somebody has chosen counts.
///
/// # Errors
///
/// [`WriteError`] when it does not fit in a packet.
pub fn chosen(counts: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CHOSEN);
    packet.write_bool(counts);
    Packet::seal(packet)
}
