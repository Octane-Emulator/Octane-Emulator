//! What a client is told about where somebody's pets are. What it is told about pets themselves is
//! [the game's](polaris_game::room::pet::packet), wherever they are.

use polaris_game::room::pet::packet::NameFault;
use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Breed, Whereabouts};

const NAME_CHECKED: Header = Header::new(1503);
const BREEDS: Header = Header::new(3331);
const WHEREABOUTS: Header = Header::new(10307);

/// The pets somebody has in rooms, and which rooms.
///
/// # Errors
///
/// [`WriteError`] when a name is too long to send, or there are too many of them.
pub fn whereabouts(pets: &[Whereabouts]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(WHEREABOUTS);
    packet.write_i32(i32::try_from(pets.len()).unwrap_or(i32::MAX));
    for pet in pets {
        packet.write_i32(pet.pet.get());
        packet.write_string(&pet.name)?;
        packet.write_i32(pet.species);
        packet.write_i32(pet.breed);
        packet.write_string(&pet.colour)?;
        packet.write_i32(pet.room);
        packet.write_string(&pet.room_name)?;
    }
    Packet::seal(packet)
}

/// The breeds the shop has of a pet, by the name it was asked for under.
///
/// # Errors
///
/// [`WriteError`] when the name is too long to send.
pub fn breeds(pet: &str, breeds: &[&Breed]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(BREEDS);
    packet.write_string(pet)?;
    packet.write_i32(i32::try_from(breeds.len()).unwrap_or(i32::MAX));
    for breed in breeds {
        packet.write_i32(breed.species);
        packet.write_i32(breed.colours.0);
        packet.write_i32(breed.colours.1);
        packet.write_bool(breed.has_colours.0);
        packet.write_bool(breed.has_colours.1);
        packet.write_bool(breed.is_for_the_club);
    }
    Packet::seal(packet)
}

/// Whether a new pet may be called something, and what there is to say of that. Its numbers are
/// others than those for a pet that is to be called something else.
///
/// # Errors
///
/// [`WriteError`] when what is said is too long to send.
pub fn name_checked(verdict: Result<(), NameFault>, detail: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(NAME_CHECKED);
    packet.write_i32(match verdict {
        Ok(()) => 0,
        Err(NameFault::TooLong) => 1,
        Err(NameFault::TooShort) => 2,
        Err(NameFault::BadCharacters) => 3,
        Err(NameFault::Unseemly | NameFault::NotYours) => 4,
    });
    packet.write_string(detail)?;
    Packet::seal(packet)
}
