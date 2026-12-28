//! What a client asks for that draws a floor plan.

use std::time::Duration;

use polaris_game::Redrawing;
use polaris_protocol::{Header, PacketReader, ReadError};

const SAVE: Header = Header::new(875);
const SQUARES: Header = Header::new(1687);
const DOOR: Header = Header::new(3559);

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        SAVE => Some(Duration::from_millis(500)),
        _ => None,
    }
}

/// Something about the floor plan of the room somebody is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrawingRequest {
    /// The room is to have this one.
    Save(Box<Redrawing>),
    /// They want to know where there is furniture.
    Squares,
    /// They want to know where the door is, and how thick everything.
    Door,
}

impl DrawingRequest {
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            SAVE => Self::Save(Box::new(Redrawing {
                map: body.read_string()?.into_owned(),
                door: (body.read_i32()?, body.read_i32()?),
                direction: body.read_i32()?,
                walls: body.read_i32()?,
                floor: body.read_i32()?,
                // What older clients leave out.
                height: if body.remaining() >= 4 {
                    body.read_i32()?
                } else {
                    -1
                },
                takes_out: body.remaining() >= 1 && body.read_bool()?,
            })),
            SQUARES => Self::Squares,
            DOOR => Self::Door,
            _ => return Ok(None),
        }))
    }
}
