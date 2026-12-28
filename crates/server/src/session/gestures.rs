//! What a client asks for that others see somebody do.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

const TAGS: Header = Header::new(17);
const SIGN: Header = Header::new(1975);
const DANCE: Header = Header::new(2080);
const ACT: Header = Header::new(2456);
const RESPECT: Header = Header::new(2694);
const REPLENISH: Header = Header::new(3728);
const SETTLE: Header = Header::new(2235);

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        RESPECT => Some(Duration::from_millis(250)),
        _ => None,
    }
}

/// Something somebody does for the others to see. Every number is the client's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GestureRequest {
    /// They dance, or stop.
    Dance(i32),
    /// They wave, say, or fall asleep.
    Act(i32),
    /// They hold up a sign.
    Sign(i32),
    /// They sit down where they are, or get up.
    Settle(bool),
    /// They respect this user.
    Respect(i32),
    /// They want to have their respects back, for what that costs.
    Replenish,
    /// They want to know what whoever goes by this number says of themselves.
    Tags(i32),
}

impl GestureRequest {
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            DANCE => Self::Dance(body.read_i32()?),
            ACT => Self::Act(body.read_i32()?),
            SIGN => Self::Sign(body.read_i32()?),
            RESPECT => Self::Respect(body.read_i32()?),
            REPLENISH => Self::Replenish,
            SETTLE => Self::Settle(body.read_i32()? != 0),
            TAGS => Self::Tags(body.read_i32()?),
            _ => return Ok(None),
        }))
    }
}
