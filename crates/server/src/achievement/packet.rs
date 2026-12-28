//! What clients are told of what is achieved.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Achievement, Achievements, Badge, Level, Progress, Worn, plain_name};
use crate::badge::packet::rarity;

const ALL: Header = Header::new(305);
const REACHED: Header = Header::new(806);
const WORN: Header = Header::new(1087);
const FURTHER: Header = Header::new(2107);
const LEVELS: Header = Header::new(2501);

/// Everything there is to achieve, and how far somebody is with it.
///
/// # Errors
///
/// [`WriteError`] when it is more than fits in a packet.
pub fn all(achievements: &Achievements, progress: &Progress) -> Result<Packet, WriteError> {
    let achievements = achievements.all();
    let mut packet = PacketWriter::with_capacity(ALL, 16 + achievements.len() * 96);
    packet.write_i32(count(achievements.len()));
    for achievement in &achievements {
        write(&mut packet, achievement, progress.with(&achievement.name))?;
    }
    // Which heading is open.
    packet.write_string("")?;
    packet.write_i32(count(achievements.len()));
    for achievement in &achievements {
        packet.write_i32(achievement.id);
        packet.write_i16(achievement.state);
    }
    Packet::seal(packet)
}

/// How far somebody is with one of them.
///
/// # Errors
///
/// [`WriteError`] when its name is too long to send.
pub fn further(achievement: &Achievement, progress: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(FURTHER, 96);
    write(&mut packet, achievement, progress)?;
    packet.write_i16(achievement.state);
    Packet::seal(packet)
}

/// Somebody has got to a level.
///
/// # Errors
///
/// [`WriteError`] when its name is too long to send.
pub fn reached(
    achievement: &Achievement,
    level: &Level,
    badge: &Badge,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(REACHED, 128);
    packet.write_i32(achievement.id);
    packet.write_i32(level.level);
    packet.write_i32(badge.id);
    packet.write_string(&achievement.badge(level.level))?;
    packet.write_i32(level.points);
    packet.write_i32(level.reward);
    packet.write_i32(level.currency.get());
    // More points, for telling others.
    packet.write_i32(0);
    packet.write_i32(achievement.id);
    // The badge it takes the place of.
    if level.level > 1 {
        packet.write_string(&achievement.badge(level.level.saturating_sub(1)))?;
    } else {
        packet.write_string("")?;
    }
    packet.write_string(&achievement.category)?;
    // Whether it comes up in a window.
    packet.write_bool(true);
    Packet::seal(packet)
}

/// How far one has to be for each level of everything, which is what the client writes on badges.
///
/// # Errors
///
/// [`WriteError`] when it is more than fits in a packet.
pub fn levels(achievements: &Achievements) -> Result<Packet, WriteError> {
    let achievements = achievements.all();
    let mut packet = PacketWriter::with_capacity(LEVELS, 4 + achievements.len() * 128);
    packet.write_i32(count(achievements.len()));
    for achievement in achievements {
        packet.write_string(plain_name(&achievement.name))?;
        packet.write_i32(count(achievement.levels.len()));
        for level in achievement.levels.values() {
            packet.write_i32(level.level);
            packet.write_i32(level.needed);
        }
    }
    Packet::seal(packet)
}

/// Which badges somebody wears.
///
/// # Errors
///
/// [`WriteError`] when the code of one is too long to send.
pub fn worn(user: i32, badges: &[Worn]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(WORN, 8 + badges.len() * 32);
    packet.write_i32(user);
    packet.write_i32(count(badges.len()));
    for badge in badges {
        packet.write_i32(badge.slot);
        packet.write_string(&badge.code)?;
        packet.write_i32(badge.owners);
        packet.write_i32(rarity(badge.owners));
    }
    Packet::seal(packet)
}

fn write(
    packet: &mut PacketWriter,
    achievement: &Achievement,
    progress: i32,
) -> Result<(), WriteError> {
    let is_at = achievement.level_at(progress);
    let next = achievement.level_after(is_at.map_or(0, |level| level.level));
    // Whoever has got to the last is shown that.
    let target = next.or(is_at);
    let level = target.map_or(1, |level| level.level);
    packet.write_i32(achievement.id);
    packet.write_i32(level);
    packet.write_string(&achievement.badge(level))?;
    packet.write_i32(is_at.map_or(0, |level| level.needed));
    packet.write_i32(target.map_or(0, |level| level.needed));
    packet.write_i32(next.map_or(0, |level| level.reward));
    packet.write_i32(next.map_or(0, |level| level.currency.get()));
    packet.write_i32(progress);
    packet.write_bool(achievement.is_done(progress));
    packet.write_string(&achievement.category)?;
    packet.write_string(&achievement.subcategory)?;
    packet.write_i32(count(achievement.levels.len()));
    packet.write_i32(achievement.display);
    Ok(())
}

fn count(number: usize) -> i32 {
    i32::try_from(number).unwrap_or(i32::MAX)
}
