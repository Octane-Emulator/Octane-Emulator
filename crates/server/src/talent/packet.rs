//! What clients are told of talents.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Level, Talents, Track};
use crate::achievement::Progress;

const REACHED: Header = Header::new(638);
const STANDING: Header = Header::new(1203);
const FREE_CLUB: Header = Header::new(2764);
const TRACK: Header = Header::new(3406);

/// What time in the club is called among furniture.
const CLUB: &str = "HABBO_CLUB";

/// A track: each level, how far somebody is with its tasks who is at this one, and what they get for it.
///
/// # Errors
///
/// [`WriteError`] when it is more than fits in a packet.
pub fn track(
    talents: &Talents,
    track: Track,
    at: i32,
    progress: &Progress,
) -> Result<Packet, WriteError> {
    let levels = talents.of(track);
    let mut packet = PacketWriter::with_capacity(TRACK, 32 + levels.len() * 256);
    packet.write_string(track.name())?;
    packet.write_i32(count(levels.len()));
    for level in levels {
        // Whether it is still shut, being worked at or behind them.
        let state = if at.saturating_add(1) == level.level {
            1
        } else if at >= level.level {
            2
        } else {
            0
        };
        packet.write_i32(level.level);
        packet.write_i32(state);
        packet.write_i32(count(level.tasks.len()));
        for task in &level.tasks {
            packet.write_i32(task.achievement.id);
            packet.write_i32(task.level);
            packet.write_string(&task.achievement.badge(task.level))?;
            packet.write_i32(match state {
                0 => 0,
                _ if task.is_done(progress) => 2,
                _ => 1,
            });
            packet.write_i32(progress.with(&task.achievement.name));
            packet.write_i32(task.needed().unwrap_or(0));
        }
        if level.perks.is_empty() {
            packet.write_i32(-1);
        } else {
            write_perks(&mut packet, level)?;
        }
        if level.furniture.is_empty() && level.club_days <= 0 {
            packet.write_i32(-1);
        } else {
            write_things(&mut packet, level)?;
        }
    }
    Packet::seal(packet)
}

/// Somebody has got to a level.
///
/// # Errors
///
/// [`WriteError`] when it is more than fits in a packet.
pub fn reached(track: Track, level: &Level) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(REACHED, 128);
    packet.write_string(track.name())?;
    packet.write_i32(level.level);
    write_perks(&mut packet, level)?;
    write_things(&mut packet, level)?;
    Packet::seal(packet)
}

/// At which level of a track somebody is, and which is the highest.
///
/// # Errors
///
/// [`WriteError`] is never given, as all of it fits.
pub fn standing(track: Track, at: i32, highest: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(STANDING);
    packet.write_string(track.name())?;
    packet.write_i32(at);
    packet.write_i32(highest);
    Packet::seal(packet)
}

/// Somebody is in the club for a while, for being a citizen.
///
/// # Errors
///
/// [`WriteError`] is never given, as there is nothing in it.
pub fn free_club() -> Result<Packet, WriteError> {
    Packet::seal(PacketWriter::new(FREE_CLUB))
}

fn write_perks(packet: &mut PacketWriter, level: &Level) -> Result<(), WriteError> {
    packet.write_i32(count(level.perks.len()));
    for perk in &level.perks {
        packet.write_string(perk)?;
    }
    Ok(())
}

/// The furniture and the days in the club.
fn write_things(packet: &mut PacketWriter, level: &Level) -> Result<(), WriteError> {
    let club = (level.club_days > 0).then_some((CLUB, level.club_days));
    let furniture = level.furniture.iter();
    let furniture = furniture.map(|(_, name)| (name.as_str(), 0));
    packet.write_i32(count(level.furniture.len() + club.iter().len()));
    for (name, days) in furniture.chain(club) {
        packet.write_string(name)?;
        packet.write_i32(days);
    }
    Ok(())
}

fn count(length: usize) -> i32 {
    i32::try_from(length).unwrap_or(i32::MAX)
}
