//! What a client asks of the protection of a room from raids.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::raid::{Guard, Wish};

const SAVE: Header = Header::new(2170);
const LOOK: Header = Header::new(2394);

/// How long a client has to wait before it asks the same again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        SAVE | LOOK => Some(Duration::from_millis(500)),
        _ => None,
    }
}

/// Something a client asks of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RaidRequest {
    /// How a room is protected.
    Look(i32),
    /// Somebody has a room protected like this, and has said whether they mean it.
    Protect(i32, Wish, bool),
}

impl RaidRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            LOOK => Self::Look(body.read_i32()?),
            SAVE => {
                let room = body.read_i32()?;
                let is_on = body.read_bool()?;
                let sensitivity = body.read_i32()?;
                let action = body.read_i32()?;
                let guard = Guard {
                    is_on,
                    sensitivity,
                    bans: action == 1,
                    bans_for: body.read_i32()?,
                    keeps_out: body.read_bool()?,
                    keeps_out_for: body.read_i32()?,
                    keeps_out_from: body.read_i32()?,
                };
                Self::Protect(room, Wish { guard, action }, body.read_bool()?)
            }
            _ => return Ok(None),
        }))
    }
}
