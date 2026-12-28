//! What a client may ask of the shop.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use super::recycler::RecyclerRequest;

const DISCOUNT: Header = Header::new(223);
const OPEN: Header = Header::new(412);
const GIFTS: Header = Header::new(418);
const INDEX: Header = Header::new(1195);
const SEE_NEWEST: Header = Header::new(2150);
const FIND: Header = Header::new(2594);
const PRODUCTS: Header = Header::new(10081);
const BREEDS: Header = Header::new(1756);
const CHECK_NAME: Header = Header::new(2109);
const BUY: Header = Header::new(3492);
const GIVE: Header = Header::new(1411);
const HAND_IN: Header = Header::new(339);
const SEE_DEAL: Header = Header::new(2487);
const TAKE_DEAL: Header = Header::new(1826);
const LEAVE_DEAL: Header = Header::new(2041);
const RUNTIME: Header = Header::new(10082);

/// How many of the same may be bought at once.
const MOST_AT_ONCE: i32 = 100;

/// How long the name may be that a client asks something under.
const LONGEST_NAME: usize = 64;

/// How long may be what is said to something that is given to somebody, and their name.
const LONGEST_TEXT: usize = 256;
const LONGEST_USER_NAME: usize = 32;

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        PRODUCTS | RUNTIME | BUY => Some(Duration::from_millis(250)),
        SEE_DEAL | TAKE_DEAL => Some(Duration::from_secs(1)),
        BREEDS | HAND_IN | GIVE => Some(Duration::from_millis(500)),
        _ => None,
    }
}

/// Something a client wants of the shop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShopRequest {
    /// Something of the recycler, which has pages in it.
    Recycler(RecyclerRequest),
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
    /// Somebody wants to buy something.
    Buy(Wish),
    /// Somebody wants to buy something for somebody.
    Give(Wish, Wrap),
    /// Somebody hands in a code.
    HandIn(String),
    /// Which deal the hotel holds out.
    SeeDeal,
    /// Somebody wants a deal so many times.
    TakeDeal(i32, i32),
    /// Somebody leaves the window with a deal, and how.
    LeaveDeal(i32, i32),
    /// Which breeds there are of the pet of this name.
    Breeds(String),
    /// Whether a pet may be called this.
    CheckName(String),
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

/// What somebody wants to buy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wish {
    /// The page it is on, or a number below zero when they have looked it up.
    pub page: i32,
    /// The number of the offer.
    pub offer: i32,
    /// What there is to say to it.
    pub text: String,
    /// How many of it.
    pub amount: i32,
}

/// How somebody wants a gift to be wrapped, and for whom it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wrap {
    /// The name of whoever it is for.
    pub to: String,
    /// What its card is to say.
    pub message: String,
    /// What it goes into, by how that looks.
    pub paper: i32,
    /// The colour of the box.
    pub colour: i32,
    /// The ribbon around it.
    pub ribbon: i32,
    /// Whether the card says whom it is from.
    pub is_signed: bool,
}

impl ShopRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        if let Some(request) = RecyclerRequest::read(header, body)? {
            return Ok(Some(Self::Recycler(request)));
        }
        Ok(Some(match header {
            INDEX => Self::Index(body.read_string()?.into_owned()),
            OPEN => Self::Open {
                page: body.read_i32()?,
                first: body.read_i32()?,
                shop: body.read_string()?.into_owned(),
            },
            FIND => Self::Find(body.read_i32()?),
            BUY => Self::Buy(Wish {
                page: body.read_i32()?,
                offer: body.read_i32()?,
                text: body.read_string()?.into_owned(),
                amount: body.read_i32()?.clamp(1, MOST_AT_ONCE),
            }),
            GIVE => {
                let wish = Wish {
                    page: body.read_i32()?,
                    offer: body.read_i32()?,
                    text: cut(&body.read_string()?, LONGEST_TEXT),
                    amount: 1,
                };
                let wrap = Wrap {
                    to: cut(&body.read_string()?, LONGEST_USER_NAME),
                    message: body.read_string()?.into_owned(),
                    paper: body.read_i32()?,
                    colour: body.read_i32()?,
                    ribbon: body.read_i32()?,
                    is_signed: body.read_bool()?,
                };
                Self::Give(wish, wrap)
            }
            SEE_DEAL => Self::SeeDeal,
            TAKE_DEAL => Self::TakeDeal(body.read_i32()?, body.read_i32()?),
            LEAVE_DEAL => Self::LeaveDeal(body.read_i32()?, body.read_i32()?),
            HAND_IN => Self::HandIn(body.read_string()?.into_owned()),
            BREEDS => Self::Breeds(body.read_string()?.into_owned()),
            CHECK_NAME => Self::CheckName(body.read_string()?.into_owned()),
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

fn cut(text: &str, longest: usize) -> String {
    crate::chat::shorten(text, longest).to_owned()
}

/// The name a client asks something under, which it is told again with the answer.
fn name(text: &str) -> String {
    let text: String = text
        .chars()
        .filter(|sign| !sign.is_ascii_control())
        .collect();
    crate::chat::shorten(text.trim_matches(|sign| sign <= ' '), LONGEST_NAME).to_owned()
}
