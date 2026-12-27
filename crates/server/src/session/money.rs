//! What a client may ask about money.

use polaris_game::ItemId;
use polaris_protocol::{Header, PacketReader, ReadError};

const PURSE: Header = Header::new(273);
const EXCHANGE: Header = Header::new(3115);

/// Something a client asks about money.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoneyRequest {
    /// How much somebody has.
    Purse,
    /// Somebody gives up something that stands in the room for what it is worth.
    Exchange(ItemId),
}

impl MoneyRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(match header {
            PURSE => Some(Self::Purse),
            EXCHANGE => Some(Self::Exchange(ItemId::new(body.read_i32()?))),
            _ => None,
        })
    }
}
