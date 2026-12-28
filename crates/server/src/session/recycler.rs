//! What a client asks of the recycler.

use polaris_game::ItemId;
use polaris_protocol::{Header, PacketReader, ReadError};

const PRIZES: Header = Header::new(398);
const STATE: Header = Header::new(1342);
const RECYCLE: Header = Header::new(2771);

/// How many things a recycler takes at once at most.
const MOST: usize = 12;

/// Something a client asks of the recycler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecyclerRequest {
    /// What there is to win.
    Prizes,
    /// Whether somebody can use it.
    State,
    /// Somebody gives these. There is nothing when it was more than it ever takes, or they did not follow.
    Recycle(Vec<ItemId>),
}

impl RecyclerRequest {
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            PRIZES => Self::Prizes,
            STATE => Self::State,
            RECYCLE => {
                let count = usize::try_from(body.read_i32()?).unwrap_or(0);
                if count > MOST || count.saturating_mul(4) > body.remaining() {
                    return Ok(Some(Self::Recycle(Vec::new())));
                }
                let items = (0..count).map(|_| body.read_i32().map(ItemId::new));
                Self::Recycle(items.collect::<Result<_, _>>()?)
            }
            _ => return Ok(None),
        }))
    }
}
