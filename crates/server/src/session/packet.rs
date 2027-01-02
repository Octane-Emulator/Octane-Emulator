//! Getting in and out of the hotel.

use crate::house::Customs;
use crate::mention::Words;
use octane_protocol::{Header, Packet, PacketWriter, WriteError};

use crate::account::Ban;

const ECHO: Header = Header::new(10);
const AVAILABILITY: Header = Header::new(2033);
/// It has a token in it, to come back with.
pub(crate) const LOGGED_IN: Header = Header::new(2491);
const FIRST_OF_THE_DAY: Header = Header::new(793);
const NOTICES: Header = Header::new(3284);
const CUSTOMS: Header = Header::new(9477);
const PING: Header = Header::new(3928);
const DISCONNECTED: Header = Header::new(4000);
const BANNED: Header = Header::new(9471);

/// Why somebody is shown out of the hotel. The client says so, and does not try to come back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dismissal {
    /// Staff have shown them out.
    LoggedOut,
    /// They have just been banned.
    Banned,
    /// The hotel is closed for maintenance.
    Maintenance,
    /// The same user came in somewhere else.
    LoggedInElsewhere,
}

impl Dismissal {
    const fn number(self) -> i32 {
        match self {
            Self::LoggedOut => 0,
            Self::Banned => 1,
            Self::Maintenance => -2,
            Self::LoggedInElsewhere => 2,
        }
    }
}

/// Somebody is in.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn logged_in(goes_on_in: Option<i32>, token: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(LOGGED_IN);
    // Whether an earlier session goes on, the room it was in, and a token to take this one up with.
    packet.write_bool(goes_on_in.is_some());
    packet.write_i32(goes_on_in.unwrap_or_default().max(0));
    packet.write_string(token)?;
    Packet::seal(packet)
}

/// The hotel is open.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn availability() -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(AVAILABILITY);
    packet.write_bool(true);
    // It is not closing, and this is a real user.
    packet.write_bool(false);
    packet.write_bool(true);
    Packet::seal(packet)
}

/// Whether it is the first time today that somebody comes in, which quests of the day go by.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn first_of_the_day(last_here: i64, now: i64) -> Result<Packet, WriteError> {
    let day = |at: i64| at.div_euclid(86_400);
    let mut packet = PacketWriter::new(FIRST_OF_THE_DAY);
    packet.write_bool(last_here <= 0 || day(now) > day(last_here));
    Packet::seal(packet)
}

/// Whether the client shows its little notices.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn notices(are_shown: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(NOTICES);
    packet.write_bool(are_shown);
    Packet::seal(packet)
}

/// How things are here: how long texts may be, where photos are, and what words name more than one.
///
/// # Errors
///
/// [`WriteError`] when it does not fit in a packet.
pub fn customs(customs: &Customs, words: &Words) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CUSTOMS);
    // Which version of this it is.
    packet.write_i32(1);
    packet.write_string(&customs.photos)?;
    for length in [customs.line, customs.motto, customs.bot, customs.pet] {
        packet.write_i32(length);
    }
    for words in [&words.everybody, &words.friends, &words.room] {
        packet.write_string(&words.join(","))?;
    }
    Packet::seal(packet)
}

/// Asks the client whether it is still there.
///
/// # Errors
///
/// None that can happen: the packet has no body.
pub fn ping() -> Result<Packet, WriteError> {
    Packet::seal(PacketWriter::with_capacity(PING, 0))
}

/// Gives a client its number back.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn echo(number: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ECHO);
    packet.write_i32(number);
    Packet::seal(packet)
}

/// Tells somebody why they are shown out.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn dismissed(why: Dismissal) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(DISCONNECTED);
    packet.write_i32(why.number());
    Packet::seal(packet)
}

/// Tells somebody that they are banned, and for how long.
///
/// # Errors
///
/// [`WriteError`] when the reason is too long to send.
pub fn banned(user: i32, ban: &Ban, now: i64) -> Result<Packet, WriteError> {
    let left = i32::try_from(ban.until.saturating_sub(now)).unwrap_or(i32::MAX);

    let mut packet = PacketWriter::new(BANNED);
    // The user, as far as two bytes hold them. The client does nothing with it.
    let [.., high, low] = user.to_be_bytes();
    packet.write_u16(u16::from_be_bytes([high, low]));
    packet.write_string(&ban.reason)?;
    packet.write_i32(left.max(-1));
    packet.write_string("")?;
    Packet::seal(packet)
}
