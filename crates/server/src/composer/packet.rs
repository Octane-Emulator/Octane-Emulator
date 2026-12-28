//! What a client is told of it.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{ComposerCare, Refusal};
use crate::music::Song;

const SONGS: Header = Header::new(9430);
const REFUSED: Header = Header::new(9431);

/// The songs somebody has made, and what another one costs.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn songs(care: &ComposerCare, songs: &[&Song]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SONGS);
    packet.write_i32(care.most);
    packet.write_i32(care.currency.get());
    packet.write_i32(care.costs);
    packet.write_i32(i32::try_from(songs.len()).unwrap_or(i32::MAX));
    for song in songs {
        packet.write_i32(song.id);
        packet.write_string(&song.name)?;
        packet.write_string(&song.notes)?;
        packet.write_i32(song.lasts);
    }
    Packet::seal(packet)
}

/// Why nothing came of what somebody wanted.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn refused(why: Refusal) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(REFUSED);
    packet.write_i32(why as i32);
    Packet::seal(packet)
}
