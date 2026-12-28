//! What a client asks about somebody's look, their motto and their wardrobe.

use std::time::Duration;

use polaris_game::room::profile::Gender;
use polaris_protocol::{Header, PacketReader, ReadError};

use crate::looks::Look;

const KEEP: Header = Header::new(800);
const MOTTO: Header = Header::new(2228);
const WEAR: Header = Header::new(2730);
const WARDROBE: Header = Header::new(2742);

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        KEEP | MOTTO | WEAR => Some(Duration::from_millis(500)),
        _ => None,
    }
}

/// Something about what somebody is like.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LooksRequest {
    /// They say this of themselves.
    Motto(String),
    /// They look like this.
    Wear(Gender, String),
    /// They are to be drawn as something there is not.
    Odd(String),
    /// They want to see the looks they keep.
    Wardrobe,
    /// They keep this look, or one that there is not.
    Keep(Option<Look>),
}

fn gender(letter: &str) -> Option<Gender> {
    match letter {
        "M" => Some(Gender::Male),
        "F" => Some(Gender::Female),
        _ => None,
    }
}

impl LooksRequest {
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            MOTTO => Self::Motto(body.read_string()?.into_owned()),
            WEAR => {
                let letter = body.read_string()?;
                match gender(&letter) {
                    Some(gender) => Self::Wear(gender, body.read_string()?.into_owned()),
                    None => Self::Odd(letter.into_owned()),
                }
            }
            WARDROBE => Self::Wardrobe,
            KEEP => {
                let slot = body.read_i32()?;
                let figure = body.read_string()?.into_owned();
                Self::Keep(gender(&body.read_string()?).map(|gender| Look {
                    slot,
                    figure,
                    gender,
                }))
            }
            _ => return Ok(None),
        }))
    }
}
