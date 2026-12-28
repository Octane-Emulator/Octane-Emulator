//! What clients are told about the music in a room.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::Disc;

const NOW_PLAYING: Header = Header::new(469);
const DISCS: Header = Header::new(34);
const FULL: Header = Header::new(105);

/// A song that plays, as clients are told of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Playing {
    /// The number of the song, and its place among the discs.
    pub(super) song: (i32, i32),
    /// The same of the song after it, for clients to fetch.
    pub(super) next: (i32, i32),
    /// How far it is, in milliseconds.
    pub(super) at: i32,
}

/// What plays, if anything does.
pub(super) fn now_playing(playing: Option<Playing>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(NOW_PLAYING, 20);
    let told = playing.map_or([-1; 5], |playing| {
        let (song, next) = (playing.song, playing.next);
        [song.0, song.1, next.0, next.1, playing.at]
    });
    for number in told {
        packet.write_i32(number);
    }
    Packet::seal(packet)
}

/// The discs in the jukebox, and how many seconds they last together.
pub(super) fn discs(discs: &[Disc]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(DISCS, 8 + discs.len() * 8);
    let lengths = discs.iter().map(|disc| disc.lasts);
    packet.write_i32(lengths.fold(0, i32::saturating_add));
    packet.write_i32(i32::try_from(discs.len()).unwrap_or(i32::MAX));
    for disc in discs {
        packet.write_i32(disc.item.id.shown());
        packet.write_i32(disc.song);
    }
    Packet::seal(packet)
}

/// There is no room for another disc.
pub(super) fn full() -> Result<Packet, WriteError> {
    Packet::seal(PacketWriter::with_capacity(FULL, 0))
}
