//! What a client may ask of furniture other than to use it.

use std::time::Duration;

use polaris_game::{Handling, ItemId};
use polaris_protocol::{Header, PacketReader, ReadError};

const PUT_DICE_BACK: Header = Header::new(1533);
const ROLL_DICE: Header = Header::new(1990);
const SPIN_WHEEL: Header = Header::new(2144);
const PASS_THROUGH: Header = Header::new(2765);
const SHUFFLE: Header = Header::new(3617);

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        ROLL_DICE | SPIN_WHEEL | PASS_THROUGH => Some(Duration::from_millis(100)),
        SHUFFLE => Some(Duration::from_millis(500)),
        _ => None,
    }
}

/// Something a client asks of a piece of furniture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FurnitureRequest {
    /// Somebody does something with it.
    Handle(ItemId, Handling),
}

impl FurnitureRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        let handling = match header {
            ROLL_DICE => Handling::Roll,
            PUT_DICE_BACK => Handling::PutBack,
            SPIN_WHEEL => Handling::Spin,
            PASS_THROUGH => Handling::PassThrough,
            // The state it is in follows, which the hotel knows.
            SHUFFLE => Handling::Shuffle,
            _ => return Ok(None),
        };
        Ok(Some(Self::Handle(ItemId::new(body.read_i32()?), handling)))
    }
}
