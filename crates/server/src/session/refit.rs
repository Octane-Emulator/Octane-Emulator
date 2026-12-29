//! What a client asks who changes furniture.
//!
//! What is missing at the end of what it sends is nothing: 0, or an empty text.

use polaris_protocol::{Header, PacketReader};

const SEARCH: Header = Header::new(10040);
const DETAILS: Header = Header::new(10041);
const BY_SPRITE: Header = Header::new(10042);
const BEHAVIOURS: Header = Header::new(10043);
const CHANGE: Header = Header::new(10044);
const REMOVE: Header = Header::new(10045);
const EDIT: Header = Header::new(10046);
const REVERT: Header = Header::new(10048);
const IMPORT: Header = Header::new(10049);

/// Something a client asks of the furniture editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefitRequest {
    /// Which furniture there is.
    Search {
        /// A part of its name, or its number.
        text: String,
        /// Which sort, by its letter.
        sort: String,
        /// Which page.
        page: i32,
        /// What it is ordered by, and which way round.
        order: (String, String),
    },
    /// Everything about a piece.
    Details(i32),
    /// The same, by its number for the client.
    BySprite(i32),
    /// What furniture can behave like.
    Behaviours,
    /// A piece is to be otherwise.
    Change(i32, String),
    /// It is to be gone.
    Remove(i32),
    /// It is to be otherwise in the client's files.
    Edit(i32, String),
    /// It is to be what it was before in them.
    Revert(i32),
    /// What the real hotel calls it.
    Import(i32),
}

impl RefitRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(header: Header, body: &mut PacketReader<'_>) -> Option<Self> {
        fn text(body: &mut PacketReader<'_>) -> String {
            body.read_string_clamped().into_owned()
        }
        fn number(body: &mut PacketReader<'_>) -> i32 {
            body.read_i32().unwrap_or_default()
        }
        Some(match header {
            SEARCH => Self::Search {
                text: text(body),
                sort: text(body),
                page: number(body),
                order: (text(body), text(body)),
            },
            DETAILS => Self::Details(number(body)),
            BY_SPRITE => Self::BySprite(number(body)),
            BEHAVIOURS => Self::Behaviours,
            CHANGE => Self::Change(number(body), text(body)),
            REMOVE => Self::Remove(number(body)),
            EDIT => Self::Edit(number(body), text(body)),
            REVERT => Self::Revert(number(body)),
            IMPORT => Self::Import(number(body)),
            _ => return None,
        })
    }
}
