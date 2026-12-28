//! What clients are told of quests.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::Shown;

const TRACKED: Header = Header::new(230);
const COMPLETED: Header = Header::new(949);
const SEASONAL: Header = Header::new(1122);
const OF_TODAY: Header = Header::new(1878);
const STOPPED: Header = Header::new(3027);
const LIST: Header = Header::new(3625);

/// The one somebody is on.
///
/// # Errors
///
/// [`WriteError`] when a name of it is too long to send.
pub fn tracked(quest: &Shown<'_>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(TRACKED, 128);
    write(&mut packet, quest)?;
    Packet::seal(packet)
}

/// Somebody has completed one, which their client makes something of.
///
/// # Errors
///
/// [`WriteError`] when a name of it is too long to send.
pub fn completed(quest: &Shown<'_>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(COMPLETED, 128);
    write(&mut packet, quest)?;
    packet.write_bool(true);
    Packet::seal(packet)
}

/// Somebody is no longer on one, be it because its time is over or because they do not want to be.
///
/// # Errors
///
/// [`WriteError`] when a name of it is too long to send.
pub fn stopped(quest: &Shown<'_>, is_over: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(STOPPED, 128);
    packet.write_bool(is_over);
    write(&mut packet, quest)?;
    Packet::seal(packet)
}

/// What there is of each campaign, and whether the window with them opens.
///
/// # Errors
///
/// [`WriteError`] when it is more than fits in a packet.
pub fn list(quests: &[Shown<'_>], opens: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(LIST, 16 + quests.len() * 128);
    write_all(&mut packet, quests)?;
    packet.write_bool(opens);
    Packet::seal(packet)
}

/// The same of the campaigns of a season.
///
/// # Errors
///
/// [`WriteError`] when it is more than fits in a packet.
pub fn seasonal(quests: &[Shown<'_>]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(SEASONAL, 16 + quests.len() * 128);
    write_all(&mut packet, quests)?;
    Packet::seal(packet)
}

/// One of the day, if there is one left, and how many there are of the easy and the hard ones.
///
/// # Errors
///
/// [`WriteError`] when a name of it is too long to send.
pub fn of_today(quest: Option<&Shown<'_>>, left: [usize; 2]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(OF_TODAY, 128);
    packet.write_bool(quest.is_some());
    if let Some(quest) = quest {
        write(&mut packet, quest)?;
        for left in left {
            packet.write_i32(count(left));
        }
    }
    Packet::seal(packet)
}

fn write_all(packet: &mut PacketWriter, quests: &[Shown<'_>]) -> Result<(), WriteError> {
    packet.write_i32(count(quests.len()));
    for quest in quests {
        write(packet, quest)?;
    }
    Ok(())
}

fn write(packet: &mut PacketWriter, shown: &Shown<'_>) -> Result<(), WriteError> {
    packet.write_string(shown.campaign)?;
    packet.write_i32(count(shown.completed));
    packet.write_i32(count(shown.count));
    let Some((quest, how)) = shown.quest else {
        // The campaign is completed.
        packet.write_i32(0);
        packet.write_i32(0);
        packet.write_bool(false);
        packet.write_string("")?;
        packet.write_string("")?;
        packet.write_i32(0);
        packet.write_string("")?;
        packet.write_i32(0);
        packet.write_i32(0);
        packet.write_i32(shown.order);
        packet.write_string("")?;
        packet.write_string("")?;
        packet.write_bool(false);
        packet.write_bool(false);
        return Ok(());
    };
    let is_done = how.is_completed();
    packet.write_i32(quest.currency.get());
    packet.write_i32(quest.id);
    packet.write_bool(how.is_accepted && !is_done);
    packet.write_string(quest.kind())?;
    packet.write_string(&quest.image)?;
    packet.write_i32(quest.reward);
    packet.write_string(&quest.code)?;
    packet.write_i32(if is_done {
        quest.needed
    } else {
        how.progress.min(quest.needed)
    });
    packet.write_i32(quest.needed);
    packet.write_i32(shown.order);
    packet.write_string(&quest.page)?;
    packet.write_string(&quest.chain)?;
    packet.write_bool(quest.is_easy);
    packet.write_bool(quest.is_seasonal());
    if quest.is_seasonal() {
        packet.write_i32(i32::try_from(shown.left).unwrap_or(i32::MAX));
    }
    Ok(())
}

fn count(number: usize) -> i32 {
    i32::try_from(number).unwrap_or(i32::MAX)
}
