//! What a client wants translated.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

const LANGUAGES: Header = Header::new(10032);
const TRANSLATE: Header = Header::new(10033);

/// How long a client has to wait before it asks the same again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        LANGUAGES => Some(Duration::from_millis(250)),
        TRANSLATE => Some(Duration::from_secs(1)),
        _ => None,
    }
}

/// Something a client asks of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranslationRequest {
    /// Which languages there are.
    Languages,
    /// A text in another language.
    Translate {
        /// What the client knows it by.
        number: i32,
        /// The text.
        text: String,
        /// The language.
        to: String,
    },
}

impl TranslationRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            // The language their names are to be in follows, and they are always in English.
            LANGUAGES => Self::Languages,
            TRANSLATE => Self::Translate {
                number: body.read_i32()?,
                text: body.read_string()?.into_owned(),
                to: body.read_string()?.into_owned(),
            },
            _ => return Ok(None),
        }))
    }
}
