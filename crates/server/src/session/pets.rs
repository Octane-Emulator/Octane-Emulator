//! What a client asks about pets.

use std::time::Duration;

use polaris_game::room::pet::{Courting, Gardening, Words};
use polaris_game::{Direction, ItemId, PetId, Position};
use polaris_protocol::{Header, PacketReader, ReadError};

use super::request::{NOWHERE, position};

const PICK_UP_PET: Header = Header::new(1581);
const FEED_PLANT: [Header; 2] = [Header::new(749), Header::new(2868)];
const BREED_PLANTS: Header = Header::new(1638);
const ASK_PET: Header = Header::new(2161);
const PLACE_PET: Header = Header::new(2647);
const LEAVE_NEST: Header = Header::new(2713);
const GIVE_PET: Header = Header::new(2768);
const INSPECT_PET: Header = Header::new(2934);
const PETS: Header = Header::new(3095);
const SCRATCH_PET: Header = Header::new(3202);
const OPEN_PLANT: Header = Header::new(3379);
const NAME_YOUNG: Header = Header::new(3382);
const MOVE_PET: Header = Header::new(3449);
const COMPOST: Header = Header::new(3835);
const LET_PET_GO: Header = Header::new(10030);
const RENAME_PET: Header = Header::new(10300);
const FIND_PETS: Header = Header::new(10306);
const PRICE: Header = Header::new(10308);
const RETIRE: Header = Header::new(10310);
const NAME_TRICKS: Header = Header::new(10324);

/// The square a client means nothing by.
const CORNER: Position = Position::new(0, 0);

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        LET_PET_GO | NAME_TRICKS | BREED_PLANTS | PRICE => Some(Duration::from_millis(500)),
        RENAME_PET | FIND_PETS | RETIRE => Some(Duration::from_secs(1)),
        _ => None,
    }
}

/// Something about pets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PetRequest {
    /// It wants to know what pets somebody has that are in no room.
    List,
    /// Somebody puts a pet of theirs in the room, on this square, or wherever there is space beside
    /// them.
    Place(PetId, Option<Position>),
    /// Somebody sets a pet down somewhere else, or turns it.
    Move(PetId, Position, Direction),
    /// Somebody takes a pet out of the room.
    PickUp(PetId),
    /// Somebody scratches a pet.
    Scratch(PetId),
    /// Somebody gives a pet what they hold.
    Give(PetId),
    /// Somebody has clicked a pet, and wants to know how it is.
    Inspect(PetId),
    /// Somebody wants to know what a pet can do.
    Ask(PetId),
    /// It has other words for what pets can do.
    NameTricks(Words),
    /// Somebody calls a pet something else.
    Rename(PetId, String),
    /// Somebody lets a pet go that is in no room, for good.
    LetGo(PetId),
    /// It wants to know where somebody's pets are that are in rooms.
    Find,
    /// Somebody does something for a plant.
    Garden(PetId, Gardening),
    /// Somebody wants something with two plants.
    Court([PetId; 2], Courting),
    /// Somebody calls the young of these two in a nest something.
    NameYoung(ItemId, String, [PetId; 2]),
    /// Somebody does not want the young of the two in a nest.
    LeaveNest(ItemId),
    /// It wants to know what it costs to have a pet retire.
    RetirementPrice,
    /// Somebody has a pet retire that is in no room.
    Retire(PetId),
}

impl PetRequest {
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            PETS => Self::List,
            // The client leaves the square at nothing when it is not for whoever does it to choose.
            PLACE_PET => Self::Place(
                pet(body)?,
                Some(position(body)?.unwrap_or(NOWHERE)).filter(|&at| at != CORNER),
            ),
            MOVE_PET => Self::Move(
                pet(body)?,
                position(body)?.unwrap_or(NOWHERE),
                Direction::from_rotation(body.read_i32()?),
            ),
            PICK_UP_PET => Self::PickUp(pet(body)?),
            SCRATCH_PET => Self::Scratch(pet(body)?),
            GIVE_PET => Self::Give(pet(body)?),
            INSPECT_PET => Self::Inspect(pet(body)?),
            ASK_PET => Self::Ask(pet(body)?),
            NAME_TRICKS => Self::NameTricks(Words::parse(&body.read_string()?)),
            RENAME_PET => Self::Rename(pet(body)?, body.read_string()?.into_owned()),
            LET_PET_GO => Self::LetGo(pet(body)?),
            FIND_PETS => Self::Find,
            header if FEED_PLANT.contains(&header) => {
                let plant = pet(body)?;
                match body.read_i32()? {
                    0 => Self::Garden(plant, Gardening::Water),
                    1 => Self::Garden(plant, Gardening::Light),
                    _ => return Ok(None),
                }
            }
            OPEN_PLANT => Self::Garden(pet(body)?, Gardening::OpenOrClose),
            COMPOST => Self::Garden(pet(body)?, Gardening::Compost),
            BREED_PLANTS => {
                let wish = match body.read_i32()? {
                    0 => Courting::Ask,
                    1 => Courting::Refuse,
                    2 => Courting::Accept,
                    _ => return Ok(None),
                };
                Self::Court([pet(body)?, pet(body)?], wish)
            }
            NAME_YOUNG => Self::NameYoung(
                ItemId::new(body.read_i32()?),
                body.read_string()?.into_owned(),
                [pet(body)?, pet(body)?],
            ),
            LEAVE_NEST => Self::LeaveNest(ItemId::new(body.read_i32()?)),
            PRICE => Self::RetirementPrice,
            RETIRE => Self::Retire(pet(body)?),
            _ => return Ok(None),
        }))
    }
}

fn pet(body: &mut PacketReader<'_>) -> Result<PetId, ReadError> {
    Ok(PetId::new(body.read_i32()?))
}
