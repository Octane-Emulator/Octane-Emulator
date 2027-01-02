//! What clients are told of names.

use octane_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{KeptName, Sale, Verdict};

const CHECKED: Header = Header::new(563);
const RENAMED: Header = Header::new(118);
const OFFER: Header = Header::new(10_317);
const SOLD: Header = Header::new(10_319);
const KEPT: Header = Header::new(10_329);

/// What is said of a name somebody would like, and what they could be called instead.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn checked(verdict: Verdict, name: &str, instead: &[String]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CHECKED);
    packet.write_i32(verdict as i32);
    packet.write_string(name)?;
    packet.write_i32(i32::try_from(instead.len()).unwrap_or(i32::MAX));
    for name in instead {
        packet.write_string(name)?;
    }
    Packet::seal(packet)
}

/// Somebody is called this now.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn renamed(name: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(RENAMED);
    packet.write_i32(0);
    packet.write_string(name)?;
    packet.write_i32(0);
    Packet::seal(packet)
}

/// What another name costs, how many days are left before it can be paid for, and whether they may take one already.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn offer(price: Option<i32>, days: i32, is_allowed: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(OFFER);
    packet.write_i32(price.unwrap_or(-1));
    packet.write_i32(days);
    packet.write_bool(is_allowed);
    Packet::seal(packet)
}

/// What came of paying for one.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn sold(sale: Sale) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SOLD);
    packet.write_i32(sale as i32);
    Packet::seal(packet)
}

/// The names that somebody had before and that are kept for them, and how many can be.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn kept(most: i32, names: &[KeptName]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(KEPT);
    packet.write_i32(most);
    packet.write_i32(i32::try_from(names.len()).unwrap_or(i32::MAX));
    for kept in names {
        packet.write_i32(kept.id);
        packet.write_string(&kept.name)?;
    }
    Packet::seal(packet)
}
