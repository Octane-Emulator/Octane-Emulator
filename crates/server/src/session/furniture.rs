//! What a client may ask of furniture other than to use it.

use std::time::Duration;

use polaris_game::furniture::Light;
use polaris_game::{Dimming, Handling, ItemId};
use polaris_protocol::{Header, PacketReader, ReadError};

const PUT_DICE_BACK: Header = Header::new(1533);
const ROLL_DICE: Header = Header::new(1990);
const SPIN_WHEEL: Header = Header::new(2144);
const SET_DIMMER: Header = Header::new(1648);
const SWITCH_DIMMER: Header = Header::new(2296);
const LOOK_AT_DIMMER: Header = Header::new(2813);
const RELINK: Header = Header::new(10302);
const PASS_THROUGH: Header = Header::new(2765);
const SHUFFLE: Header = Header::new(3617);

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        ROLL_DICE | SPIN_WHEEL | PASS_THROUGH => Some(Duration::from_millis(100)),
        SHUFFLE | SWITCH_DIMMER => Some(Duration::from_millis(500)),
        RELINK => Some(Duration::from_secs(1)),
        _ => None,
    }
}

/// Something a client asks of a piece of furniture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FurnitureRequest {
    /// Somebody does something with it.
    Handle(ItemId, Handling),
    /// Somebody wants two teleporters to lead to each other.
    Relink(ItemId, ItemId),
    /// Somebody does something with the dimmer.
    Dim(Dimming),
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
            RELINK => {
                let (one, other) = (body.read_i32()?, body.read_i32()?);
                return Ok(Some(Self::Relink(ItemId::new(one), ItemId::new(other))));
            }
            LOOK_AT_DIMMER => return Ok(Some(Self::Dim(Dimming::Look))),
            SWITCH_DIMMER => return Ok(Some(Self::Dim(Dimming::Switch))),
            SET_DIMMER => return Ok(Some(Self::Dim(setting(body)?))),
            _ => return Ok(None),
        };
        Ok(Some(Self::Handle(ItemId::new(body.read_i32()?), handling)))
    }
}

fn setting(body: &mut PacketReader<'_>) -> Result<Dimming, ReadError> {
    let light = Light {
        number: body.read_i32()?,
        is_on: false,
        is_behind: body.read_i32()? == 2,
        colour: body.read_string()?.into_owned(),
        brightness: body.read_i32()?,
        spares_lamps: false,
    };
    let is_applied = body.read_bool()?;
    // Only the hotel's own client says this.
    let spares_lamps = body.read_bool().unwrap_or(false);
    let light = Light {
        spares_lamps,
        ..light
    };
    Ok(Dimming::Set(light, is_applied))
}
