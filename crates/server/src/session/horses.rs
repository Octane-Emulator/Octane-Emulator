//! What a client may ask about a horse.

use polaris_game::{ItemId, PetId};
use polaris_protocol::{Header, PacketReader, ReadError};

const USE_ON: Header = Header::new(1328);
const RIDE: Header = Header::new(1036);
const UNSADDLE: Header = Header::new(186);
const OPEN_OR_CLOSE: Header = Header::new(1472);

/// Something a client asks about a horse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HorseRequest {
    /// To use a piece of furniture on it.
    Use(ItemId),
    /// To get on it, or off the one they are on. The client says which of the two, which counts for nothing.
    Ride,
    /// To take its saddle off.
    Unsaddle,
    /// To let anybody ride it, or nobody but its owner any more.
    OpenOrClose,
}

impl HorseRequest {
    /// Reads a request, and about which horse it is. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<(PetId, Self)>, ReadError> {
        let request = match header {
            USE_ON => Self::Use(ItemId::new(body.read_i32()?)),
            RIDE => Self::Ride,
            UNSADDLE => Self::Unsaddle,
            OPEN_OR_CLOSE => Self::OpenOrClose,
            _ => return Ok(None),
        };
        Ok(Some((PetId::new(body.read_i32()?), request)))
    }
}
