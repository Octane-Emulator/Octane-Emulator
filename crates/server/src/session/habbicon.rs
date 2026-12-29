//! What clients ask of habbicons.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::habbicon::{CATEGORY, Deed, MOST_SEEN};

const HOLD_UP: Header = Header::new(9417);
const SHOP: Header = Header::new(9460);
const ONE: Header = Header::new(9461);
const BUY: Header = Header::new(9462);
const BUY_COLLECTION: Header = Header::new(9463);
const CLAIM: Header = Header::new(9464);
const LIKE: Header = Header::new(9465);
const UNLIKE: Header = Header::new(9466);
const SEEN_ALL: Header = Header::new(3493);
const SEEN: Header = Header::new(2343);

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        HOLD_UP => Some(Duration::from_secs(1)),
        _ => None,
    }
}

/// Something about habbicons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HabbiconRequest {
    /// Somebody holds one up over their head.
    HoldUp(i32),
    /// They want to see all there is.
    Shop,
    /// They want to know about one.
    One(i32),
    /// They want to do this with one, or with a collection.
    Do(Deed, i32),
    /// They have seen these, or all of them if none is named.
    Seen(Vec<i32>),
    /// They have seen new things of another sort, which nobody keeps count of.
    SeenOther,
}

impl HabbiconRequest {
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            HOLD_UP => Self::HoldUp(body.read_i32()?),
            SHOP => Self::Shop,
            ONE => Self::One(body.read_i32()?),
            BUY => Self::Do(Deed::Buy, body.read_i32()?),
            BUY_COLLECTION => Self::Do(Deed::BuyCollection, body.read_i32()?),
            CLAIM => Self::Do(Deed::Claim, body.read_i32()?),
            LIKE => Self::Do(Deed::Like, body.read_i32()?),
            UNLIKE => Self::Do(Deed::Unlike, body.read_i32()?),
            SEEN_ALL if body.read_i32()? == CATEGORY => Self::Seen(Vec::new()),
            SEEN_ALL => Self::SeenOther,
            SEEN => {
                let (category, count) = (body.read_i32()?, body.read_i32()?);
                if category != CATEGORY || !(1..=MOST_SEEN).contains(&count) {
                    return Ok(Some(Self::SeenOther));
                }
                let mut ids = Vec::new();
                for _ in 0..count {
                    // A list that breaks off is no list.
                    let Ok(id) = body.read_i32() else {
                        return Ok(Some(Self::SeenOther));
                    };
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
                Self::Seen(ids)
            }
            _ => return Ok(None),
        }))
    }
}
