//! What a client may ask at the door of a room, on either side of it.

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::room::line::Aim;

const ANSWER: Header = Header::new(1644);
const SWITCH_LINE: Header = Header::new(3093);

/// Something a client asks at the door of a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DoorRequest {
    /// Somebody inside answers the bell.
    Answer {
        /// Who has rung it.
        name: String,
        /// Whether they may come in.
        opens: bool,
    },
    /// Somebody in line waits for something else.
    SwitchLine(Aim),
}

impl DoorRequest {
    /// Reads a request. `None` is one for something else, or one that nothing comes of.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(match header {
            ANSWER => Some(Self::Answer {
                name: body.read_string()?.into_owned(),
                opens: body.read_bool()?,
            }),
            SWITCH_LINE => Aim::from_wire(body.read_i32()?).map(Self::SwitchLine),
            _ => None,
        })
    }
}
