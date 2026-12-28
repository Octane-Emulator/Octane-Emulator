//! What a client may ask of a chest.

use std::time::Duration;

use polaris_game::furniture::chest::{Access, Alerts, Lock, Plan, Preview, Watch};
use polaris_game::{ChestWish, ItemId, Wanted};
use polaris_protocol::{Header, PacketReader, ReadError};

use crate::chest::counter::MOST_OFFERED;

const TAKE_COINS: Header = Header::new(9314);
const ARRANGE: Header = Header::new(9315);
const ALERT: Header = Header::new(9316);
const ENLARGE: Header = Header::new(9317);
const READ: Header = Header::new(9318);
const TAKE_FURNITURE: Header = Header::new(9320);
const FILL: Header = Header::new(9324);
const TAKE_EVERYTHING: Header = Header::new(9326);
const LOOK: Header = Header::new(9327);
const LOG: Header = Header::new(9328);
const LOCK_ALL: Header = Header::new(9329);
const DETAILS: Header = Header::new(9334);
const OFFER: Header = Header::new(9335);
const AGREE: Header = Header::new(9336);
const CALL_OFF: Header = Header::new(9337);
const LOCK: Header = Header::new(9338);
const LEAVE: Header = Header::new(9339);

/// How much furniture comes out of a chest at once at most, unless it is everything.
const MOST_TAKEN: i32 = 1_000;

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    let pause = match header {
        OFFER => 100,
        TAKE_COINS | TAKE_FURNITURE | LOOK | DETAILS | AGREE | CALL_OFF | LEAVE => 250,
        ARRANGE | ALERT | ENLARGE | READ | TAKE_EVERYTHING | LOG | LOCK_ALL | LOCK => 500,
        _ => return None,
    };
    Some(Duration::from_millis(pause))
}

/// Something a client asks of a chest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChestRequest {
    /// Somebody wants something with one.
    Wish(ItemId, ChestWish),
    /// Somebody locks chests, or unlocks theirs: whether they are to be locked, and whether those of everybody.
    LockAll(bool, bool),
    /// Somebody wants to read what was done with the chests of a room: how much there is on a page, which page, what it is
    /// about, and which chest.
    Log((i32, i32, i32), ItemId),
    /// Somebody wants to know everything about one thing that was done.
    Details(i32),
    /// Somebody who puts something in a chest puts these on the table.
    Offer(Vec<ItemId>),
    /// They take them off it.
    TakeBack(Vec<ItemId>),
    /// They agree to what is on it.
    Agree,
    /// They say so once more.
    Confirm,
    /// They call it off.
    CallOff,
}

impl ChestRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        let request = match header {
            LOCK_ALL => Self::LockAll(body.read_bool()?, body.read_bool()?),
            LOG => {
                let page = (body.read_i32()?, body.read_i32()?, body.read_i32()?);
                let chest = if body.remaining() >= 4 {
                    body.read_i32()?
                } else {
                    0
                };
                Self::Log(page, ItemId::new(chest))
            }
            DETAILS => Self::Details(body.read_i32()?),
            OFFER => {
                let is_back = body.read_bool()?;
                let items = many(body)?;
                if is_back {
                    Self::TakeBack(items)
                } else {
                    Self::Offer(items)
                }
            }
            AGREE if body.read_bool()? => Self::Confirm,
            AGREE => Self::Agree,
            CALL_OFF => Self::CallOff,
            _ => return wish(header, body),
        };
        Ok(Some(request))
    }
}

/// What somebody wants with one chest, whose number comes first.
fn wish(header: Header, body: &mut PacketReader<'_>) -> Result<Option<ChestRequest>, ReadError> {
    let mut chest = || Ok(ItemId::new(body.read_i32()?));
    let chest = match header {
        TAKE_COINS | ARRANGE | ALERT | ENLARGE | READ | TAKE_FURNITURE | FILL | TAKE_EVERYTHING
        | LOOK | LOCK | LEAVE => chest()?,
        _ => return Ok(None),
    };
    let wish = match header {
        TAKE_COINS => match body.read_i32()? {
            ..=0 => return Ok(None),
            coins => ChestWish::Take(Wanted::Coins(coins)),
        },
        TAKE_FURNITURE => ChestWish::Take(Wanted::Furniture {
            is_wall: body.read_bool()?,
            sprite: body.read_i32()?,
            poster: body.read_string()?.into_owned(),
            count: match body.read_i32()? {
                ..0 => MOST_TAKEN,
                count => count.min(MOST_TAKEN),
            },
        }),
        TAKE_EVERYTHING => ChestWish::Take(Wanted::Everything),
        ARRANGE => ChestWish::Arrange(Box::new(plan(body)?), None),
        ALERT => {
            let mode = body.read_i32()?;
            let mut wanted = [false; 5];
            for is_wanted in &mut wanted {
                *is_wanted = body.read_bool()?;
            }
            if !(0..=1).contains(&mode) {
                return Ok(None);
            }
            ChestWish::Alert(Alerts::new(wanted, Watch::of(mode)))
        }
        ENLARGE => ChestWish::Enlarge(body.read_i32()?),
        READ => ChestWish::Read,
        FILL => ChestWish::Fill,
        LOOK => ChestWish::Look,
        LOCK => {
            let lock = Lock {
                is_locked: body.read_bool()?,
                locks_itself: body.read_bool()?,
            };
            ChestWish::Lock(lock, body.read_i32()?)
        }
        _ => ChestWish::Leave,
    };
    Ok(Some(ChestRequest::Wish(chest, wish)))
}

fn plan(body: &mut PacketReader<'_>) -> Result<Plan, ReadError> {
    let mut plan = Plan {
        name: body.read_string()?.into_owned(),
        description: body.read_string()?.into_owned(),
        access: Access {
            everybody_looks: body.read_bool()?,
            everybody_gives: body.read_bool()?,
        },
        lid: body.read_i32()?,
        preview: Preview::of(body.read_i32()?, body.read_i32()?),
        answers_wired: body.read_bool()?,
    };
    plan.shorten();
    Ok(plan)
}

/// Many things at once, but no more than fit on a table.
fn many(body: &mut PacketReader<'_>) -> Result<Vec<ItemId>, ReadError> {
    let count = usize::try_from(body.read_i32()?).unwrap_or(0);
    let items = (0..count.min(MOST_OFFERED)).map(|_| body.read_i32().map(ItemId::new));
    items.collect()
}
