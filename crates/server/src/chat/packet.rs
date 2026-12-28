//! What a client is told of its own user's chat. What is said in a room is the room's to tell.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

const IGNORED: Header = Header::new(126);
const SILENCED: Header = Header::new(566);
const MUTED: Header = Header::new(826);
const BANNED_WORDS: Header = Header::new(2937);
const WORD_MASKED: Header = Header::new(3333);
const MASKED_WORDS: Header = Header::new(3883);

/// Whom they ignore.
///
/// # Errors
///
/// [`WriteError`] when there are too many of them to send.
pub fn ignored(users: &[i32]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(IGNORED, 4 + users.len() * 4);
    packet.write_i32(i32::try_from(users.len()).unwrap_or(i32::MAX));
    for &user in users {
        packet.write_i32(user);
    }
    Packet::seal(packet)
}

/// Has the client take no more lines for so many seconds, and count them down.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn silenced(seconds: i32) -> Result<Packet, WriteError> {
    count_down(SILENCED, seconds)
}

/// How many more seconds they are muted for, for the client to say so.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn muted(seconds: i32) -> Result<Packet, WriteError> {
    count_down(MUTED, seconds)
}

/// What nobody says in a room.
///
/// # Errors
///
/// [`WriteError`] when a word is too long to send.
pub fn banned_words(words: &[String]) -> Result<Packet, WriteError> {
    list(BANNED_WORDS, words)
}

/// What somebody does not want to read.
///
/// # Errors
///
/// [`WriteError`] when a word is too long to send.
pub fn masked_words(words: &[String]) -> Result<Packet, WriteError> {
    list(MASKED_WORDS, words)
}

fn list(header: Header, words: &[String]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(header);
    packet.write_i32(i32::try_from(words.len()).unwrap_or(i32::MAX));
    for word in words {
        packet.write_string(word)?;
    }
    Packet::seal(packet)
}

/// What has become of a word that somebody does not want to read, or no longer minds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing: it is no word, or they had it already, or not.
    Nothing,
    /// It is one of those they do not want to read.
    Added,
    /// It is not one of them any more.
    Taken,
}

/// Says what has become of a word.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn word_masked(outcome: Outcome, word: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(WORD_MASKED);
    packet.write_i32(match outcome {
        Outcome::Nothing => 0,
        Outcome::Added => 1,
        Outcome::Taken => 3,
    });
    packet.write_string(word)?;
    Packet::seal(packet)
}

fn count_down(header: Header, seconds: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(header, 4);
    packet.write_i32(seconds);
    Packet::seal(packet)
}
