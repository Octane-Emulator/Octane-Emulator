//! What clients are told about songs, and about the discs somebody has.

use octane_protocol::{Header, Packet, PacketWriter, WriteError};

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

/// How many bytes of songs go in one packet, unless one of them is longer. There is a limit to what a client takes at once, and
/// the songs of whoever collects discs go beyond it.
const MOST_AT_ONCE: usize = 256 * 1024;

/// Everything there is to know about some songs, in as many packets as it takes. A song that is too long to send is left out,
/// and keeps nobody from hearing about the others.
#[must_use]
pub fn songs(songs: &[&Song]) -> Vec<Result<Packet, WriteError>> {
    let mut parts: Vec<Vec<&Song>> = vec![Vec::new()];
    let mut length = 0_usize;
    for &song in songs {
        let texts = [&song.code, &song.name, &song.notes, &song.author];
        if texts.iter().any(|text| text.len() > usize::from(u16::MAX)) {
            tracing::warn!(song = song.id, "a song is too long for clients");
            continue;
        }
        let adds = texts.iter().fold(16, |sum, text| text.len() + sum);
        if length > 0 && length + adds > MOST_AT_ONCE {
            parts.push(Vec::new());
            length = 0;
        }
        length += adds;
        if let Some(part) = parts.last_mut() {
            part.push(song);
        }
    }
    parts.iter().map(|part| some_songs(part)).collect()
}

fn some_songs(songs: &[&Song]) -> Result<Packet, WriteError> {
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
