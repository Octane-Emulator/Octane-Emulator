//! What a client asks about the soundboard.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::soundboard::{MOST, PadDraft, Pressers, SAME_PAUSE};

const PRESS: Header = Header::new(9306);
const OPEN: Header = Header::new(9307);
const SETTINGS: Header = Header::new(9340);
const VOLUME: Header = Header::new(9341);
const CATALOGUE: Header = Header::new(9342);
const PUT: Header = Header::new(9343);
const ORDER: Header = Header::new(9344);

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    let milliseconds = match header {
        PRESS | VOLUME => 250,
        SETTINGS | CATALOGUE | PUT | ORDER => 500,
        OPEN => 1000,
        _ => return None,
    };
    Some(Duration::from_millis(milliseconds))
}

/// Something a client asks about the soundboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoundRequest {
    /// Somebody presses this pad.
    Press(i32),
    /// Somebody wants these to press pads in their room.
    Open(Pressers),
    /// It wants to know which pads there are in the room.
    Settings,
    /// Somebody wants to hear pads this loud, in percent.
    Volume(i32),
    /// It wants to know every pad there is.
    Catalogue,
    /// Somebody changes a pad or makes one.
    Put(Box<PadDraft>),
    /// Somebody wants the pads in this order. `None` when that would be more than there may be.
    Order(Option<Vec<i32>>),
}

impl SoundRequest {
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            PRESS => Self::Press(body.read_i32()?),
            OPEN => Self::Open(Pressers::of(body.read_i32()?)),
            SETTINGS => Self::Settings,
            VOLUME => Self::Volume(body.read_i32()?.clamp(0, 100)),
            CATALOGUE => Self::Catalogue,
            PUT => Self::Put(Box::new(draft(body)?)),
            ORDER => {
                let count = usize::try_from(body.read_i32()?);
                let Some(count) = count.ok().filter(|&count| count <= MOST) else {
                    return Ok(Some(Self::Order(None)));
                };
                let ids = (0..count).map(|_| body.read_i32());
                Self::Order(Some(ids.collect::<Result<_, _>>()?))
            }
            _ => return Ok(None),
        }))
    }
}

/// Older clients say nothing of what the sound is known by, and others nothing of how long people wait.
fn draft(body: &mut PacketReader<'_>) -> Result<PadDraft, ReadError> {
    Ok(PadDraft {
        id: body.read_i32()?,
        name: body.read_string()?.into_owned(),
        url: body.read_string()?.into_owned(),
        rank: body.read_i32()?,
        is_on: body.read_bool()?,
        classname: if body.remaining() > 0 {
            body.read_string()?.into_owned()
        } else {
            String::new()
        },
        pause: if body.remaining() > 0 {
            body.read_i32()?
        } else {
            SAME_PAUSE
        },
    })
}
