//! What a client may ask of the shop.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

const DISCOUNT: Header = Header::new(223);
const OPEN: Header = Header::new(412);
const GIFTS: Header = Header::new(418);
const INDEX: Header = Header::new(1195);
const SEE_NEWEST: Header = Header::new(2150);
const FIND: Header = Header::new(2594);
const PRODUCTS: Header = Header::new(10081);
const RUNTIME: Header = Header::new(10082);

/// How long the name may be that a client asks something under.
const LONGEST_NAME: usize = 64;

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        PRODUCTS | RUNTIME => Some(Duration::from_millis(250)),
        _ => None,
    }
}

/// Something a client wants of the shop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShopRequest {
    /// Every page there is, in the shop of this name.
    Index(String),
    /// A page.
    Open {
        /// Which.
        page: i32,
        /// The offer it is to show first.
        first: i32,
        /// Which shop it is in.
        shop: String,
    },
    /// The offer of this number.
    Find(i32),
    /// What many of the same cost.
    Discount,
    /// What gifts are wrapped in.
    Gifts,
    /// Somebody has seen what is new.
    SeeNewest,
    /// What may be done with what is on a page.
    Products {
        /// Which version of this it speaks.
        version: i32,
        /// The name it asks under.
        asked: String,
        /// Which page.
        page: i32,
        /// Which shop it is in.
        shop: String,
    },
    /// How the hotel has set what only its own client knows of.
    Runtime {
        /// Which version of this it speaks.
        version: i32,
        /// The name it asks under.
        asked: String,
    },
}

impl ShopRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            INDEX => Self::Index(body.read_string()?.into_owned()),
            OPEN => Self::Open {
                page: body.read_i32()?,
                first: body.read_i32()?,
                shop: body.read_string()?.into_owned(),
            },
            FIND => Self::Find(body.read_i32()?),
            DISCOUNT => Self::Discount,
            GIFTS => Self::Gifts,
            SEE_NEWEST => Self::SeeNewest,
            PRODUCTS => Self::Products {
                version: body.read_i32()?,
                asked: name(&body.read_string()?),
                page: body.read_i32()?,
                shop: body.read_string()?.into_owned(),
            },
            RUNTIME => Self::Runtime {
                version: body.read_i32()?,
                asked: name(&body.read_string()?),
            },
            _ => return Ok(None),
        }))
    }
}

/// The name a client asks something under, which it is told again with the answer.
fn name(text: &str) -> String {
    let text: String = text
        .chars()
        .filter(|sign| !sign.is_ascii_control())
        .collect();
    crate::chat::shorten(text.trim_matches(|sign| sign <= ' '), LONGEST_NAME).to_owned()
}
