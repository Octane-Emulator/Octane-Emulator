//! What a client asks about what names are dressed up with.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::finery::records::Wearing;
use crate::finery::rules::Wish;

const PREFIXES: Header = Header::new(7011);
const WEAR_PREFIX: Header = Header::new(7012);
const DROP_PREFIX: Header = Header::new(7013);
const MAKE_UP: Header = Header::new(7014);
const EVERYTHING: Header = Header::new(7015);
const BUY_ICON: Header = Header::new(7016);
const WEAR_ICON: Header = Header::new(7017);
const BUY_PREFIX: Header = Header::new(7018);
const ORDER: Header = Header::new(7019);

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        PREFIXES | DROP_PREFIX | MAKE_UP | BUY_ICON | BUY_PREFIX => {
            Some(Duration::from_millis(500))
        }
        WEAR_PREFIX | ORDER => Some(Duration::from_secs(1)),
        _ => None,
    }
}

/// Something about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FineryRequest {
    /// Somebody wants to see the texts they have.
    Prefixes,
    /// Somebody wants to see all there is.
    Everything,
    /// Somebody wears something of theirs.
    Wear(Wearing),
    /// Somebody wants to be rid of this text.
    Drop(i32),
    /// Somebody wants a text they have made up.
    MakeUp(Wish),
    /// Somebody wants the text of this offer.
    BuyPrefix(i32),
    /// Somebody wants this icon.
    BuyIcon(String),
}

impl FineryRequest {
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            PREFIXES => Self::Prefixes,
            EVERYTHING => Self::Everything,
            WEAR_PREFIX => Self::Wear(Wearing::Prefix(body.read_i32()?)),
            WEAR_ICON => Self::Wear(Wearing::Icon(body.read_i32()?)),
            ORDER => Self::Wear(Wearing::Order(body.read_string()?.into_owned())),
            DROP_PREFIX => Self::Drop(body.read_i32()?),
            BUY_PREFIX => Self::BuyPrefix(body.read_i32()?),
            BUY_ICON => Self::BuyIcon(body.read_string()?.into_owned()),
            MAKE_UP => Self::MakeUp(Wish {
                text: body.read_string()?.into_owned(),
                colour: body.read_string()?.into_owned(),
                icon: body.read_string()?.into_owned(),
                effect: body.read_string()?.into_owned(),
                font: body.read_string()?.into_owned(),
            }),
            _ => return Ok(None),
        }))
    }
}
