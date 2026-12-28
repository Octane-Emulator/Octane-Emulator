//! What a client asks about words that are filtered.

use polaris_protocol::{Header, PacketReader, ReadError};

const MASK: Header = Header::new(68);
const LIST_MASKED: Header = Header::new(145);
const LIST_BANNED: Header = Header::new(1911);
const UNMASK: Header = Header::new(1996);
const BAN: Header = Header::new(3001);

/// Something about words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WordRequest {
    /// Somebody wants to see what nobody says in this room.
    ListBanned(i32),
    /// Somebody has nobody say a word in the room they are in.
    Ban {
        /// Which room they think that is.
        room: i32,
        /// Nobody is to say it from now on. Otherwise people may.
        is_banned: bool,
        /// The word.
        word: String,
    },
    /// Somebody wants to see what they do not want to read.
    ListMasked,
    /// Somebody does not want to read this word.
    Mask(String),
    /// Somebody no longer minds this word.
    Unmask(String),
}

impl WordRequest {
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            LIST_BANNED => Self::ListBanned(body.read_i32()?),
            BAN => Self::Ban {
                room: body.read_i32()?,
                is_banned: body.read_bool()?,
                word: body.read_string()?.into_owned(),
            },
            LIST_MASKED => Self::ListMasked,
            MASK => Self::Mask(body.read_string()?.into_owned()),
            UNMASK => Self::Unmask(body.read_string()?.into_owned()),
            _ => return Ok(None),
        }))
    }
}
