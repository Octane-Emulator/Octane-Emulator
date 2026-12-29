//! What a client may ask about the effects somebody has.

use std::time::Duration;

use octane_protocol::{Header, PacketReader, ReadError};

const BEGIN: Header = Header::new(2959);
const WEAR: Header = Header::new(1752);

/// How long a client has to wait before it asks the same again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        BEGIN | WEAR => Some(Duration::from_millis(250)),
        _ => None,
    }
}

/// Something a client asks about an effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectRequest {
    /// To have it begin to run out, without wearing it.
    Begin(i32),
    /// To wear it.
    Wear(i32),
    /// To wear none.
    TakeOff,
}

impl EffectRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(match header {
            BEGIN => Some(Self::Begin(body.read_i32()?)),
            WEAR => Some(match body.read_i32()? {
                effect if effect > 0 => Self::Wear(effect),
                _ => Self::TakeOff,
            }),
            _ => None,
        })
    }
}
