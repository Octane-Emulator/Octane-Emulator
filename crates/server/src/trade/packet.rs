//! What two who trade are told.

use octane_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Obstacle, Side, Trade};
use crate::furniture::packet::write_offered;

const CANNOT_BEGIN: Header = Header::new(217);
const WINDOW_CLOSED: Header = Header::new(1001);
const STOPPED: Header = Header::new(1373);
const OFFERS: Header = Header::new(2024);
const BEGUN: Header = Header::new(2505);
const ACCEPTED: Header = Header::new(2568);
const CONFIRM: Header = Header::new(2720);
const OVER: Header = Header::new(3128);

/// The most bytes in what is said to be on the table. All that two can offer has room in it, but for states of thousands
/// of bytes each.
const LONGEST: usize = 4 * 1024 * 1024;

/// Why a trade has come to nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Why {
    /// One of the two has had enough of it.
    CalledOff = 0,
    /// Something that was offered is not there any more.
    NotThere = 1,
}

/// Somebody cannot begin a trade with whoever is called this.
///
/// # Errors
///
/// [`WriteError`] when the name is too long to send.
pub fn cannot_begin(why: Obstacle, name: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CANNOT_BEGIN);
    packet.write_i32(why as i32);
    packet.write_string(name)?;
    Packet::seal(packet)
}

/// Two have begun to trade.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn begun(trade: &Trade) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(BEGUN);
    for side in &trade.sides {
        packet.write_i32(side.user);
        packet.write_i32(1);
    }
    Packet::seal(packet)
}

/// What is on the table.
///
/// # Errors
///
/// [`WriteError`] when it is more than fits in a packet.
pub fn offers(trade: &Trade) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(OFFERS);
    for side in &trade.sides {
        let count = i32::try_from(side.offers.len()).unwrap_or(i32::MAX);
        packet.write_i32(side.user);
        packet.write_i32(count);
        for offer in &side.offers {
            write_offered(&mut packet, &offer.item, &offer.article)?;
        }
        packet.write_i32(count);
        // More than can be had is told as whatever is left of it, and is not traded.
        let credits = side.offers.iter().map(|offer| offer.credits);
        packet.write_i32(credits.fold(0, i32::wrapping_add));
    }
    Packet::seal_long(packet, LONGEST)
}

/// Somebody accepts what is on the table, or does not any more.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn accepted(side: &Side) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ACCEPTED);
    packet.write_i32(side.user);
    packet.write_i32(i32::from(side.has_accepted));
    Packet::seal(packet)
}

/// Both accept it, and are to say so once more.
///
/// # Errors
///
/// None that can happen: the packet has no body.
pub fn confirm() -> Result<Packet, WriteError> {
    Packet::seal(PacketWriter::with_capacity(CONFIRM, 0))
}

/// It has come to nothing, by the doing of this one of the two.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn stopped(whose_doing: i32, why: Why) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(STOPPED);
    packet.write_i32(whose_doing);
    packet.write_i32(why as i32);
    Packet::seal(packet)
}

/// There is nothing more to see.
///
/// # Errors
///
/// None that can happen: the packet has no body.
pub fn window_closed() -> Result<Packet, WriteError> {
    Packet::seal(PacketWriter::with_capacity(WINDOW_CLOSED, 0))
}

/// It is done.
///
/// # Errors
///
/// None that can happen: the packet has no body.
pub fn over() -> Result<Packet, WriteError> {
    Packet::seal(PacketWriter::with_capacity(OVER, 0))
}
