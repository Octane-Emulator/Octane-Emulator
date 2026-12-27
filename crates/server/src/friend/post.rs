//! What a client is told of what friends write.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::count;
use super::letter::{Conversation, Letter, Page, Read, Undelivered, Unsent};

const NOT_INVITED: Header = Header::new(462);
const WRITTEN: Header = Header::new(1587);
const UNDELIVERED: Header = Header::new(3359);
const INVITED: Header = Header::new(3870);
const HAS_READ: Header = Header::new(4086);
const TYPES: Header = Header::new(4088);
const CONVERSATIONS: Header = Header::new(4900);
const PAGE: Header = Header::new(4901);
const NOTED: Header = Header::new(4902);
const UNSENT: Header = Header::new(4903);
const LETTER: Header = Header::new(4904);
const READ_UP_TO: Header = Header::new(4905);

/// How something comes to somebody.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    /// As it is written.
    Now,
    /// So many seconds after, as they were away.
    Late(i64),
}

/// Somebody has written this.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn written(from: i32, text: &str, delivery: Delivery) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(WRITTEN);
    packet.write_i32(from);
    packet.write_string(text)?;
    match delivery {
        Delivery::Now => packet.write_i32(0),
        Delivery::Late(seconds) => {
            packet.write_i32(second(seconds));
            packet.write_string("offline")?;
        }
    }
    Packet::seal(packet)
}

/// What was written to this friend waits for them.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn kept_for(friend: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(WRITTEN);
    packet.write_i32(friend);
    packet.write_string("")?;
    packet.write_i32(0);
    packet.write_string("offline-sent")?;
    Packet::seal(packet)
}

/// What was written to this friend does not reach them.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn undelivered(why: Undelivered, friend: i32, text: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(UNDELIVERED);
    packet.write_i32(why as i32);
    packet.write_i32(friend);
    packet.write_string(text)?;
    Packet::seal(packet)
}

/// A friend asks somebody to come to where they are.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn invited(by: i32, text: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(INVITED);
    packet.write_i32(by);
    packet.write_string(text)?;
    Packet::seal(packet)
}

/// These friends were not there to be asked, or do not want to be.
///
/// # Errors
///
/// None that can happen: there are not that many at once.
pub fn not_invited(friends: &[i32]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(NOT_INVITED);
    packet.write_i32(0);
    packet.write_i32(count(friends.len()));
    for &friend in friends {
        packet.write_i32(friend);
    }
    Packet::seal(packet)
}

/// A friend has read all that was written to them.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn has_read(friend: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(HAS_READ);
    packet.write_i32(friend);
    Packet::seal(packet)
}

/// A friend is writing something, or no longer is.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn types(friend: i32, does: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(TYPES);
    packet.write_i32(friend);
    packet.write_bool(does);
    Packet::seal(packet)
}

/// The conversations somebody is in.
///
/// # Errors
///
/// [`WriteError`] when there are more than fit in a packet.
pub fn conversations(conversations: &[Conversation]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CONVERSATIONS);
    packet.write_i32(count(conversations.len()));
    for conversation in conversations {
        packet.write_i32(conversation.id);
        packet.write_i32(i32::from(conversation.is_group));
        packet.write_i32(conversation.with);
        packet.write_string(&conversation.name)?;
        packet.write_i32(conversation.last);
        packet.write_i32(conversation.unread);
        packet.write_i32(second(conversation.at));
    }
    Packet::seal(packet)
}

/// Some of what was written in a conversation.
///
/// # Errors
///
/// [`WriteError`] when it is more than fits in a packet.
pub fn page(conversation: i32, page: &Page) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PAGE);
    packet.write_i32(conversation);
    packet.write_bool(page.has_more);
    packet.write_i32(count(page.letters.len()));
    for letter in &page.letters {
        write_letter(&mut packet, letter)?;
    }
    Packet::seal(packet)
}

/// What somebody has sent is written down. The client has given it a number to know it by.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn noted(number: i32, letter: &Letter) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(NOTED);
    packet.write_i32(number);
    packet.write_i32(letter.conversation);
    packet.write_i32(letter.id);
    packet.write_i32(second(letter.at));
    packet.write_i32(0);
    packet.write_string("")?;
    packet.write_string("")?;
    Packet::seal(packet)
}

/// What somebody has written to a friend is read there with other words in it.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn worded(friend: i32, typed: &str, shown: &str, now: i64) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(NOTED);
    for _ in 0..3 {
        packet.write_i32(0);
    }
    packet.write_i32(second(now));
    packet.write_i32(friend);
    packet.write_string(typed)?;
    packet.write_string(shown)?;
    Packet::seal(packet)
}

/// What somebody has sent, by the number of their client, is not.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn unsent(number: i32, why: Unsent) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(UNSENT);
    packet.write_i32(number);
    packet.write_i32(why as i32);
    Packet::seal(packet)
}

/// Something is written in a conversation.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn letter(letter: &Letter) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(LETTER);
    packet.write_i32(letter.conversation);
    write_letter(&mut packet, letter)?;
    Packet::seal(packet)
}

/// Somebody has read a conversation up to here.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn read_up_to(reader: i32, read: &Read) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(READ_UP_TO);
    packet.write_i32(read.conversation);
    packet.write_i32(reader);
    packet.write_i32(read.letter);
    Packet::seal(packet)
}

fn write_letter(packet: &mut PacketWriter, letter: &Letter) -> Result<(), WriteError> {
    packet.write_i32(letter.id);
    packet.write_i32(letter.from);
    packet.write_i32(letter.kind);
    packet.write_string(&letter.text)?;
    packet.write_string(&letter.extra)?;
    packet.write_i32(second(letter.at));
    Ok(())
}

/// A moment, or how long ago one was, as far as the client can count.
fn second(at: i64) -> i32 {
    i32::try_from(at).unwrap_or(i32::MAX)
}
