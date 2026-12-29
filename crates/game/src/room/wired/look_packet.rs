//! What clients are told of how much they see of furniture and people, and of how those shine.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use crate::furniture::ItemId;
use crate::furniture::wired::{Glow, Veil};

const FURNITURE_SEEN: Header = Header::new(5109);
const FURNITURE_GLOWS: Header = Header::new(9468);
const PEOPLE_GLOW: Header = Header::new(1684);
const PEOPLE_VEILED: Header = Header::new(3664);
const FURNITURE_LOOKS: Header = Header::new(1826);
const PEOPLE_LOOK: Header = Header::new(1454);

/// Of how many pieces or people clients can be told in one packet. They take no more.
pub(super) const MOST_AT_ONCE: usize = 1_000;

/// The version of the first of these packets.
const VERSION: i32 = 1;

/// How much somebody sees of a piece.
#[derive(Debug, Clone, Copy)]
pub(super) struct Seen {
    pub(super) id: ItemId,
    pub(super) is_on_wall: bool,
    pub(super) veil: Veil,
}

fn count(of: usize) -> i32 {
    i32::try_from(of).unwrap_or(i32::MAX)
}

fn write_ids(packet: &mut PacketWriter, ids: &[i32]) {
    packet.write_i32(count(ids.len()));
    for &id in ids {
        packet.write_i32(id);
    }
}

fn write_glow(packet: &mut PacketWriter, glow: Glow) {
    for number in glow.told() {
        packet.write_i32(number);
    }
}

fn write_veil(packet: &mut PacketWriter, veil: Veil) {
    packet.write_i32(veil.transparency.into());
    packet.write_bool(veil.lets_clicks_through);
    packet.write_i32(veil.easing.into());
}

/// How much somebody sees of furniture in a room, how it is drawn until they do, and how many thousandths of a second that
/// takes.
///
/// # Errors
///
/// [`WriteError`] when there is more of it than a packet holds. There is room for [`MOST_AT_ONCE`].
pub(super) fn furniture_seen(
    room: i32,
    seen: &[Seen],
    easing: i32,
    time: i32,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(FURNITURE_SEEN, 12 + 18 * seen.len());
    packet.write_i32(VERSION);
    packet.write_i32(room);
    packet.write_i32(count(seen.len()));
    for piece in seen {
        packet.write_i32(piece.id.shown());
        packet.write_bool(piece.is_on_wall);
        packet.write_i32(piece.veil.opacity().into());
        packet.write_bool(piece.veil.lets_clicks_through);
        packet.write_i32(easing);
        packet.write_i32(time);
    }
    Packet::seal(packet)
}

/// Furniture shines, or does not any more. What hangs on a wall has its number below zero.
///
/// # Errors
///
/// [`WriteError`] when there is more of it than a packet holds. There is room for [`MOST_AT_ONCE`].
pub(super) fn furniture_glows(ids: &[i32], glow: Glow) -> Result<Packet, WriteError> {
    glows(FURNITURE_GLOWS, ids, glow)
}

/// People do, by their numbers in the room.
///
/// # Errors
///
/// [`WriteError`] when there is more of it than a packet holds. There is room for [`MOST_AT_ONCE`].
pub(super) fn people_glow(numbers: &[i32], glow: Glow) -> Result<Packet, WriteError> {
    glows(PEOPLE_GLOW, numbers, glow)
}

fn glows(header: Header, ids: &[i32], glow: Glow) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(header, 24 + 4 * ids.len());
    write_ids(&mut packet, ids);
    write_glow(&mut packet, glow);
    Packet::seal(packet)
}

/// So little is seen of people, by their numbers in the room.
///
/// # Errors
///
/// [`WriteError`] when there is more of it than a packet holds. There is room for [`MOST_AT_ONCE`].
pub(super) fn people_veiled(numbers: &[i32], veil: Veil) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(PEOPLE_VEILED, 13 + 4 * numbers.len());
    write_ids(&mut packet, numbers);
    write_veil(&mut packet, veil);
    Packet::seal(packet)
}

/// How all furniture shines that does, for whoever comes in: one packet at least. How much they see of it is told in one of
/// its own, once their client has said that it understands that.
pub(super) fn furniture_looks(glows: &[(i32, Glow)]) -> Vec<Result<Packet, WriteError>> {
    looks(FURNITURE_LOOKS, &[], glows)
}

/// How little they see of people, and how those shine.
pub(super) fn people_look(
    veils: &[(i32, Veil)],
    glows: &[(i32, Glow)],
) -> Vec<Result<Packet, WriteError>> {
    looks(PEOPLE_LOOK, veils, glows)
}

fn looks(
    header: Header,
    veils: &[(i32, Veil)],
    glows: &[(i32, Glow)],
) -> Vec<Result<Packet, WriteError>> {
    let mut veils = veils.chunks(MOST_AT_ONCE);
    let mut glows = glows.chunks(MOST_AT_ONCE);
    let mut packets = Vec::new();
    loop {
        let (veiled, glowing) = (veils.next(), glows.next());
        if veiled.is_none() && glowing.is_none() && !packets.is_empty() {
            return packets;
        }
        let (veiled, glowing) = (veiled.unwrap_or_default(), glowing.unwrap_or_default());
        let size = 8 + 13 * veiled.len() + 24 * glowing.len();
        let mut packet = PacketWriter::with_capacity(header, size);
        packet.write_i32(count(veiled.len()));
        for &(id, veil) in veiled {
            packet.write_i32(id);
            write_veil(&mut packet, veil);
        }
        packet.write_i32(count(glowing.len()));
        for &(id, glow) in glowing {
            packet.write_i32(id);
            write_glow(&mut packet, glow);
        }
        packets.push(Packet::seal(packet));
    }
}
