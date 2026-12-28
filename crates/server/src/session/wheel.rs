//! What a client asks about the wheel of fortune.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::wheel::{MOST_SLICES, Slice};

const OPEN: Header = Header::new(9301);
const SPIN: Header = Header::new(9302);
const BUY: Header = Header::new(9303);
const SLICES: Header = Header::new(9304);
const PUT: Header = Header::new(9305);

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    let milliseconds = match header {
        OPEN | SLICES => 500,
        SPIN => 1500,
        BUY | PUT => 1000,
        _ => return None,
    };
    Some(Duration::from_millis(milliseconds))
}

/// Something a client asks about the wheel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WheelRequest {
    /// Somebody wants to see it.
    Open,
    /// Somebody spins it.
    Spin,
    /// Somebody pays to spin it once more.
    Buy,
    /// Somebody who looks after it wants to know what is on it.
    Slices,
    /// They want these on it and nothing else. `None` when that is nothing, or more than there may be.
    Put(Option<Vec<Slice>>),
}

impl WheelRequest {
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            OPEN => Self::Open,
            SPIN => Self::Spin,
            BUY => Self::Buy,
            SLICES => Self::Slices,
            PUT => {
                let count = body.read_i32()?;
                if !(1..=MOST_SLICES).contains(&count) {
                    return Ok(Some(Self::Put(None)));
                }
                let slices = (0..count).map(|_| slice(body));
                Self::Put(Some(slices.collect::<Result<_, _>>()?))
            }
            _ => return Ok(None),
        }))
    }
}

fn slice(body: &mut PacketReader<'_>) -> Result<Slice, ReadError> {
    let slice = Slice {
        id: body.read_i32()?,
        kind: body.read_string()?.into_owned(),
        value: body.read_string()?.into_owned(),
        amount: body.read_i32()?,
        currency: body.read_i32()?,
        weight: body.read_i32()?,
        label: body.read_string()?.into_owned(),
    };
    Ok(slice.checked())
}
