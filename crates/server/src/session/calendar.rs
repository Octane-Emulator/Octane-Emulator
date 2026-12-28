//! What a client asks of a calendar.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

const OPEN_DOOR: Header = Header::new(2257);
const OFFER_OF_THE_DAY: Header = Header::new(3257);
const FORCE_DOOR: Header = Header::new(3889);

/// How long a client has to wait before it asks the same again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        OFFER_OF_THE_DAY => Some(Duration::from_secs(1)),
        _ => None,
    }
}

/// Something a client asks of a calendar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CalendarRequest {
    /// Somebody opens a door.
    Open {
        /// Of the calendar that is called this.
        campaign: String,
        /// Which, counted from nothing.
        day: i32,
        /// Whether they want it open at another time than it is.
        is_forced: bool,
    },
    /// The offer of the shop that is held out today.
    OfferOfTheDay,
}

impl CalendarRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            OPEN_DOOR | FORCE_DOOR => Self::Open {
                campaign: body.read_string()?.into_owned(),
                day: body.read_i32()?,
                is_forced: header == FORCE_DOOR,
            },
            OFFER_OF_THE_DAY => Self::OfferOfTheDay,
            _ => return Ok(None),
        }))
    }
}
