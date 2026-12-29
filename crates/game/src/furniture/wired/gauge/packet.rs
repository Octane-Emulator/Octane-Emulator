//! What clients are told of gauges.

use std::sync::Arc;

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Face, Notes};
use crate::furniture::ItemId;
use crate::furniture::wired::variable::{Holder, Variable};

const FACES: Header = Header::new(9473);
const FACES_GONE: Header = Header::new(9474);
const READINGS: Header = Header::new(9475);
const READINGS_GONE: Header = Header::new(9476);

fn length(length: usize) -> i32 {
    i32::try_from(length).unwrap_or(i32::MAX)
}

/// A number in two halves.
fn write_long(packet: &mut PacketWriter, number: i64) {
    packet.write_raw(&number.to_be_bytes());
}

fn write_notes(packet: &mut PacketWriter, notes: &Notes) -> Result<(), WriteError> {
    packet.write_i32(length(notes.len()));
    for (what, word) in notes {
        packet.write_string(what)?;
        packet.write_string(word)?;
    }
    Ok(())
}

/// What tells one thing a client is shown from all others: the extra that has it shown, the variable, and what has that.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Shown {
    /// The extra.
    pub(crate) gauge: ItemId,
    /// The box that makes the variable.
    pub(crate) variable: ItemId,
    /// Whether it is about people, and not about furniture.
    pub(crate) is_of_people: bool,
    /// The number of whoever has it as they walk about in the room, or that of the piece.
    pub(crate) of: i32,
}

impl Shown {
    fn name(&self) -> String {
        let holder = if self.is_of_people {
            Holder::User
        } else {
            Holder::Furni
        };
        let variable = Variable::Made(self.variable).on_the_wire(holder);
        format!("{}|{variable}", self.gauge)
    }
}

/// What a gauge says of one of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Reading {
    pub(crate) number: i64,
    /// What it goes from and to, if that is not what the gauge says of all.
    pub(crate) bounds: Option<(i64, i64)>,
    pub(crate) notes: Notes,
}

/// What some gauges look like. Nothing is shown by one the client has not been told of.
///
/// # Errors
///
/// Never, in practice: all words are short.
pub(crate) fn faces<'a>(
    faces: impl ExactSizeIterator<Item = &'a Face>,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(FACES);
    packet.write_i32(length(faces.len()));
    for face in faces {
        packet.write_i32(face.id.shown());
        packet.write_bool(face.is_of_people);
        packet.write_i32(face.showing.number());
        packet.write_i32(face.moments);
        packet.write_bool(face.is_pointed_at);
        packet.write_i32(face.time);
        packet.write_i32(face.kind.number());
        packet.write_i32(face.looks.style);
        packet.write_i32(face.looks.color);
        packet.write_i32(face.looks.width);
        packet.write_i32(face.looks.painter);
        write_long(&mut packet, face.bounds.0);
        write_long(&mut packet, face.bounds.1);
        write_notes(&mut packet, &face.notes)?;
    }
    Packet::seal(packet)
}

/// Some gauges are gone, and all that was shown by them.
///
/// # Errors
///
/// Never, in practice: they are some numbers.
pub(crate) fn faces_gone(gone: &[ItemId]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(FACES_GONE);
    packet.write_i32(length(gone.len()));
    for id in gone {
        packet.write_i32(id.shown());
    }
    Packet::seal(packet)
}

/// What somebody is shown from now on, each with whether it is new to them and not just another number. `is_anew` says
/// that nothing they have been shown before counts any more.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send at once.
pub(crate) fn readings(
    is_anew: bool,
    readings: &[(Shown, Arc<Reading>, bool)],
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(READINGS);
    packet.write_bool(is_anew);
    packet.write_i32(length(readings.len()));
    for (shown, reading, is_new) in readings {
        packet.write_string(&shown.name())?;
        packet.write_bool(*is_new);
        packet.write_bool(shown.is_of_people);
        packet.write_i32(shown.of);
        write_long(&mut packet, reading.number);
        packet.write_bool(reading.bounds.is_some());
        if let Some((least, most)) = reading.bounds {
            write_long(&mut packet, least);
            write_long(&mut packet, most);
        }
        write_notes(&mut packet, &reading.notes)?;
    }
    Packet::seal(packet)
}

/// What somebody is shown no more.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send at once.
pub(crate) fn readings_gone(gone: &[Shown]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(READINGS_GONE);
    packet.write_i32(length(gone.len()));
    for shown in gone {
        let sort = if shown.is_of_people { "u" } else { "f" };
        packet.write_string(&format!("{}|{sort}|{}", shown.name(), shown.of))?;
    }
    Packet::seal(packet)
}
