//! What a client is told of them.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::quiz::Quiz;
use super::{Discord, Look, Outcome, RoomWith, TakenBack, Value};

const CLAIMED: Header = Header::new(43);
const HAS_CLAIMED: Header = Header::new(266);
const WRONG: Header = Header::new(2772);
const DONATED: Header = Header::new(2920);
const QUESTIONS: Header = Header::new(2927);
const LOOKS: Header = Header::new(9360);
const VALUES: Header = Header::new(9400);
const DISCORD: Header = Header::new(9472);
const ROOMS: Header = Header::new(10_313);
const TAKEN_BACK: Header = Header::new(10_315);

/// How many there are, for a client.
fn count(length: usize) -> i32 {
    i32::try_from(length).unwrap_or(i32::MAX)
}

/// The looks somebody can begin with.
///
/// # Errors
///
/// [`WriteError`] when one is too long to send.
pub fn looks(looks: &[&Look]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(LOOKS);
    packet.write_i32(count(looks.len()));
    for look in looks {
        packet.write_string(if look.is_female { "F" } else { "M" })?;
        packet.write_string(&look.figure)?;
    }
    Packet::seal(packet)
}

/// What rarities are worth, in this currency.
///
/// # Errors
///
/// [`WriteError`] when there are too many.
pub fn values(values: &[Value], currency: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(VALUES);
    packet.write_i32(count(values.len()));
    for value in values {
        packet.write_i32(value.sprite);
        packet.write_i32(value.credits);
        packet.write_i32(value.points);
        packet.write_i32(currency);
    }
    Packet::seal(packet)
}

fn numbers(header: Header, quiz: Quiz, numbers: &[i32]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(header);
    packet.write_string(quiz.name())?;
    packet.write_i32(count(numbers.len()));
    for &number in numbers {
        packet.write_i32(number);
    }
    Packet::seal(packet)
}

/// The questions of a quiz. There are none for whoever has to wait.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn questions(quiz: Quiz, questions: &[i32]) -> Result<Packet, WriteError> {
    numbers(QUESTIONS, quiz, questions)
}

/// Which questions of a quiz somebody has answered wrong.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn wrong(quiz: Quiz, questions: &[i32]) -> Result<Packet, WriteError> {
    numbers(WRONG, quiz, questions)
}

/// What somebody lets Discord know.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn discord(discord: &Discord) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(DISCORD);
    packet.write_i32(discord.version);
    packet.write_bool(discord.shows_user);
    packet.write_bool(discord.shares_activity);
    packet.write_bool(discord.hides_in_hidden_rooms);
    packet.write_bool(discord.lets_join);
    Packet::seal(packet)
}

/// Whether somebody has had something that is had for nothing.
///
/// # Errors
///
/// None that can happen: its name is short.
pub fn has_claimed(claim: &str, is_had: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(HAS_CLAIMED);
    packet.write_string(claim)?;
    packet.write_bool(is_had);
    Packet::seal(packet)
}

/// What came of asking for it.
///
/// # Errors
///
/// None that can happen: its name is short.
pub fn claimed(claim: &str, outcome: Outcome) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CLAIMED);
    packet.write_string(claim)?;
    packet.write_i32(outcome.number());
    Packet::seal(packet)
}

/// What came of somebody giving something to themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Donated {
    /// They have it.
    Done = 0,
    /// They may not.
    Forbidden = 1,
    /// It cannot be.
    Failed = 2,
}

/// The same, for a client.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn donated(what: Donated) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(DONATED);
    packet.write_i32(what as i32);
    Packet::seal(packet)
}

/// The rooms somebody's furniture is in.
///
/// # Errors
///
/// [`WriteError`] when they are called too much to send.
pub fn rooms(rooms: &[RoomWith]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ROOMS);
    packet.write_i32(count(rooms.len()));
    for room in rooms {
        packet.write_i32(room.room);
        packet.write_string(&room.name)?;
        packet.write_string(&room.owner)?;
        packet.write_i32(room.count);
    }
    Packet::seal(packet)
}

/// What came of taking everything back from one of them.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn taken_back(room: i32, what: TakenBack) -> Result<Packet, WriteError> {
    let (code, much) = match what {
        TakenBack::Done(much) => (0, much),
        TakenBack::Off => (1, 0),
        TakenBack::Nothing => (2, 0),
    };
    let mut packet = PacketWriter::new(TAKEN_BACK);
    packet.write_i32(room);
    packet.write_i32(code);
    packet.write_i32(much);
    Packet::seal(packet)
}
