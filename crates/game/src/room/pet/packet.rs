//! What the clients are told about pets.
//!
//! The layouts are the reference implementation's, checked byte for byte against what its own
//! composers write.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{FULL, Looks, Pet, PetId, TOP_LEVEL};
use crate::floor::height;
use crate::furniture::{Figure, ItemId};
use crate::room::packet::{KIND_PET, USERS, length, numbers};
use crate::walking::Unit;

const PARCEL_NAMED: Header = Header::new(546);
const PARCEL: Header = Header::new(2380);
const GROWN_UP: Header = Header::new(859);
const TRICKS: Header = Header::new(1164);
const PLEASED: Header = Header::new(1907);
const BOUGHT: Header = Header::new(1111);
const ADDED: Header = Header::new(2101);
const LEARNT: Header = Header::new(2156);
const SCRATCHED: Header = Header::new(2788);
const GROWN: Header = Header::new(2824);
const INFORMATION: Header = Header::new(2901);
const REFUSED: Header = Header::new(2913);
const REMOVED: Header = Header::new(3253);
const INVENTORY: Header = Header::new(3522);
const HORSE: Header = Header::new(1924);
const TOO_YOUNG: Header = Header::new(9470);
const RENAMED: Header = Header::new(10301);

/// The colour of those who have none, their clothes having their own.
const COLOURLESS: &str = "FFFFFF";

/// How long the client is told a pet has to live, in seconds. Only plants do not live for ever.
const LIFETIME: i32 = 259_200;

/// Pets in the room, with their looks and where they are.
///
/// # Errors
///
/// [`WriteError`] when one has a name too long to send, or there are too many of them.
pub fn pets<'a, Pets>(pets: Pets) -> Result<Packet, WriteError>
where
    Pets: IntoIterator<Item = (&'a Pet, &'a Unit)>,
    Pets::IntoIter: ExactSizeIterator,
{
    let pets = pets.into_iter();
    let mut packet = PacketWriter::with_capacity(USERS, 4 + pets.len() * 128);
    packet.write_i32(length(pets.len()));
    for (pet, unit) in pets {
        write_in_room(&mut packet, pet, unit)?;
    }
    Packet::seal(packet)
}

fn write_in_room(packet: &mut PacketWriter, pet: &Pet, unit: &Unit) -> Result<(), WriteError> {
    packet.write_i32(pet.id.get());
    packet.write_string(&pet.name)?;
    packet.write_string("")?;
    // Where people have a background, a stand, an overlay and a card.
    for _ in 0..4 {
        packet.write_i32(0);
    }
    packet.write_string(&look(pet))?;

    packet.write_i32(unit.id());
    packet.write_i32(i32::from(unit.position().x));
    packet.write_i32(i32::from(unit.position().y));
    packet.write_string(&height::text(unit.height()))?;
    packet.write_i32(i32::from(unit.body().rotation()));

    packet.write_i32(KIND_PET);
    packet.write_i32(pet.species.number);
    packet.write_i32(pet.owner.id);
    packet.write_string(&pet.owner.name)?;
    // How rare it is, which only plants are.
    packet.write_i32(1);
    packet.write_bool(matches!(&pet.looks, Looks::Horse(horse) if horse.saddle.is_some()));
    // Whether it is ridden, and whether it can have offspring, be harvested, be revived and breed.
    // The second of those is said of every pet.
    for flag in [unit.is_ridden(), false, true, false, false] {
        packet.write_bool(flag);
    }
    packet.write_i32(pet.level());
    packet.write_string("")?;

    // How it came in, by which teleporter, and its border.
    packet.write_string("unknown")?;
    packet.write_i32(0);
    packet.write_i32(0);
    Ok(())
}

/// How a horse looks from now on. Of any other pet there is nothing to tell but its breed and colour.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes, and a colour is short.
pub fn horse(pet: &Pet, unit: &Unit) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(HORSE);
    for number in [unit.id(), pet.id.get(), pet.species.number, pet.breed] {
        packet.write_i32(number);
    }
    packet.write_string(&pet.colour.to_lowercase())?;
    let saddle = if let Looks::Horse(horse) = &pet.looks {
        // How many parts there are besides the first, how many there are, and each: a layer, a part and a palette.
        let count = if horse.saddle.is_some() { 2 } else { 1 };
        packet.write_i32(count);
        packet.write_i32(count + 1);
        for layer in [2, 3] {
            packet.write_i32(layer);
            packet.write_i32(horse.mane);
            packet.write_i32(horse.mane_colour);
        }
        horse.saddle
    } else {
        packet.write_i32(0);
        packet.write_i32(0);
        None
    };
    if let Some(saddle) = saddle {
        packet.write_i32(4);
        packet.write_i32(saddle.part);
        packet.write_i32(saddle.palette);
    }
    packet.write_bool(saddle.is_some());
    // The client hides the saddle of one that is.
    packet.write_bool(unit.is_ridden());
    Packet::seal(packet)
}

/// What a pet looks like, as the client reads it.
fn look(pet: &Pet) -> String {
    let Pet {
        species,
        breed,
        colour,
        ..
    } = pet;
    let species = species.number;
    match &pet.looks {
        Looks::Plain => format!("{species} {breed} {colour} 2 2 -1 0 3 -1 0"),
        Looks::Gnome(clothes) => format!("{species} 0 {COLOURLESS} {clothes}"),
        Looks::Horse(horse) => {
            // Mane and tail, and the saddle on top of them: each a layer, a part and a palette.
            let mane = format!("{} {}", horse.mane, horse.mane_colour);
            let look = format!("{species} {breed} {colour} ");
            match horse.saddle {
                None => look + &format!("2 2 {mane} 3 {mane}"),
                Some(saddle) => {
                    look + &format!("3 2 {mane} 3 {mane} 4 {} {}", saddle.part, saddle.palette)
                }
            }
        }
    }
}

/// Every pet somebody has that is in no room.
///
/// # Errors
///
/// [`WriteError`] when one has a name too long to send, or there are too many of them.
pub fn inventory(pets: &[&Pet]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(INVENTORY);
    // Which part of how many this is: there is only one.
    packet.write_i32(1);
    packet.write_i32(1);
    packet.write_i32(length(pets.len()));
    for pet in pets {
        write_kept(&mut packet, pet)?;
    }
    Packet::seal(packet)
}

/// Somebody has one more. The client does not open the inventory for it.
///
/// # Errors
///
/// [`WriteError`] when it has a name too long to send.
pub fn added(pet: &Pet) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ADDED);
    write_kept(&mut packet, pet)?;
    packet.write_bool(false);
    Packet::seal(packet)
}

/// Somebody has bought a pet, or been given one, which the client says out loud.
///
/// # Errors
///
/// [`WriteError`] when it has a name too long to send.
pub fn bought(pet: &Pet, is_gift: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(BOUGHT);
    packet.write_bool(is_gift);
    write_kept(&mut packet, pet)?;
    Packet::seal(packet)
}

/// Somebody has a pet with them no longer.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn removed(pet: PetId) -> Result<Packet, WriteError> {
    numbers(REMOVED, &[pet.get()])
}

/// A pet as its owner keeps it, and as it is shown when it is scratched.
fn write_kept(packet: &mut PacketWriter, pet: &Pet) -> Result<(), WriteError> {
    packet.write_i32(pet.id.get());
    packet.write_string(&pet.name)?;
    packet.write_i32(pet.species.number);
    packet.write_i32(pet.breed);
    packet.write_string(&pet.colour)?;
    packet.write_i32(0);
    packet.write_i32(0);
    packet.write_i32(match pet.looks {
        Looks::Gnome(_) => 0,
        Looks::Plain | Looks::Horse(_) => pet.level(),
    });
    // Which part of it is not finished.
    packet.write_i32(-1);
    Ok(())
}

/// How a pet is, for whoever has clicked it. `now` is in seconds since 1970.
///
/// # Errors
///
/// [`WriteError`] when it has a name too long to send.
pub fn information(pet: &Pet, now: i64, may_ride: bool, rides: bool) -> Result<Packet, WriteError> {
    let is_for_all = matches!(&pet.looks, Looks::Horse(horse) if horse.is_for_all);
    let mut packet = PacketWriter::new(INFORMATION);
    packet.write_i32(pet.id.get());
    packet.write_string(&pet.name)?;
    for number in [
        pet.level(),
        TOP_LEVEL,
        pet.experience,
        pet.goal(),
        pet.needs.energy,
        pet.vigour(),
        pet.needs.happiness,
        FULL,
        pet.respect,
        pet.owner.id,
        pet.days(now).saturating_add(1),
    ] {
        packet.write_i32(number);
    }
    packet.write_string(&pet.owner.name)?;
    packet.write_i32(0);
    packet.write_bool(may_ride);
    // Whether it is they who are on it.
    packet.write_bool(rides);
    packet.write_i32(0);
    packet.write_i32(i32::from(is_for_all));
    // What there is to say of plants: whether they breed, are grown and are dead, how rare they are,
    // and how long they live, have to live, and have left until they are grown.
    packet.write_bool(false);
    packet.write_bool(true);
    packet.write_bool(false);
    packet.write_i32(0);
    packet.write_i32(LIFETIME);
    packet.write_i32(0);
    packet.write_i32(0);
    packet.write_bool(false);
    Packet::seal(packet)
}

/// What a pet can be told to do: all there is, and what it has come far enough for.
///
/// # Errors
///
/// [`WriteError`] when there is more than fits a packet.
pub fn tricks(pet: &Pet) -> Result<Packet, WriteError> {
    let mut all: Vec<_> = pet.species.tricks.iter().collect();
    all.sort_by_key(|trick| trick.level);
    let level = pet.level();
    let learnt = all.iter().filter(|trick| trick.level <= level);
    let mut packet = PacketWriter::new(TRICKS);
    packet.write_i32(pet.id.get());
    packet.write_i32(length(all.len()));
    for trick in &all {
        packet.write_i32(trick.number);
    }
    packet.write_i32(length(learnt.clone().count()));
    for trick in learnt {
        packet.write_i32(trick.number);
    }
    Packet::seal(packet)
}

/// A pet has learnt something.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn learnt(pet: PetId, unit: i32, experience: i32) -> Result<Packet, WriteError> {
    numbers(LEARNT, &[pet.get(), unit, experience])
}

/// A pet has come to its next level, for everybody in the room.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn grown(pet: PetId, unit: i32, level: i32) -> Result<Packet, WriteError> {
    numbers(GROWN, &[unit, pet.get(), level])
}

/// A pet has come to its next level, for its owner wherever they are.
///
/// # Errors
///
/// [`WriteError`] when it has a name too long to send.
pub fn grown_up(pet: &Pet) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(GROWN_UP);
    packet.write_i32(pet.id.get());
    packet.write_string(&pet.name)?;
    packet.write_i32(pet.level());
    packet.write_i32(pet.species.number);
    packet.write_i32(pet.breed);
    packet.write_string(&pet.colour)?;
    packet.write_i32(0);
    packet.write_i32(0);
    Packet::seal(packet)
}

/// A pet has been scratched.
///
/// # Errors
///
/// [`WriteError`] when it has a name too long to send.
pub fn scratched(pet: &Pet) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SCRATCHED);
    packet.write_i32(pet.respect);
    packet.write_i32(pet.owner.id);
    write_kept(&mut packet, pet)?;
    Packet::seal(packet)
}

/// A pet has been given something. It has nothing to be fertilised, revived or harvested for.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn pleased(pet: PetId, unit: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PLEASED);
    packet.write_i32(unit);
    packet.write_i32(pet.get());
    for _ in 0..4 {
        packet.write_bool(false);
    }
    Packet::seal(packet)
}

/// Why a pet was not put down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PetRefusal {
    /// The room has its owner's pets only.
    NotWelcome,
    /// There are as many in the room as it holds.
    TooMany,
    /// There is no room for it around whoever brings it.
    NoSpace,
    /// Something or somebody is on the square already.
    SquareTaken,
}

/// Tells somebody why their pet was not put down.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn refused(why: PetRefusal) -> Result<Packet, WriteError> {
    let number = match why {
        PetRefusal::NotWelcome => 1,
        PetRefusal::TooMany => 2,
        PetRefusal::NoSpace => 3,
        PetRefusal::SquareTaken => 4,
    };
    numbers(REFUSED, &[number])
}

/// Asks somebody what the pet is to be called that is in a box, and shows which it is where the box says so.
///
/// # Errors
///
/// None that can happen: the packet is of a few dozen bytes.
pub fn parcel(id: ItemId, figure: Option<&Figure>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PARCEL);
    packet.write_i32(id.get());
    if let Some(figure) = figure {
        packet.write_i32(figure.species);
        packet.write_i32(figure.breed);
        packet.write_string(&figure.colour)?;
        packet.write_i32(0);
        packet.write_i32(0);
    }
    Packet::seal(packet)
}

/// Whether the pet in a box may be called something, and what there is to say of that. If it may, the box needs no name
/// any more.
///
/// # Errors
///
/// [`WriteError`] when what is said is too long to send.
pub fn parcel_named(
    id: ItemId,
    verdict: Result<(), NameFault>,
    detail: &str,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PARCEL_NAMED);
    packet.write_i32(id.get());
    packet.write_i32(verdict.map_or_else(NameFault::number, |()| 0));
    packet.write_string(detail)?;
    Packet::seal(packet)
}

/// What is wrong with a name for a pet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameFault {
    /// It is too short.
    TooShort,
    /// It is too long.
    TooLong,
    /// There is something in it that is neither a letter nor a figure.
    BadCharacters,
    /// The hotel does not like it.
    Unseemly,
    /// The pet is somebody else's.
    NotYours,
}

impl NameFault {
    /// What the client knows it as for a new pet. For one that has a name already the numbers are others.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::TooLong => 1,
            Self::TooShort => 2,
            Self::BadCharacters => 3,
            Self::Unseemly | Self::NotYours => 4,
        }
    }
}

/// Tells somebody what became of renaming a pet.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn renamed(pet: PetId, result: Result<(), NameFault>) -> Result<Packet, WriteError> {
    let number = match result {
        Ok(()) => 0,
        Err(NameFault::TooShort) => 1,
        Err(NameFault::TooLong) => 2,
        Err(NameFault::BadCharacters) => 3,
        Err(NameFault::Unseemly) => 4,
        Err(NameFault::NotYours) => 5,
    };
    numbers(RENAMED, &[pet.get(), number])
}

/// Tells somebody that they have not been in the hotel for long enough to scratch pets: how many days
/// it takes, and how many it has been.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn too_young(takes: i32, days: i32) -> Result<Packet, WriteError> {
    numbers(TOO_YOUNG, &[takes, days])
}
