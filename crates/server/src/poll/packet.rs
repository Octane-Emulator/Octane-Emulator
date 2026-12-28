//! What clients are told of polls.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Poll, Question};

const OFFER: Header = Header::new(3785);
const CONTENTS: Header = Header::new(2997);
const REFUSED: Header = Header::new(662);
/// What somebody is told who has earned something, or not again.
const EARNED: Header = Header::new(178);

/// Asks somebody whether they want to take part.
///
/// # Errors
///
/// [`WriteError`] when its title is too long.
pub fn offer(poll: &Poll) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(OFFER);
    packet.write_i32(poll.id);
    packet.write_string("")?;
    packet.write_string(&poll.title)?;
    packet.write_string("")?;
    Packet::seal(packet)
}

fn count(packet: &mut PacketWriter, of: usize) {
    packet.write_i32(i32::try_from(of).unwrap_or(i32::MAX));
}

/// Clients count choices from 1, and the hotel from 0.
const fn counted(choice: i32) -> i32 {
    choice.wrapping_add(1)
}

fn write_question(
    packet: &mut PacketWriter,
    question: &Question,
    least: i32,
) -> Result<(), WriteError> {
    packet.write_i32(question.id);
    packet.write_i32(question.place);
    packet.write_i32(question.kind);
    packet.write_string(&question.text)?;
    packet.write_i32(least);
    packet.write_i32(0);
    count(packet, question.choices.len());
    for (at, (name, text)) in (1..).zip(&question.choices) {
        packet.write_string(name)?;
        packet.write_string(text)?;
        packet.write_i32(at);
    }
    Ok(())
}

/// Everything that is asked.
///
/// # Errors
///
/// [`WriteError`] when a text in it is too long.
pub fn contents(poll: &Poll) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CONTENTS);
    packet.write_i32(poll.id);
    packet.write_string(&poll.title)?;
    packet.write_string(&poll.thanks)?;
    count(&mut packet, poll.questions.len());
    for main in &poll.questions {
        write_question(&mut packet, &main.question, main.question.least)?;
        count(&mut packet, main.follow_ups.len());
        for question in &main.follow_ups {
            write_question(&mut packet, question, counted(question.least))?;
        }
    }
    packet.write_bool(true);
    Packet::seal(packet)
}

/// There is no such poll here.
///
/// # Errors
///
/// None in practice.
pub fn refused() -> Result<Packet, WriteError> {
    Packet::seal(PacketWriter::new(REFUSED))
}

/// Somebody has earned a badge, or had it already.
///
/// # Errors
///
/// None in practice.
pub fn earned(is_new: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(EARNED);
    packet.write_i32(if is_new { 7 } else { 1 });
    Packet::seal(packet)
}
