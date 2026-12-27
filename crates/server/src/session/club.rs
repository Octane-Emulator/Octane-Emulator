//! What a client may ask of the clubs.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

const STAY: Header = Header::new(352);
const GIFTS: Header = Header::new(487);
const CENTRE: Header = Header::new(869);
const CHOOSE: Header = Header::new(2276);
const DEAL: Header = Header::new(2462);
const STANDING: Header = Header::new(3166);
const PLANS: Header = Header::new(3285);
const TAKE_DEAL: Header = Header::new(3407);

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        STAY | TAKE_DEAL => Some(Duration::from_secs(1)),
        _ => None,
    }
}

/// Something a client wants of a club.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClubRequest {
    /// How somebody stands with the club of this name.
    Standing(String),
    /// What there is in this window of its for offers.
    Plans(i32),
    /// Whether there is something cheaper for somebody whose time is nearly over.
    Deal,
    /// What it costs to stay in the club.
    Stay,
    /// Which gifts there are to choose from.
    Gifts,
    /// Somebody chooses the gift of this name.
    Choose(String),
    /// What somebody is due on the next payday.
    Centre,
    /// Somebody takes this offer to stay in it.
    TakeDeal(i32),
}

impl ClubRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            STANDING => Self::Standing(body.read_string()?.into_owned()),
            PLANS => Self::Plans(body.read_i32()?),
            GIFTS => Self::Gifts,
            CHOOSE => Self::Choose(body.read_string()?.into_owned()),
            CENTRE => Self::Centre,
            DEAL => Self::Deal,
            STAY => Self::Stay,
            TAKE_DEAL => Self::TakeDeal(body.read_i32()?),
            _ => return Ok(None),
        }))
    }
}
