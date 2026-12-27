//! What clients are told about songs, and about the discs somebody has.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::Song;

const CODE: Header = Header::new(1381);
const SONGS: Header = Header::new(3365);
const OWN_DISCS: Header = Header::new(2602);

/// The number of the song that goes by a code.
///
/// # Errors
///
/// [`WriteError`] when its code is too long to send.
pub fn code(song: &Song) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(CODE, 32);
    packet.write_string(&song.code)?;
    packet.write_i32(song.id);
    Packet::seal(packet)
}

/// Everything there is to know about some songs.
///
/// # Errors
///
/// [`WriteError`] when their notes are too long to send.
pub fn songs(songs: &[&Song]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SONGS);
    packet.write_i32(i32::try_from(songs.len()).unwrap_or(i32::MAX));
    for song in songs {
        packet.write_i32(song.id);
        packet.write_string(&song.code)?;
        packet.write_string(&song.name)?;
        packet.write_string(&song.notes)?;
        packet.write_i32(song.lasts.saturating_mul(1000));
        packet.write_string(&song.author)?;
    }
    Packet::seal(packet)
}

/// The discs somebody has with them, each with the song on it.
///
/// # Errors
///
/// None that can happen: there is no text in it.
pub fn own_discs(discs: &[(i32, i32)]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(OWN_DISCS, 4 + discs.len() * 8);
    packet.write_i32(i32::try_from(discs.len()).unwrap_or(i32::MAX));
    for &(disc, song) in discs {
        packet.write_i32(disc);
        packet.write_i32(song);
    }
    Packet::seal(packet)
}
