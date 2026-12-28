//! What a client is told of guides and guardians.

use std::fmt::Write as _;

use jiff::Timestamp;
use jiff::tz::TimeZone;
use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{News, Pending, Refusal, Resolution, Vote};

const CASE: Header = Header::new(143);
const DETACHED: Header = Header::new(138);
const INVITED: Header = Header::new(219);
const DISMISSED: Header = Header::new(30);
const REFUSED: Header = Header::new(673);
const CALLED: Header = Header::new(735);
const SAID: Header = Header::new(841);
const TYPES: Header = Header::new(1016);
const ENDED: Header = Header::new(1456);
const DUTY: Header = Header::new(1548);
const OFFERED: Header = Header::new(1591);
const VOTES: Header = Header::new(1829);
const ROOM: Header = Header::new(1847);
const DECIDED: Header = Header::new(2674);
const BEGUN: Header = Header::new(3209);
const VERDICT: Header = Header::new(3276);
const REPORTED: Header = Header::new(3285);
const MAY_REPORT: Header = Header::new(3463);

/// A report of a bully that waits for guardians, among all somebody can wait for.
const BULLYING: i32 = 3;

/// What comes of a report right away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Receipt {
    /// Guardians look at it.
    Taken = 0,
    /// Nobody has said anything that could be looked at.
    NoChat = 2,
    /// They already do, because of somebody else.
    Known = 3,
}

fn number(header: Header, number: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(header);
    packet.write_i32(number);
    Packet::seal(packet)
}

fn count(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}

fn write_votes(packet: &mut PacketWriter, votes: &[Vote]) {
    packet.write_i32(count(votes.len()));
    for vote in votes {
        packet.write_i32(vote.number());
    }
}

/// When it was, the way only this window writes it.
fn since(at: i64, timezone: &str) -> String {
    let timezone = TimeZone::get(timezone).unwrap_or(TimeZone::UTC);
    let at = Timestamp::from_millisecond(at)
        .unwrap_or_default()
        .to_zoned_datetime(timezone);
    format!(
        "{} {} {} {} {} {};\r",
        at.year(),
        at.month(),
        at.day(),
        at.hour(),
        at.minute(),
        at.second()
    )
}

/// What somebody hears. `people` are the names and looks of a newcomer and their guide, and `timezone` is that of the
/// hotel's clocks.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn news<K>(
    news: &News<K>,
    people: [(&str, &str); 2],
    timezone: &str,
) -> Result<Packet, WriteError> {
    let packet = match news {
        News::Duty {
            is_on,
            guides,
            guardians,
        } => {
            let mut packet = PacketWriter::new(DUTY);
            packet.write_bool(*is_on);
            for number in [0, count(*guides), count(*guardians)] {
                packet.write_i32(number);
            }
            packet
        }
        News::Offered {
            is_guide,
            kind,
            text,
            wait,
        } => {
            let mut packet = PacketWriter::new(OFFERED);
            packet.write_bool(*is_guide);
            packet.write_i32(*kind);
            packet.write_string(text)?;
            packet.write_i32(*wait);
            packet
        }
        News::Begun { newcomer, guide } => {
            let mut packet = PacketWriter::new(BEGUN);
            for (who, (name, figure)) in [newcomer, guide].into_iter().zip(people) {
                packet.write_i32(who.user);
                packet.write_string(name)?;
                packet.write_string(figure)?;
            }
            packet
        }
        News::Said(user, text) => {
            let mut packet = PacketWriter::new(SAID);
            packet.write_string(text)?;
            packet.write_i32(*user);
            packet
        }
        News::Types(is_typing) => {
            let mut packet = PacketWriter::new(TYPES);
            packet.write_bool(*is_typing);
            packet
        }
        News::Ended(is_well) => return number(ENDED, i32::from(*is_well)),
        News::Detached => PacketWriter::new(DETACHED),
        News::Refused(why) => return refused(*why),
        News::Called(wait) => return number(CALLED, *wait),
        News::Case(left, at, lines) => {
            let mut text = since(*at, timezone);
            for (who, line) in lines {
                // Writing to a string never fails.
                let _ = write!(text, "unused;{who};{line}\r");
            }
            let mut packet = PacketWriter::new(CASE);
            packet.write_i32(*left);
            packet.write_string(&text)?;
            packet
        }
        News::Votes(votes) => {
            let mut packet = PacketWriter::new(VOTES);
            write_votes(&mut packet, votes);
            packet
        }
        News::Verdict(verdict, own, votes) => {
            let mut packet = PacketWriter::new(VERDICT);
            packet.write_i32(verdict.verdict());
            packet.write_i32(own.verdict());
            write_votes(&mut packet, votes);
            packet
        }
        News::Dismissed => PacketWriter::new(DISMISSED),
        News::Decided(resolution) => return decided(*resolution),
    };
    Packet::seal(packet)
}

fn refused(why: Refusal) -> Result<Packet, WriteError> {
    number(REFUSED, why as i32)
}

fn decided(resolution: Resolution) -> Result<Packet, WriteError> {
    number(DECIDED, resolution as i32)
}

/// What comes of a report of a bully.
///
/// # Errors
///
/// None that can happen: this packet and [`room_of`] are a few bytes long.
pub fn reported(receipt: Receipt) -> Result<Packet, WriteError> {
    number(REPORTED, receipt as i32)
}

/// In which room a newcomer is, or 0.
///
/// # Errors
///
/// See [`reported`].
pub fn room_of(room: i32) -> Result<Packet, WriteError> {
    number(ROOM, room)
}

/// A guide asks somebody to come to a room.
///
/// # Errors
///
/// [`WriteError`] when the name is too long to send.
pub fn invited(room: i32, name: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(INVITED);
    packet.write_i32(room);
    packet.write_string(name)?;
    Packet::seal(packet)
}

/// Why somebody cannot report a bully: what they have reported is not decided yet, or it is too soon.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn may_not_report(pending: Option<&Pending>) -> Result<Packet, WriteError> {
    let Some(pending) = pending else {
        return number(MAY_REPORT, 3);
    };
    let mut packet = PacketWriter::new(MAY_REPORT);
    for number in [1, BULLYING, pending.age] {
        packet.write_i32(number);
    }
    packet.write_bool(false);
    for text in [&pending.name, &pending.figure, &pending.room] {
        packet.write_string(text)?;
    }
    Packet::seal(packet)
}
