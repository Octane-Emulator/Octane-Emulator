//! What clients are told of the wheel of fortune.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Balance, Slice, WheelCare, Winner};
use crate::furniture::Catalogue;

const WHEEL: Header = Header::new(9401);
const STOPPED: Header = Header::new(9402);
const WINNERS: Header = Header::new(9403);
const SLICES: Header = Header::new(9404);

fn count(packet: &mut PacketWriter, of: usize) {
    packet.write_i32(i32::try_from(of).unwrap_or(i32::MAX));
}

/// How often somebody can spin, what another time costs, and what is on the wheel.
///
/// # Errors
///
/// [`WriteError`] when a text in it is too long.
pub fn wheel(
    balance: Balance,
    care: &WheelCare,
    slices: &[Slice],
    catalogue: &Catalogue,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(WHEEL);
    packet.write_i32(balance.free);
    packet.write_i32(balance.extra);
    packet.write_i32(care.costs);
    packet.write_i32(care.currency.get());
    count(&mut packet, slices.len());
    for slice in slices {
        let article = slice.article().and_then(|id| catalogue.article(id));
        let is_badge = slice.kind == "badge";
        packet.write_i32(slice.id);
        packet.write_string(&slice.kind)?;
        packet.write_i32(article.map_or(0, |article| article.definition.sprite));
        packet.write_string(if is_badge { &slice.value } else { "" })?;
        packet.write_i32(slice.amount);
        packet.write_i32(slice.currency);
        packet.write_string(&slice.label)?;
    }
    Packet::seal(packet)
}

/// The slice at which it has stopped.
///
/// # Errors
///
/// None in practice.
pub fn stopped(slice: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(STOPPED);
    packet.write_i32(slice);
    Packet::seal(packet)
}

/// Those who have won last.
///
/// # Errors
///
/// [`WriteError`] when a text in it is too long.
pub fn winners<'a>(
    winners: impl ExactSizeIterator<Item = &'a Winner>,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(WINNERS);
    count(&mut packet, winners.len());
    for winner in winners {
        packet.write_string(&winner.name)?;
        packet.write_string(&winner.figure)?;
        packet.write_string(&winner.label)?;
    }
    Packet::seal(packet)
}

/// The slices as they are written down, for whoever changes them.
///
/// # Errors
///
/// [`WriteError`] when a text in it is too long.
pub fn slices(slices: &[Slice]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SLICES);
    count(&mut packet, slices.len());
    for slice in slices {
        packet.write_i32(slice.id);
        packet.write_string(&slice.kind)?;
        packet.write_string(&slice.value)?;
        packet.write_i32(slice.amount);
        packet.write_i32(slice.currency);
        packet.write_i32(slice.weight.max(0));
        packet.write_string(&slice.label)?;
    }
    Packet::seal(packet)
}
