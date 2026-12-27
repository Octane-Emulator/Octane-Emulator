//! What a client may ask of furniture other than to use it.

use std::time::Duration;

use polaris_game::furniture::{Light, WallPlace};
use polaris_game::{Dimming, Handling, ItemId};
use polaris_protocol::{Header, PacketReader, ReadError};

const PUT_DICE_BACK: Header = Header::new(1533);
const ROLL_DICE: Header = Header::new(1990);
const SPIN_WHEEL: Header = Header::new(2144);
const TEAR_OFF: Header = Header::new(3336);
const STICK_NOTE: Header = Header::new(2248);
const LEAVE_NOTE: Header = Header::new(3283);
const WRITE_NOTE: Header = Header::new(3666);
const READ_NOTE: Header = Header::new(3964);
const SET_DIMMER: Header = Header::new(1648);
const SWITCH_DIMMER: Header = Header::new(2296);
const LOOK_AT_DIMMER: Header = Header::new(2813);
const RELINK: Header = Header::new(10302);
const PASS_THROUGH: Header = Header::new(2765);
const SHUFFLE: Header = Header::new(3617);

/// What a client writes on in place of a note for several commands at once.
const COMMANDS: i32 = -1234;

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        ROLL_DICE | SPIN_WHEEL | PASS_THROUGH | WRITE_NOTE => Some(Duration::from_millis(100)),
        SHUFFLE | SWITCH_DIMMER | STICK_NOTE | LEAVE_NOTE => Some(Duration::from_millis(500)),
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
    /// Somebody sticks a note on a wall. `None` is no place there.
    Stick(ItemId, Option<WallPlace>),
    /// Somebody writes on a note, in this colour.
    Write(ItemId, String, String),
    /// Somebody who has no rights in the room writes on the note they leave there, in this colour.
    Leave(ItemId, String, String),
    /// Somebody has several commands carried out, each on a line.
    RunAll(String),
    /// Somebody reads a note.
    ReadNote(ItemId),
    /// Somebody tears something off a wall.
    TearOff(ItemId),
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
            STICK_NOTE => {
                // The client has the number of what came out of a present negated.
                let item = body.read_i32()?.checked_abs().unwrap_or(0);
                let place = WallPlace::parse(&body.read_string()?);
                return Ok(Some(Self::Stick(ItemId::new(item), place)));
            }
            WRITE_NOTE => {
                let item = ItemId::new(body.read_i32()?);
                let (colour, text) = (body.read_string()?.into_owned(), body.read_string()?);
                return Ok(Some(Self::Write(item, colour, text.into_owned())));
            }
            LEAVE_NOTE => {
                let item = body.read_i32()?;
                body.read_string()?;
                let (colour, text) = (body.read_string()?.into_owned(), body.read_string()?);
                let text = text.into_owned();
                return Ok(Some(if item == COMMANDS {
                    Self::RunAll(text)
                } else {
                    Self::Leave(ItemId::new(item), colour, text)
                }));
            }
            READ_NOTE => return Ok(Some(Self::ReadNote(ItemId::new(body.read_i32()?)))),
            TEAR_OFF => return Ok(Some(Self::TearOff(ItemId::new(body.read_i32()?)))),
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
