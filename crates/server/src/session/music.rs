//! What a client may ask about songs, and of the jukebox of a room.

use std::time::Duration;

use octane_game::ItemId;
use octane_protocol::{Header, PacketReader, ReadError};

const FIND_SONG: Header = Header::new(3189);
const DESCRIBE_SONGS: Header = Header::new(3082);
const WHAT_PLAYS: Header = Header::new(1325);
const OWN_DISCS: Header = Header::new(2304);
const DISCS: Header = Header::new(1435);
const INSERT: Header = Header::new(753);
const EJECT: Header = Header::new(3050);

/// How soon a client may ask the same thing again. It gathers what it wants to know of songs for a second.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        DESCRIBE_SONGS => Some(Duration::from_millis(250)),
        _ => None,
    }
}

/// How many songs a client may ask about at once.
const SONGS_AT_ONCE: usize = 1000;

/// Something a client asks about music.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MusicRequest {
    /// The number of the song that goes by a code.
    FindSong(String),
    /// Everything about the songs of these numbers. `None` when there are more than anybody may ask for.
    DescribeSongs(Option<Vec<i32>>),
    /// What plays in the room.
    WhatPlays,
    /// The discs somebody has with them.
    OwnDiscs,
    /// The discs in the jukebox.
    Discs,
    /// Somebody puts a disc in the jukebox.
    Insert(ItemId),
    /// Somebody takes out the disc at this place.
    Eject(i32),
}

impl MusicRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            FIND_SONG => Self::FindSong(body.read_string()?.into_owned()),
            DESCRIBE_SONGS => {
                let count = usize::try_from(body.read_i32()?).ok();
                let is_there =
                    |count: &usize| *count <= SONGS_AT_ONCE && count * 4 <= body.remaining();
                let count = count.filter(is_there);
                let songs = count.map(|count| (0..count).map(|_| body.read_i32()).collect());
                Self::DescribeSongs(songs.transpose()?)
            }
            WHAT_PLAYS => Self::WhatPlays,
            OWN_DISCS => Self::OwnDiscs,
            DISCS => Self::Discs,
            // Where it is to go follows, which does not matter: it goes behind the others.
            INSERT => Self::Insert(ItemId::new(body.read_i32()?)),
            EJECT => Self::Eject(body.read_i32()?),
            _ => return Ok(None),
        }))
    }
}
