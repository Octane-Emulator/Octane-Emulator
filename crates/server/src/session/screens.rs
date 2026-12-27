//! What a client may ask of a screen with videos.

use polaris_game::ItemId;
use polaris_protocol::{Header, PacketReader, ReadError};

const ASK: Header = Header::new(336);
const STEER: Header = Header::new(3005);
const CHOOSE: Header = Header::new(2069);

/// How long what a playlist is known by may be.
const LONGEST: usize = 128;

/// Something a client asks of a screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScreenRequest {
    /// Which playlists there are for it.
    Ask,
    /// To show the playlist known by this, or nothing if it is empty.
    Choose(String),
    /// The video before.
    Previous,
    /// The next video.
    Next,
    /// To stand still.
    Pause,
    /// To go on.
    Resume,
}

impl ScreenRequest {
    /// Reads a request, and of which screen it is. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<(ItemId, Self)>, ReadError> {
        if ![ASK, STEER, CHOOSE].contains(&header) {
            return Ok(None);
        }
        let screen = ItemId::new(body.read_i32()?);
        let request = match header {
            ASK => Self::Ask,
            CHOOSE => {
                let playlist = body.read_string()?;
                let playlist = playlist.trim_matches(|sign| sign <= ' ');
                Self::Choose(crate::chat::shorten(playlist, LONGEST).to_owned())
            }
            _ => match body.read_i32()? {
                0 => Self::Previous,
                1 => Self::Next,
                2 => Self::Pause,
                3 => Self::Resume,
                _ => return Ok(None),
            },
        };
        Ok(Some((screen, request)))
    }
}
