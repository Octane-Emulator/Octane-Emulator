//! What a client asks about badges.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::insignia::PLACES;

const WEAR: Header = Header::new(644);
const WORN: Header = Header::new(2091);
const ALL: Header = Header::new(2769);
const ONE: Header = Header::new(2895);
const THROW_AWAY: Header = Header::new(10_031);

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        WEAR => Some(Duration::from_millis(250)),
        THROW_AWAY => Some(Duration::from_millis(500)),
        _ => None,
    }
}

/// Something about badges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InsigniaRequest {
    /// Somebody wants to see all of theirs.
    All,
    /// Somebody wears these at these places, and no other. `None` is a choice that cannot be made.
    Wear(Option<Vec<(i32, String)>>),
    /// Somebody wants to know what this user wears.
    Worn(i32),
    /// Somebody wants to know how rare this one is.
    One(String),
    /// Somebody does away with this one.
    ThrowAway(String),
}

impl InsigniaRequest {
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            ALL => Self::All,
            WEAR => Self::Wear(choice(body)?),
            WORN => Self::Worn(body.read_i32()?),
            ONE => Self::One(body.read_string()?.into_owned()),
            THROW_AWAY => Self::ThrowAway(body.read_string()?.into_owned()),
            _ => return Ok(None),
        }))
    }
}

fn choice(body: &mut PacketReader<'_>) -> Result<Option<Vec<(i32, String)>>, ReadError> {
    let mut choice = Vec::new();
    for _ in 0..PLACES {
        let place = body.read_i32()?;
        if !(1..=PLACES).contains(&place) {
            return Ok(None);
        }
        let code = body.read_string()?;
        if !code.is_empty() {
            choice.push((place, code.into_owned()));
        }
    }
    Ok(Some(choice))
}
