//! What a client asks about events in rooms.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::event::Wish;

const BUY: Header = Header::new(777);
const LIST_PLACES: Header = Header::new(1075);
const END: Header = Header::new(2725);
const CHANGE: Header = Header::new(3991);

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        END => Some(Duration::from_millis(500)),
        _ => None,
    }
}

/// Something about events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventRequest {
    /// Somebody wants to know where they can have one.
    ListPlaces,
    /// Somebody buys one.
    Buy(Box<Wish>),
    /// Somebody changes what is said of one.
    Change {
        /// Where it is on.
        room: i32,
        /// What it is to be called.
        title: String,
        /// What is to be said of it.
        text: String,
    },
    /// Somebody ends the one in this room.
    End(i32),
}

impl EventRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            LIST_PLACES => Self::ListPlaces,
            BUY => {
                let (page, offer, room) = (body.read_i32()?, body.read_i32()?, body.read_i32()?);
                let title = body.read_string()?.into_owned();
                // Whether it is to go on for longer, which the hotel knows.
                body.read_bool()?;
                Self::Buy(Box::new(Wish {
                    page,
                    offer,
                    room,
                    title,
                    text: body.read_string()?.into_owned(),
                    category: body.read_i32()?,
                }))
            }
            CHANGE => Self::Change {
                room: body.read_i32()?,
                title: body.read_string()?.into_owned(),
                text: body.read_string()?.into_owned(),
            },
            END => Self::End(body.read_i32()?),
            _ => return Ok(None),
        }))
    }
}
