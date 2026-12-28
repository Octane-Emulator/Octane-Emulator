//! What a client asks of the builders' club.

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::lending::packet::Aim;

const PLACE_ON_WALL: Header = Header::new(462);
const PLACE: Header = Header::new(1051);
const COUNT: Header = Header::new(2529);

/// Something somebody would like to put down on loan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoanWish {
    /// The page of the shop it is on.
    pub page: i32,
    /// Which offer it is.
    pub offer: i32,
    /// The state they would like it in.
    pub details: String,
    /// Where it is to be.
    pub aim: Aim,
    /// Whether they know that their room is hidden for it.
    pub is_sure: bool,
}

/// Something a client asks of the club.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LendingRequest {
    /// How much somebody has on loan, and may have.
    Count,
    /// Somebody would like to put something down.
    Place(LoanWish),
}

/// Drops all but the last two bytes of a number, as the emulator does with where something is to stand.
fn short(number: i32) -> i32 {
    let [.., high, low] = number.to_be_bytes();
    i16::from_be_bytes([high, low]).into()
}

impl LendingRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        if header == COUNT {
            return Ok(Some(Self::Count));
        }
        if header != PLACE && header != PLACE_ON_WALL {
            return Ok(None);
        }
        let (page, offer) = (body.read_i32()?, body.read_i32()?);
        let details = body.read_string()?.into_owned();
        let aim = if header == PLACE {
            let (x, y) = (short(body.read_i32()?), short(body.read_i32()?));
            Aim::Floor(x, y, body.read_i32()?)
        } else {
            Aim::Wall(body.read_string()?.into_owned())
        };
        Ok(Some(Self::Place(LoanWish {
            page,
            offer,
            details,
            aim,
            is_sure: body.read_bool()?,
        })))
    }
}
