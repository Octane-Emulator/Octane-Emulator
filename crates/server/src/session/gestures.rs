//! What a client says its user does: wave, dance, hold up a sign, sit down.

use polaris_game::Gesture;
use polaris_protocol::{Header, PacketReader, ReadError};

const TAGS: Header = Header::new(17);
const SIGN: Header = Header::new(1975);
const DANCE: Header = Header::new(2080);
const POSTURE: Header = Header::new(2235);
const ACT: Header = Header::new(2456);

/// Something about what people in a room do, or are called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GestureRequest {
    /// They do something. `None` is something there is none of.
    Do(Option<Gesture>),
    /// They want to know the tags of whoever goes by this number.
    Tags(i32),
}

impl GestureRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            TAGS => Self::Tags(body.read_i32()?),
            SIGN => Self::Do(Gesture::sign(body.read_i32()?)),
            DANCE => Self::Do(Gesture::dance(body.read_i32()?)),
            POSTURE => Self::Do(Some(Gesture::Rest {
                sits: body.read_i32()? != 0,
            })),
            ACT => Self::Do(Gesture::act(body.read_i32()?)),
            _ => return Ok(None),
        }))
    }
}
