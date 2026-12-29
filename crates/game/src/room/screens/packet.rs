//! What clients are told about the videos on a screen.

use std::sync::Arc;

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Playlist, Video};
use crate::furniture::ItemId;

const PLAYLISTS: Header = Header::new(1112);
const VIDEO: Header = Header::new(1411);
const RUNS: Header = Header::new(1554);

/// How clients are told that a video runs, and that it does not.
const fn running(runs: bool) -> i32 {
    if runs { 1 } else { 2 }
}

/// The playlists there are for a screen, and the number of the one on it, if one is.
pub(super) fn playlists(
    screen: ItemId,
    playlists: &[Arc<Playlist>],
    shown: Option<&Playlist>,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PLAYLISTS);
    packet.write_i32(screen.shown());
    packet.write_i32(i32::try_from(playlists.len()).unwrap_or(i32::MAX));
    for playlist in playlists {
        packet.write_string(&playlist.id)?;
        packet.write_string(&playlist.name)?;
        packet.write_string(&playlist.description)?;
    }
    packet.write_string(shown.map_or("", |playlist| &playlist.id))?;
    Packet::seal(packet)
}

/// The video on a screen and how many seconds along it is, or that there is none.
pub(super) fn video(
    screen: ItemId,
    video: Option<&Video>,
    at: i32,
    runs: bool,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(VIDEO, 32);
    packet.write_i32(screen.shown());
    packet.write_string(video.map_or("", |video| &video.id))?;
    packet.write_i32(at);
    packet.write_i32(video.map_or(0, |video| video.lasts));
    packet.write_i32(running(runs));
    Packet::seal(packet)
}

/// Whether the video on a screen runs.
pub(super) fn runs(screen: ItemId, runs: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(RUNS, 8);
    packet.write_i32(screen.shown());
    packet.write_i32(running(runs));
    Packet::seal(packet)
}
