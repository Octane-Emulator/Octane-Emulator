//! What clients are told of the effects somebody has. That they have a new one is among what the shop tells.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::Closet;

const FOLLOW: Header = Header::new(2023);
const WORN: Header = Header::new(1959);
const ALL: Header = Header::new(340);
const WEARS: Header = Header::new(3473);
const OVER: Header = Header::new(2228);

/// Somebody wears an effect of theirs, which lasts so many seconds, or for good.
///
/// # Errors
///
/// Never.
pub fn worn(number: i32, lasts: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(WORN);
    packet.write_i32(number);
    packet.write_i32(lasts);
    packet.write_bool(lasts <= 0);
    Packet::seal(packet)
}

/// Every effect somebody has.
///
/// # Errors
///
/// [`WriteError`] when there are too many.
pub fn all(closet: &Closet, now: i64) -> Result<Packet, WriteError> {
    let effects: Vec<_> = closet.all().collect();
    let mut packet = PacketWriter::with_capacity(ALL, 8 + effects.len() * 21);
    packet.write_i32(i32::try_from(effects.len()).unwrap_or(i32::MAX));
    for owned in effects {
        let is_for_good = owned.lasts <= 0;
        let going = i32::from(owned.is_going());
        let (lasts, others, left) = if is_for_good {
            (i32::MAX, 0, 0)
        } else {
            let left = if owned.is_going() {
                owned.left(now)
            } else {
                -1
            };
            (owned.lasts, owned.total - going, left)
        };
        for number in [owned.effect, 0, lasts, others, left] {
            packet.write_i32(number);
        }
        packet.write_bool(is_for_good);
    }
    Packet::seal(packet)
}

/// Which effect of theirs somebody wears who has just come in. Zero is none.
///
/// # Errors
///
/// Never.
pub fn wears(effect: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(WEARS);
    packet.write_i32(effect);
    Packet::seal(packet)
}

/// One of an effect is over.
///
/// # Errors
///
/// Never.
pub fn over(effect: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(OVER);
    packet.write_i32(effect);
    Packet::seal(packet)
}

/// The client is to follow a link, as if somebody had clicked it.
///
/// # Errors
///
/// [`WriteError`] when the link is too long.
pub fn follow(link: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(FOLLOW);
    packet.write_string(link)?;
    Packet::seal(packet)
}
