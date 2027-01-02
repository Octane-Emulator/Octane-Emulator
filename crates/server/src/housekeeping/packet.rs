//! What the staff's own window is told.

use octane_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Bustle, Citizen, LogLine, Maintenance, Premises, Tallies};
use super::{hides_mail, masked_address, masked_mail, normal};
use crate::account::Rank;
use crate::room::Access;

const CITIZEN: Header = Header::new(9200);
/// What came of something, which may be a new password.
pub(crate) const RESULT: Header = Header::new(9201);
const ROOM: Header = Header::new(9202);
const ROOMS: Header = Header::new(9203);
const OVERVIEW: Header = Header::new(9204);
const LOG: Header = Header::new(9205);
const SHEET: Header = Header::new(9206);
const MAINTENANCE: Header = Header::new(9207);

/// How many of something there are.
fn count(packet: &mut PacketWriter, length: usize) {
    packet.write_i32(i32::try_from(length).unwrap_or(i32::MAX));
}

/// When something was, as far as the client can take that.
fn time(packet: &mut PacketWriter, at: i64) {
    packet.write_i32(i32::try_from(at).unwrap_or(i32::MAX));
}

/// What came of something, with what it was done to or why it was not.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn result(action: &str, done: Result<i32, &str>, says: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(RESULT);
    packet.write_string(action)?;
    packet.write_bool(done.is_ok());
    packet.write_i32(done.unwrap_or(0));
    packet.write_string(done.err().unwrap_or(says))?;
    Packet::seal(packet)
}

/// Who somebody is, if there is anybody.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn citizen(them: Option<(&Citizen, Option<&Rank>)>, now: i64) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CITIZEN);
    packet.write_bool(them.is_some());
    let Some((them, rank)) = them else {
        return Packet::seal(packet);
    };
    packet.write_i32(them.id);
    packet.write_string(&them.name)?;
    packet.write_string(&them.motto)?;
    packet.write_string(&them.figure)?;
    packet.write_i32(rank.map_or(0, |rank| rank.id));
    packet.write_string(rank.map_or("", |rank| &rank.name))?;
    packet.write_bool(them.is_here);
    time(&mut packet, them.last_here);
    for amount in them.money {
        packet.write_i32(amount);
    }
    if rank.is_some_and(hides_mail) {
        packet.write_string("")?;
    } else {
        packet.write_string(&masked_mail(&them.mail))?;
    }
    packet.write_string(&masked_address(&them.address))?;
    packet.write_bool(them.is_banned);
    packet.write_bool(them.muted_until > now);
    packet.write_bool(!them.may_trade || them.trade_locked_until > now);
    time(&mut packet, them.joined);
    packet.write_i32(them.achievement_score);
    packet.write_i32(them.friends);
    packet.write_i32(them.guilds);
    count(&mut packet, them.badges.len());
    for (slot, code) in &them.badges {
        packet.write_i32(*slot);
        packet.write_string(code)?;
    }
    Packet::seal(packet)
}

fn write_room(
    packet: &mut PacketWriter,
    premises: &Premises,
    bustle: Bustle,
) -> Result<(), WriteError> {
    let room = &premises.room;
    packet.write_i32(room.id);
    packet.write_string(&room.name)?;
    packet.write_string(&room.description)?;
    packet.write_i32(room.owner_id);
    packet.write_string(&room.owner_name)?;
    packet.write_i32(bustle.people);
    packet.write_i32(room.max_users);
    packet.write_bool(room.access != Access::Open);
    packet.write_bool(bustle.is_muted);
    packet.write_bool(room.is_public);
    time(packet, premises.made);
    Ok(())
}

/// What a room is, if there is one.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn room(premises: Option<(&Premises, Bustle)>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ROOM);
    packet.write_bool(premises.is_some());
    let Some((premises, bustle)) = premises else {
        return Packet::seal(packet);
    };
    write_room(&mut packet, premises, bustle)?;
    let room = &premises.room;
    packet.write_i32(room.category);
    packet.write_i32(room.trade_mode);
    packet.write_i32(room.access.number());
    let tags = room.tags.iter().map(|tag| normal(tag));
    let tags: Vec<&str> = tags.filter(|tag| !tag.is_empty()).collect();
    count(&mut packet, tags.len());
    for tag in tags {
        packet.write_string(tag)?;
    }
    Packet::seal(packet)
}

/// The rooms that were looked for.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn rooms(rooms: &[(Premises, Bustle)]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ROOMS);
    count(&mut packet, rooms.len());
    for (premises, bustle) in rooms {
        write_room(&mut packet, premises, *bustle)?;
    }
    Packet::seal(packet)
}

/// How the hotel is doing: how many people and rooms with people in them there are, how much of
/// everything, and for how many seconds it has been open.
///
/// # Errors
///
/// [`WriteError`] when the name of the software is too long.
pub fn overview(
    (people, open): (i32, i32),
    tallies: &Tallies,
    open_for: i32,
    software: &str,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(OVERVIEW);
    for number in [
        people,
        tallies.users,
        open,
        tallies.rooms,
        // The most there were today and ever. Nobody keeps that, so it is how many there are.
        people,
        people,
        tallies.tickets,
        tallies.bans,
        open_for,
    ] {
        packet.write_i32(number);
    }
    packet.write_string(software)?;
    Packet::seal(packet)
}

/// What was done from the window.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn log(lines: &[LogLine]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(LOG);
    count(&mut packet, lines.len());
    for line in lines {
        packet.write_i32(line.id);
        let deed = &line.deed;
        time(&mut packet, deed.at);
        packet.write_i32(deed.staff.0);
        packet.write_string(&deed.staff.1)?;
        packet.write_string(&deed.target)?;
        packet.write_i32(deed.id);
        packet.write_string(&deed.label)?;
        packet.write_string(&deed.action)?;
        packet.write_string(&deed.detail)?;
        packet.write_bool(line.is_done);
    }
    Packet::seal(packet)
}

/// A sheet, by its name and what it is of.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn sheet<C: AsRef<str>>(
    (name, target): (&str, i32),
    columns: &[C],
    rows: &[Vec<String>],
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SHEET);
    packet.write_string(name)?;
    packet.write_i32(target);
    packet.write_bool(true);
    packet.write_string("")?;
    count(&mut packet, columns.len());
    for column in columns {
        packet.write_string(column.as_ref())?;
    }
    count(&mut packet, rows.len());
    for row in rows {
        for index in 0..columns.len() {
            packet.write_string(row.get(index).map_or("", String::as_str))?;
        }
    }
    Packet::seal(packet)
}

/// There is no such sheet for them, and why.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn no_sheet((name, target): (&str, i32), why: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SHEET);
    packet.write_string(name)?;
    packet.write_i32(target);
    packet.write_bool(false);
    packet.write_string(why)?;
    packet.write_i32(0);
    packet.write_i32(0);
    Packet::seal(packet)
}

/// Whether the hotel is closed for maintenance, and when it will be, or 0.
///
/// # Errors
///
/// [`WriteError`] when what is said of it is too long to send.
pub fn maintenance(maintenance: &Maintenance, closes_at: i64) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(MAINTENANCE);
    packet.write_bool(maintenance.is_on);
    packet.write_i32(maintenance.lowest_rank);
    packet.write_string(&maintenance.message)?;
    time(&mut packet, closes_at);
    Packet::seal(packet)
}
