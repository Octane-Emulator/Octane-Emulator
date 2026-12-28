//! What a client may ask of furniture other than to use it.

use std::time::Duration;

use polaris_game::furniture::{Light, WallPlace};
use polaris_game::{ColourReach, Dimming, Direction, Handling, ItemId, Level, Position};
use polaris_protocol::{Header, PacketReader, ReadError};

use super::crafting::CraftRequest;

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
const THROW_AWAY: Header = Header::new(10_018);
const SHUFFLE: Header = Header::new(3617);
const TINT: Header = Header::new(2880);
const RECOLOUR: Header = Header::new(2852);
const DRESS: Header = Header::new(2209);
const NAME_PARCEL: Header = Header::new(3698);
const REDEEM: Header = Header::new(3374);
const PICK_KIT: Header = Header::new(924);
const NAME_CLOTHES: Header = Header::new(2850);
const ENGRAVE: Header = Header::new(3074);
const CANCEL_MYSTERY: Header = Header::new(2012);
const ASK_SPACE: Header = Header::new(872);
const WANT_SPACE: Header = Header::new(2946);
const CANCEL_SPACE: Header = Header::new(1667);
const PUT_AWAY: Header = Header::new(2814);
const HAND_TO: Header = Header::new(2941);
const VOW: Header = Header::new(3775);
const SET_VALUES: Header = Header::new(3608);
const PICK_HEIGHT: Header = Header::new(9351);
const UNDERPASS: Header = Header::new(7022);
const SET_LEVEL: Header = Header::new(3839);
const NUDGE_LEVEL: Header = Header::new(2687);
const PUT_AT: Header = Header::new(10019);
const PRICE_RENT: Header = Header::new(2518);
const RENT: Header = Header::new(1071);
const RENT_HELD: Header = Header::new(2115);

/// How many settings a client may change at once.
const MOST_VALUES: i32 = 20;

/// The height a client asks for that wants a tile on top of what is under it.
const ON_TOP: i32 = -100;

/// What a client writes on in place of a note for several commands at once.
const COMMANDS: i32 = -1234;

/// Whether something is a figure: parts of two or three letters and some numbers, with a point between each and the
/// next.
pub(crate) fn is_figure(text: &str) -> bool {
    const LONGEST: usize = 512;
    let is_part = |part: &str| {
        let mut pieces = part.split('-');
        let sort = pieces.next().unwrap_or_default();
        let is_sort = matches!(sort.len(), 2 | 3) && sort.bytes().all(|b| b.is_ascii_lowercase());
        let mut numbers = pieces.peekable();
        let is_number = |number: &str| {
            (1..=9).contains(&number.len()) && number.bytes().all(|b| b.is_ascii_digit())
        };
        is_sort && numbers.peek().is_some() && numbers.all(is_number)
    };
    text.len() <= LONGEST && text.split('.').all(is_part)
}

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        ROLL_DICE | SPIN_WHEEL | PASS_THROUGH | WRITE_NOTE | PICK_HEIGHT | PUT_AT => {
            Some(Duration::from_millis(100))
        }
        RECOLOUR | UNDERPASS => Some(Duration::from_millis(250)),
        PICK_KIT | CANCEL_MYSTERY | REDEEM | SET_VALUES | SHUFFLE | SWITCH_DIMMER | STICK_NOTE
        | LEAVE_NOTE | THROW_AWAY => Some(Duration::from_millis(500)),
        ENGRAVE | RELINK => Some(Duration::from_secs(1)),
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
    /// Somebody picks a colour for behind the room: its hue, saturation and brightness.
    Tint(ItemId, [i32; 3]),
    /// Somebody has a mannequin wear what they do.
    Dress(ItemId),
    /// Somebody opens a box with a pet in it, and calls that this.
    NameParcel(ItemId, String),
    /// Somebody does away with so many pieces like this one, which they do not have in a room.
    ThrowAway(ItemId, i32),
    /// Somebody has this written on a trophy.
    Engrave(ItemId, String),
    /// Somebody does not wait any longer for whoever has to open a box with them.
    CancelMystery,
    /// Somebody gives something another colour, and maybe others like it.
    Recolour(ItemId, ColourReach, [i32; 3]),
    /// Somebody wants to know who rents a space, and what it costs.
    AskSpace(ItemId),
    /// Somebody wants to rent a space.
    WantSpace(ItemId),
    /// Somebody ends the rent of a space.
    CancelSpace(ItemId),
    /// Somebody wants the clothing in it in their wardrobe.
    Redeem(ItemId),
    /// Somebody picks what the gate of a football team has people wear, which is for women if this is so.
    PickKit(ItemId, bool, String),
    /// Somebody gives what a mannequin wears a name.
    NameClothes(ItemId, String),
    /// Somebody wants something at a table that things are made on.
    Craft(CraftRequest),
    /// Somebody puts away what they hold.
    PutAway,
    /// Somebody gives somebody, by the number of their account, what they hold.
    HandTo(i32),
    /// Somebody says whether they want to lock something with somebody else.
    Vow(ItemId, bool),
    /// Somebody changes the settings of something, each by its name.
    SetValues(ItemId, Vec<(String, String)>),
    /// Somebody picks how far above the floor they build, in hundredths, or builds as usual again.
    PickHeight(Option<i32>),
    /// Somebody wants what they put down to be walked under, or not any more.
    Underpass(bool),
    /// Somebody sets how high things are placed on a tile.
    SetLevel(ItemId, Level),
    /// Somebody puts something on the floor exactly somewhere: on a square, facing some way, and so many
    /// ten-thousandths high.
    PutAt(ItemId, Position, Direction, i32),
    /// Somebody asks what it costs to rent something for longer, or to have it for good.
    PriceRent {
        /// Whether it hangs on a wall.
        hangs: bool,
        /// What it is called.
        name: String,
        /// Whether it is for good.
        is_for_good: bool,
    },
    /// Somebody wants to rent something in the room for longer, or, if this is so, to have it for good.
    Rent(ItemId, bool),
    /// The same for something they have with them.
    RentHeld(ItemId, bool),
}

impl FurnitureRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        if let Some(request) = Self::read_building(header, body)? {
            return Ok(Some(request));
        }
        if let Some(request) = Self::read_adorning(header, body)? {
            return Ok(Some(request));
        }
        if let Some(request) = CraftRequest::read(header, body)? {
            return Ok(Some(Self::Craft(request)));
        }
        let handling = match header {
            ROLL_DICE => Handling::Roll,
            PUT_DICE_BACK => Handling::PutBack,
            SPIN_WHEEL => Handling::Spin,
            THROW_AWAY => {
                let item = ItemId::new(body.read_i32()?);
                return Ok(Some(Self::ThrowAway(item, body.read_i32()?)));
            }
            NAME_PARCEL => {
                let item = ItemId::new(body.read_i32()?);
                return Ok(Some(Self::NameParcel(
                    item,
                    body.read_string()?.into_owned(),
                )));
            }
            ENGRAVE => {
                let item = ItemId::new(body.read_i32()?);
                return Ok(Some(Self::Engrave(item, body.read_string()?.into_owned())));
            }
            // Whose the box is follows, which the room knows.
            CANCEL_MYSTERY => return Ok(Some(Self::CancelMystery)),
            RECOLOUR => {
                let item = ItemId::new(body.read_i32()?);
                let reach = ColourReach::from_wire(body.read_i32()?);
                let colour = [body.read_i32()?, body.read_i32()?, body.read_i32()?];
                return Ok(Some(Self::Recolour(item, reach, colour)));
            }
            ASK_SPACE => return Ok(Some(Self::AskSpace(ItemId::new(body.read_i32()?)))),
            WANT_SPACE => return Ok(Some(Self::WantSpace(ItemId::new(body.read_i32()?)))),
            CANCEL_SPACE => return Ok(Some(Self::CancelSpace(ItemId::new(body.read_i32()?)))),
            REDEEM => return Ok(Some(Self::Redeem(ItemId::new(body.read_i32()?)))),
            PUT_AWAY => return Ok(Some(Self::PutAway)),
            HAND_TO => return Ok(Some(Self::HandTo(body.read_i32()?))),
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

impl FurnitureRequest {
    /// Reads what somebody asks who builds, or who rents what they build with.
    fn read_building(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            PICK_HEIGHT => {
                let is_picked = body.read_bool()?;
                let height = body.read_i32()?;
                Self::PickHeight(is_picked.then_some(height))
            }
            UNDERPASS => Self::Underpass(body.read_bool()?),
            SET_LEVEL => {
                let (tile, height) = (ItemId::new(body.read_i32()?), body.read_i32()?);
                // Only somebody who has ticked something else says this.
                let is_multiple = body.read_bool().ok();
                let level = if height == ON_TOP {
                    Level::OnTop(is_multiple)
                } else {
                    Level::At(height, is_multiple)
                };
                Self::SetLevel(tile, level)
            }
            NUDGE_LEVEL => {
                let tile = ItemId::new(body.read_i32()?);
                let goes_down = body.read_bool()?;
                Self::SetLevel(tile, if goes_down { Level::Down } else { Level::Up })
            }
            PUT_AT => {
                let item = ItemId::new(body.read_i32()?);
                let square = super::request::position(body)?.unwrap_or(super::request::NOWHERE);
                let z = body.read_i32()?;
                let rotation = Direction::from_rotation(body.read_i32()?);
                Self::PutAt(item, square, rotation, z)
            }
            PRICE_RENT => Self::PriceRent {
                hangs: body.read_bool()?,
                name: body.read_string()?.into_owned(),
                is_for_good: body.read_bool()?,
            },
            RENT => {
                // Whether it hangs on a wall, which its number says as well.
                body.read_bool()?;
                Self::Rent(ItemId::new(body.read_i32()?), body.read_bool()?)
            }
            RENT_HELD => Self::RentHeld(ItemId::new(body.read_i32()?), body.read_bool()?),
            _ => return Ok(None),
        }))
    }
}

impl FurnitureRequest {
    /// Reads what somebody asks of furniture that shows more than a number.
    fn read_adorning(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        if !matches!(
            header,
            TINT | DRESS | PICK_KIT | NAME_CLOTHES | VOW | SET_VALUES
        ) {
            return Ok(None);
        }
        let item = ItemId::new(body.read_i32()?);
        Ok(Some(match header {
            TINT => {
                let hue = body.read_i32()?;
                Self::Tint(item, [hue, body.read_i32()?, body.read_i32()?])
            }
            DRESS => Self::Dress(item),
            PICK_KIT => {
                let gender = body.read_string()?.to_lowercase();
                let figure = body.read_string()?.into_owned();
                if !matches!(gender.as_str(), "m" | "f") || !is_figure(&figure) {
                    return Ok(None);
                }
                Self::PickKit(item, gender == "f", figure)
            }
            NAME_CLOTHES => Self::NameClothes(item, body.read_string()?.into_owned()),
            VOW => Self::Vow(item, body.read_bool()?),
            _ => {
                // It counts the names and what they stand for.
                let count = body.read_i32()?;
                let is_fine = (1..=MOST_VALUES * 2).contains(&count) && count % 2 == 0;
                let mut values = Vec::new();
                for _ in 0..(if is_fine { count.div_euclid(2) } else { 0 }) {
                    let name = body.read_string()?.into_owned();
                    values.push((name, body.read_string()?.into_owned()));
                }
                Self::SetValues(item, values)
            }
        }))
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
