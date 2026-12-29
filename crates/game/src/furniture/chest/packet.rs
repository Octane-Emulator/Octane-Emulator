//! What a client is told of what is in a chest, and of what becomes of it.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Chest, Keeps, Refusal, Stowed, Term};
use crate::furniture::item::ItemId;
use crate::furniture::packet::length;
use crate::furniture::parcel::rarity;

const OBJECTION: Header = Header::new(156);
const HISTORY: Header = Header::new(9319);
const FURNITURE: Header = Header::new(9322);
const MOVED: Header = Header::new(9323);
const OPENED: Header = Header::new(9327);
const UPGRADED: Header = Header::new(9335);
const COINS: Header = Header::new(9337);
const ARRANGED: Header = Header::new(9338);
const SETTLED: Header = Header::new(9339);
const REFUSED: Header = Header::new(9346);

/// How many pieces of furniture one packet tells of.
const PIECES_IN_A_PACKET: usize = 100;

/// The flag on a state that says the piece is one of a limited edition.
const LIMITED_FLAG: i32 = 256;

/// The part of an inventory that seeds are in.
const SEEDS: i32 = 19;

/// Those that posters are in, and most other things.
const POSTER: i32 = 6;
const ANY: i32 = 1;

/// What has been done with a chest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Settled<'a> {
    /// Something was put in.
    PutIn,
    /// Something was taken out.
    TakenOut,
    /// Wired has given somebody this. It says something as well, and whether the client shows it at once.
    Rewarded(&'a [Term], &'a str, bool),
    /// Somebody has paid for something.
    Paid,
    /// Something was exchanged.
    Traded,
}

/// Somebody opens a chest. The client asks what is in it.
///
/// # Errors
///
/// Never.
pub fn opened(chest: ItemId) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(OPENED, 4);
    packet.write_i32(chest.shown());
    Packet::seal(packet)
}

/// Something is not as it should be with what somebody does, by the name of the text that says what.
///
/// # Errors
///
/// [`WriteError`] when that is too long to send.
pub fn objection(name: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(OBJECTION, 64);
    packet.write_string(name)?;
    packet.write_i32(0);
    Packet::seal(packet)
}

/// How many coins are in a chest, for somebody who has just opened it, or because there are more or fewer now.
///
/// # Errors
///
/// Never.
pub fn coins(chest: &Chest, is_news: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(COINS, 9);
    packet.write_i32(chest.id.shown());
    packet.write_i32(chest.inside().coins);
    packet.write_bool(is_news);
    Packet::seal(packet)
}

/// The furniture in a chest, in as many packets as it takes.
///
/// # Errors
///
/// [`WriteError`] when a state is too long to send.
pub fn furniture(chest: &Chest) -> Result<Vec<Packet>, WriteError> {
    let inside = chest.inside();
    let mut chunks: Vec<&[Stowed]> = inside.furniture.chunks(PIECES_IN_A_PACKET).collect();
    if chunks.is_empty() {
        chunks.push(&[]);
    }
    let count = length(chunks.len());
    let packets = (0..).zip(chunks).map(|(number, chunk)| {
        let mut packet = PacketWriter::new(FURNITURE);
        packet.write_i32(chest.id.shown());
        packet.write_i32(count);
        packet.write_i32(number);
        write_all(&mut packet, chunk)?;
        Packet::seal(packet)
    });
    packets.collect()
}

/// Furniture has come out of a chest, by the numbers it had in there, or into it.
///
/// # Errors
///
/// [`WriteError`] when a state is too long to send.
pub fn moved(chest: ItemId, out: &[i32], into: &[Stowed]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(MOVED);
    packet.write_i32(chest.shown());
    packet.write_i32(length(out.len()));
    for &id in out {
        packet.write_i32(id);
    }
    write_all(&mut packet, into)?;
    Packet::seal(packet)
}

fn write_all(packet: &mut PacketWriter, furniture: &[Stowed]) -> Result<(), WriteError> {
    packet.write_i32(length(furniture.len()));
    furniture
        .iter()
        .try_for_each(|stowed| write_stowed(packet, stowed))
}

fn write_stowed(packet: &mut PacketWriter, stowed: &Stowed) -> Result<(), WriteError> {
    packet.write_i32(stowed.id);
    // Nothing keeps it from being taken out.
    packet.write_i32(0);
    packet.write_raw(&stowed.batch.to_be_bytes());
    packet.write_bool(stowed.is_wall);
    packet.write_i32(stowed.sprite);
    packet.write_string(&stowed.poster)?;
    packet.write_bool(stowed.is_stackable);
    packet.write_i32(stowed.category);
    write_details(packet, stowed)?;
    if !stowed.is_wall {
        packet.write_i32(stowed.state.parse().unwrap_or(0));
    }
    Ok(())
}

/// The state of something in a chest, as clients have it.
fn write_details(packet: &mut PacketWriter, stowed: &Stowed) -> Result<(), WriteError> {
    let limited = stowed.limited.map_or(0, |_| LIMITED_FLAG);
    if stowed.category == SEEDS {
        packet.write_i32(limited | 1);
        packet.write_i32(1);
        packet.write_string("rarity")?;
        packet.write_string(&rarity(&stowed.state).unwrap_or_default().to_string())?;
    } else {
        packet.write_i32(limited);
        packet.write_string(&stowed.state)?;
    }
    if let Some(limited) = stowed.limited {
        packet.write_i32(limited.number);
        packet.write_i32(limited.of);
    }
    Ok(())
}

/// Something out of a chest that somebody gets if they deal.
///
/// # Errors
///
/// [`WriteError`] when its state is too long to send.
pub fn write_dealt(packet: &mut PacketWriter, stowed: &Stowed) -> Result<(), WriteError> {
    packet.write_i32(stowed.id);
    packet.write_string(if stowed.is_wall { "I" } else { "S" })?;
    packet.write_i32(stowed.id);
    packet.write_i32(stowed.sprite);
    let is_poster = stowed.is_wall && !stowed.poster.is_empty();
    packet.write_i32(if is_poster { POSTER } else { ANY });
    packet.write_bool(stowed.is_stackable && stowed.limited.is_none());
    write_details(packet, stowed)?;
    // When it was made: day, month and year.
    for _ in 0..3 {
        packet.write_i32(0);
    }
    if !stowed.is_wall {
        packet.write_i32(stowed.state.parse().unwrap_or(0));
    }
    Ok(())
}

/// What has been put into a chest and taken out of late.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn history(chest: &Chest) -> Result<Packet, WriteError> {
    let inside = chest.inside();
    let mut packet = PacketWriter::new(HISTORY);
    packet.write_i32(chest.id.shown());
    packet.write_i32(length(inside.history.len()));
    for entry in &inside.history {
        packet.write_string(if entry.amount < 0 {
            "withdraw"
        } else {
            "deposit"
        })?;
        packet.write_i32(i32::try_from(entry.at.div_euclid(1_000)).unwrap_or(i32::MAX));
        packet.write_string(&entry.name)?;
        packet.write_i32(entry.amount.min(0).saturating_neg());
        packet.write_i32(entry.amount.max(0));
    }
    Packet::seal(packet)
}

/// A chest is set as somebody wants it, or else of what its owner is told.
///
/// # Errors
///
/// Never.
pub fn arranged(chest: ItemId, is_about_alerts: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(ARRANGED, 5);
    packet.write_i32(chest.shown());
    packet.write_bool(is_about_alerts);
    Packet::seal(packet)
}

/// What came of somebody who wants a chest to be larger, by the client's number for it.
///
/// # Errors
///
/// Never.
pub fn upgraded(chest: ItemId, outcome: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(UPGRADED, 8);
    packet.write_i32(chest.shown());
    packet.write_i32(outcome);
    Packet::seal(packet)
}

/// Nothing comes of what somebody wants of a chest.
///
/// # Errors
///
/// Never.
pub fn refused(why: Refusal) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(REFUSED, 4);
    packet.write_i32(why.number());
    Packet::seal(packet)
}

/// Something was done with a chest.
///
/// # Errors
///
/// [`WriteError`] when what is said of it is too long to send.
pub fn settled(what: Settled<'_>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SETTLED);
    packet.write_i32(match what {
        Settled::PutIn => 0,
        Settled::TakenOut => 1,
        Settled::Rewarded(..) => 2,
        Settled::Paid => 3,
        Settled::Traded => 4,
    });
    if let Settled::Rewarded(terms, text, is_shown) = what {
        write_terms(&mut packet, terms)?;
        packet.write_string(text)?;
        packet.write_bool(is_shown);
    }
    Packet::seal(packet)
}

/// How much of what somebody gives or gets.
///
/// # Errors
///
/// [`WriteError`] when the name of a poster is too long to send.
pub fn write_terms(packet: &mut PacketWriter, terms: &[Term]) -> Result<(), WriteError> {
    packet.write_i32(length(terms.len()));
    for term in terms {
        match term {
            Term::Coins(amount) => {
                packet.write_u8(0);
                packet.write_i32(*amount);
            }
            Term::Furniture(sort, amount) => {
                packet.write_u8(1);
                packet.write_i32(*amount);
                packet.write_bool(sort.is_wall);
                packet.write_i32(sort.sprite);
                packet.write_string(&sort.poster)?;
            }
        }
    }
    Ok(())
}

/// What somebody who looks into a chest is told first of what is in it.
///
/// # Errors
///
/// [`WriteError`] when a state is too long to send.
pub fn contents(chest: &Chest) -> Result<Vec<Packet>, WriteError> {
    match chest.size.keeps {
        Keeps::Coins => Ok(vec![coins(chest, false)?]),
        Keeps::Furniture => furniture(chest),
    }
}
