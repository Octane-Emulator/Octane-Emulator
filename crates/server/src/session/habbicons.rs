//! What a client asks about habbicons, and about what is new.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::habbicon::Deed;

const SEEN: Header = Header::new(2343);
const SEEN_ALL: Header = Header::new(3493);
const SHOW: Header = Header::new(9417);
const SHOP: Header = Header::new(9460);
const ONE: Header = Header::new(9461);
const BUY: Header = Header::new(9462);
const BUY_ALL: Header = Header::new(9463);
const CLAIM: Header = Header::new(9464);
const FAVOUR: Header = Header::new(9465);
const UNFAVOUR: Header = Header::new(9466);

/// How many things can be looked at in one packet.
const MOST_SEEN: i32 = 1000;

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        SHOW => Some(Duration::from_secs(1)),
        _ => None,
    }
}

/// Something a client asks about habbicons, or says of what is new.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HabbiconRequest {
    /// It wants to know all there are.
    Shop,
    /// It wants to know this one.
    One(i32),
    /// Somebody wants something done about theirs.
    Do(Deed),
    /// Somebody wants to show one over their head.
    Show(i32),
    /// Somebody has looked at these new things of a kind, by the client's number for it. `None` is all of that kind.
    Seen(i32, Option<Vec<i32>>),
}

impl HabbiconRequest {
    /// Reads a request. `None` is one for something else, or one that nothing comes of.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            SHOP => Self::Shop,
            ONE => Self::One(body.read_i32()?),
            BUY => Self::Do(Deed::Buy(body.read_i32()?)),
            BUY_ALL => Self::Do(Deed::BuyAll(body.read_i32()?)),
            CLAIM => Self::Do(Deed::Claim(body.read_i32()?)),
            FAVOUR => Self::Do(Deed::Favour(body.read_i32()?)),
            UNFAVOUR => Self::Do(Deed::Unfavour(body.read_i32()?)),
            SHOW => Self::Show(body.read_i32()?),
            SEEN => {
                let (kind, count) = (body.read_i32()?, body.read_i32()?);
                if !(1..=MOST_SEEN).contains(&count) {
                    return Ok(None);
                }
                let mut which = (0..count)
                    .map(|_| body.read_i32())
                    .collect::<Result<Vec<_>, _>>()?;
                which.sort_unstable();
                which.dedup();
                Self::Seen(kind, Some(which))
            }
            SEEN_ALL => Self::Seen(body.read_i32()?, None),
            _ => return Ok(None),
        }))
    }
}
