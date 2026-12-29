//! What staff are told who change furniture.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Dossier, Piece};
use crate::gamedata::Lookup;

const FOUND: Header = Header::new(10040);
const DOSSIER: Header = Header::new(10041);
const BEHAVIOURS: Header = Header::new(10043);
const RESULT: Header = Header::new(10044);
const IMPORTED: Header = Header::new(10049);

fn count(packet: &mut PacketWriter, count: usize) {
    packet.write_i32(i32::try_from(count).unwrap_or(i32::MAX));
}

fn piece(packet: &mut PacketWriter, piece: &Piece) -> Result<(), WriteError> {
    packet.write_i32(piece.id);
    packet.write_i32(piece.sprite);
    for text in [&piece.name, &piece.title, &piece.sort] {
        packet.write_string(text)?;
    }
    packet.write_i32(piece.width);
    packet.write_i32(piece.length);
    packet.write_raw(&piece.height.to_be_bytes());
    for is in [
        piece.is_stacked_on,
        piece.is_walked_on,
        piece.is_sat_on,
        piece.is_lain_on,
    ] {
        packet.write_bool(is);
    }
    packet.write_string(&piece.behaviour)?;
    packet.write_i32(piece.states);
    Ok(())
}

/// A page of what was found, of so many in all.
///
/// # Errors
///
/// [`WriteError`] when it is too much for a packet.
pub fn found(pieces: &[Piece], total: i32, page: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(FOUND);
    count(&mut packet, pieces.len());
    for one in pieces {
        piece(&mut packet, one)?;
    }
    packet.write_i32(total);
    packet.write_i32(page);
    Packet::seal(packet)
}

/// Everything about a piece, with what the client's files say of it.
///
/// # Errors
///
/// [`WriteError`] when it is too much for a packet.
pub fn dossier(about: &Dossier, lookup: &Lookup) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(DOSSIER);
    piece(&mut packet, &about.piece)?;
    let extras = &about.extras;
    for is in [
        extras.is_giftable,
        extras.is_tradable,
        extras.is_recyclable,
        extras.is_sellable,
        extras.is_stackable,
    ] {
        packet.write_bool(is);
    }
    packet.write_string(&extras.gives)?;
    packet.write_string(&extras.details)?;
    packet.write_i32(extras.effect);
    packet.write_i32(extras.effect_on_women);
    for text in [&extras.costume, &extras.heights, &extras.description] {
        packet.write_string(text)?;
    }
    packet.write_i32(about.copies);
    count(&mut packet, about.offers.len());
    for offer in &about.offers {
        packet.write_i32(offer.id);
        packet.write_string(&offer.name)?;
        for number in [offer.credits, offer.points, offer.currency, offer.page] {
            packet.write_i32(number);
        }
        packet.write_string(&offer.caption)?;
    }
    packet.write_string(&lookup.piece)?;
    packet.write_string(&lookup.how)?;
    Packet::seal(packet)
}

/// Everything furniture can behave like.
///
/// # Errors
///
/// [`WriteError`] when it is too much for a packet.
pub fn behaviours(all: &[&str]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(BEHAVIOURS);
    count(&mut packet, all.len());
    for name in all {
        packet.write_string(name)?;
    }
    Packet::seal(packet)
}

/// Whether something was done, and with which piece.
///
/// # Errors
///
/// [`WriteError`] when the text is too long.
pub fn result(is_done: bool, text: &str, piece: Option<i32>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(RESULT);
    packet.write_bool(is_done);
    packet.write_string(text)?;
    packet.write_i32(piece.unwrap_or(-1));
    Packet::seal(packet)
}

/// What the real hotel calls a piece, and says of it, if it has it.
///
/// # Errors
///
/// [`WriteError`] when it is too long.
pub fn imported(found: Option<(&str, &str)>, classname: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(IMPORTED);
    packet.write_bool(found.is_some());
    let (name, description) = found.unwrap_or_default();
    for text in [name, description, classname] {
        packet.write_string(text)?;
    }
    Packet::seal(packet)
}
