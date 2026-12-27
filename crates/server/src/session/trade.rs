//! What a client may ask of somebody who trades.

use polaris_game::ItemId;
use polaris_protocol::{Header, PacketReader, ReadError};

use crate::trade::MOST_OFFERED;

const OFFER_MANY: Header = Header::new(1263);
const RECONSIDER: Header = Header::new(1444);
const BEGIN: Header = Header::new(1481);
const CALL_OFF: Header = Header::new(2341);
const CLOSE: Header = Header::new(2551);
const CONFIRM: Header = Header::new(2760);
const OFFER: Header = Header::new(3107);
const TAKE_BACK: Header = Header::new(3845);
const ACCEPT: Header = Header::new(3863);

/// Something somebody who trades does, or who wants to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TradeRequest {
    /// Begin a trade with whoever goes by this number in the room.
    Begin(i32),
    /// Put these on the table.
    Offer(Vec<ItemId>),
    /// Take something off it.
    TakeBack(ItemId),
    /// Accept what is on it, or not any more.
    Accept(bool),
    /// Say so once more.
    Confirm,
    /// Call it off.
    CallOff,
}

impl TradeRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            BEGIN => Self::Begin(body.read_i32()?),
            OFFER => Self::Offer(vec![ItemId::new(body.read_i32()?)]),
            OFFER_MANY => Self::Offer(many(body)?),
            TAKE_BACK => Self::TakeBack(ItemId::new(body.read_i32()?)),
            ACCEPT => Self::Accept(true),
            RECONSIDER => Self::Accept(false),
            CONFIRM => Self::Confirm,
            CALL_OFF | CLOSE => Self::CallOff,
            _ => return Ok(None),
        }))
    }
}

/// Many things at once. Nothing is offered when there are too many, or any of them is there twice.
fn many(body: &mut PacketReader<'_>) -> Result<Vec<ItemId>, ReadError> {
    let count = usize::try_from(body.read_i32()?).unwrap_or(0);
    if count > MOST_OFFERED {
        return Ok(Vec::new());
    }
    let mut items = Vec::with_capacity(count);
    for _ in 0..count {
        items.push(body.read_i32()?);
    }
    let mut numbers = items.clone();
    numbers.sort_unstable();
    let is_sound = numbers.first().is_none_or(|&least| least > 0)
        && numbers.is_sorted_by(|one, two| one < two);
    Ok(if is_sound {
        items.into_iter().map(ItemId::new).collect()
    } else {
        Vec::new()
    })
}
