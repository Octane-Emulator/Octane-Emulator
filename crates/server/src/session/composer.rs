//! What a client asks about the songs somebody makes.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

const LIST: Header = Header::new(9330);
const BEGIN: Header = Header::new(9331);
const KEEP: Header = Header::new(9332);
const GIVE_UP: Header = Header::new(9333);

/// How long a client has to wait before it asks the same again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        LIST => Some(Duration::from_millis(500)),
        BEGIN | KEEP | GIVE_UP => Some(Duration::from_secs(1)),
        _ => None,
    }
}

/// Something a client asks about them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComposerRequest {
    /// Which ones somebody has.
    List,
    /// They want another one, which is called this.
    Begin(String),
    /// They have changed one.
    Keep {
        /// Its number.
        song: i32,
        /// What it is called.
        name: String,
        /// What is on it.
        notes: String,
    },
    /// They want one no longer.
    GiveUp(i32),
}

impl ComposerRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            LIST => Self::List,
            BEGIN => Self::Begin(body.read_string()?.into_owned()),
            KEEP => Self::Keep {
                song: body.read_i32()?,
                name: body.read_string()?.into_owned(),
                notes: body.read_string()?.into_owned(),
            },
            GIVE_UP => Self::GiveUp(body.read_i32()?),
            _ => return Ok(None),
        }))
    }
}
