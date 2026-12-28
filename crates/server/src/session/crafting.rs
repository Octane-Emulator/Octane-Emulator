//! What a client asks at a table that things are made on.

use polaris_game::{Craft, ItemId};
use polaris_protocol::{Header, PacketReader, ReadError};

const LOOK: Header = Header::new(1173);
const WEIGH: Header = Header::new(3086);
const READ_RECIPE: Header = Header::new(633);
const MAKE: Header = Header::new(3591);
const TRY: Header = Header::new(1251);

/// How many things can lie on a table.
const MOST_LAID: usize = 50;

/// Something a client asks at a table that things are made on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CraftRequest {
    /// Somebody wants something at this one.
    At(ItemId, Craft),
    /// Somebody wants to know what something of this name is made of.
    Read(String),
    /// Somebody has laid nothing on the table, or more than it holds, and wants something made of that.
    Overloaded,
    /// Somebody has laid more on the table than it holds, and wants to know what may come of it.
    Nothing,
}

/// The things on a table. `None` when it holds no such number, or they do not follow.
fn laid(body: &mut PacketReader<'_>) -> Result<Option<Vec<ItemId>>, ReadError> {
    let count = usize::try_from(body.read_i32()?).ok();
    let fits = |&count: &usize| count <= MOST_LAID && count.saturating_mul(4) <= body.remaining();
    let Some(count) = count.filter(fits) else {
        return Ok(None);
    };
    let items = (0..count).map(|_| body.read_i32().map(ItemId::new));
    items.collect::<Result<_, _>>().map(Some)
}

impl CraftRequest {
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            LOOK => Self::At(ItemId::new(body.read_i32()?), Craft::Look),
            WEIGH => {
                let altar = ItemId::new(body.read_i32()?);
                laid(body)?.map_or(Self::Nothing, |laid| Self::At(altar, Craft::Weigh(laid)))
            }
            READ_RECIPE => Self::Read(body.read_string()?.into_owned()),
            MAKE => {
                let altar = ItemId::new(body.read_i32()?);
                Self::At(altar, Craft::Make(body.read_string()?.into_owned()))
            }
            TRY => {
                let altar = ItemId::new(body.read_i32()?);
                let laid = laid(body)?.filter(|laid| !laid.is_empty());
                laid.map_or(Self::Overloaded, |laid| Self::At(altar, Craft::Try(laid)))
            }
            _ => return Ok(None),
        }))
    }
}
