//! What the clients are told about pets.
//!
//! The layouts are the reference implementation's, checked byte for byte against what its own
//! composers write.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::species::Young;
use super::{FULL, Looks, MonsterPlant, Pet, PetId, TOP_LEVEL, chances, monster};
use crate::floor::height;
use crate::furniture::{Figure, ItemId};
use crate::room::guise::Shape;
use crate::room::packet::{KIND_PET, USERS, length, numbers};
use crate::room::profile::Profile;
use crate::walking::Unit;
use crate::wall_clock::now;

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
const PARENTS: Header = Header::new(634);
const SEEDS: Header = Header::new(1553);
const NEST_ANSWERED: Header = Header::new(1625);
const COURTED: Header = Header::new(1746);
const BORN: Header = Header::new(1901);
const NO_NEST: Header = Header::new(2621);
const SUPPLEMENTED: Header = Header::new(3441);
const PRICE: Header = Header::new(10309);
const RETIRED: Header = Header::new(10311);

/// The colour of those who have none, their clothes having their own.
const COLOURLESS: &str = "FFFFFF";

/// How long the client is told a pet has to live, in seconds. Only plants do not live for ever.
const LIFETIME: i32 = 259_200;
/// How much energy the client is told a dead plant has.
const DEAD: i32 = 100;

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

/// Somebody in the room who looks like an animal.
///
/// # Errors
///
/// [`WriteError`] when their name or their colour is too long to send.
pub(in crate::room) fn person(
    profile: &Profile,
    unit: &Unit,
    shape: &Shape,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(USERS, 128);
    packet.write_i32(1);
    packet.write_i32(profile.id);
    packet.write_string(&profile.name)?;
    packet.write_string("")?;
    for _ in 0..4 {
        packet.write_i32(0);
    }
    let Shape {
        species,
        breed,
        colour,
    } = shape;
    packet.write_string(&format!("{species} {breed} {colour} 2 2 -1 0 3 -1 0"))?;

    packet.write_i32(unit.id());
    packet.write_i32(i32::from(unit.position().x));
    packet.write_i32(i32::from(unit.position().y));
    packet.write_string(&height::text(unit.height()))?;
    packet.write_i32(i32::from(unit.body().rotation()));

    packet.write_i32(KIND_PET);
    packet.write_i32(*species);
    packet.write_i32(profile.id);
    packet.write_string(&profile.name)?;
    packet.write_i32(1);
    for flag in [false, true, true, true, true, true] {
        packet.write_bool(flag);
    }
    packet.write_i32(0);
    packet.write_string("")?;
    packet.write_string("unknown")?;
    packet.write_i32(0);
    packet.write_i32(0);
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
    let plant = pet.plant();
    // How rare it is, which only plants are.
    packet.write_i32(plant.map_or(1, MonsterPlant::rarity));
    packet.write_bool(matches!(&pet.looks, Looks::Horse(horse) if horse.saddle.is_some()));
    packet.write_bool(unit.is_ridden());
    // Whether it can breed, is still growing, is dead, and is there for others to breed theirs with. The second of
    // those is said of every pet.
    let flags = plant.map_or([false, true, false, false], |plant| standing(plant, now()));
    for flag in flags {
        packet.write_bool(flag);
    }
    packet.write_i32(plant.map_or_else(|| pet.level(), |plant| plant.stage));
    packet.write_string("")?;

    // How it came in, by which teleporter, and its border.
    packet.write_string("unknown")?;
    packet.write_i32(0);
    packet.write_i32(0);
    Ok(())
}

/// Whether a plant can breed, is still growing, is dead, and is there for others to breed theirs with.
const fn standing(plant: &MonsterPlant, now: i64) -> [bool; 4] {
    [
        plant.is_breedable(now),
        !plant.is_grown(),
        plant.is_dead(now),
        plant.is_public,
    ]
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

impl Pet {
    /// What it looks like in short, as the creator tools say it: of most only the kind, the breed and the colour.
    pub(in crate::room) fn outline(&self) -> String {
        match &self.looks {
            Looks::Gnome(_) | Looks::Plant(_) => look(self),
            Looks::Plain | Looks::Horse(_) => {
                format!("{} {} {}", self.species.number, self.breed, self.colour)
            }
        }
    }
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
        Looks::Plant(plant) => format!("{species} {}", drawn(plant)),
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

/// How a plant is drawn, by its breed, its colour and its parts.
fn drawn(plant: &MonsterPlant) -> String {
    let parts = plant.parts();
    let numbers = parts.iter().flatten().map(ToString::to_string);
    let numbers: Vec<String> = numbers.collect();
    format!("0 {COLOURLESS} {} {}", parts.len(), numbers.join(" "))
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
    if let Looks::Plant(plant) = &pet.looks {
        let look = drawn(plant);
        // Its breed is not said twice.
        packet.write_string(look.strip_prefix("0 ").unwrap_or(&look))?;
        packet.write_i32(plant.rarity());
        let parts = plant.parts();
        packet.write_i32(length(parts.len()));
        for number in parts.into_iter().flatten() {
            packet.write_i32(number);
        }
        packet.write_i32(plant.stage);
        packet.write_i32(plant.rarity());
        return Ok(());
    }
    packet.write_string(&pet.colour)?;
    packet.write_i32(0);
    packet.write_i32(0);
    packet.write_i32(match pet.looks {
        Looks::Gnome(_) => 0,
        _ => pet.level(),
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
    let plant = pet.plant();
    let ([level, highest], [energy, vigour]) = plant.map_or_else(
        || ([pet.level(), TOP_LEVEL], [pet.needs.energy, pet.vigour()]),
        |plant| {
            // What a dead one has is what the emulator says it has.
            let left = if plant.is_dead(now) {
                DEAD
            } else {
                plant.left(now)
            };
            ([plant.stage, monster::GROWN], [left, LIFETIME])
        },
    );
    let rarity = plant.map_or(0, MonsterPlant::rarity);
    for number in [
        level,
        highest,
        pet.experience,
        pet.goal(),
        energy,
        vigour,
        pet.needs.happiness,
        FULL,
        pet.respect,
        pet.owner.id,
        pet.days(now).saturating_add(1),
    ] {
        packet.write_i32(number);
    }
    packet.write_string(&pet.owner.name)?;
    packet.write_i32(rarity);
    packet.write_bool(may_ride);
    // Whether it is they who are on it.
    packet.write_bool(rides);
    packet.write_i32(0);
    packet.write_i32(i32::from(is_for_all));
    // What there is to say of plants: whether they breed, are grown and are dead, how rare they are,
    // and how long they live, have to live, and have left until they are grown.
    let flags = plant.map_or([false, true, false, false], |plant| standing(plant, now));
    let [may_breed, is_growing, is_dead, is_public] = flags;
    for flag in [may_breed, is_growing, is_dead] {
        packet.write_bool(flag);
    }
    packet.write_i32(rarity);
    packet.write_i32(LIFETIME);
    packet.write_i32(plant.map_or(0, |plant| plant.left(now)));
    packet.write_i32(pet.grows_for(now));
    packet.write_bool(is_public);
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

/// What can be done with a pet now: whether it can breed, is still growing, is dead, and is there for others to breed
/// theirs with. Only plants ever are. `now` is in seconds since 1970.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn pleased(pet: &Pet, unit: i32, now: i64) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PLEASED);
    packet.write_i32(unit);
    packet.write_i32(pet.id.get());
    let flags = pet.plant().map_or([false; 4], |plant| standing(plant, now));
    for flag in flags {
        packet.write_bool(flag);
    }
    Packet::seal(packet)
}

/// Somebody has given a plant water, which is 0, or light, which is 1.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn supplemented(pet: PetId, user: i32, kind: i32) -> Result<Packet, WriteError> {
    numbers(SUPPLEMENTED, &[pet.get(), user, kind])
}

/// What comes of asking somebody whether their plant may breed with another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Courted {
    /// Nothing does.
    Off,
    /// They have said yes.
    On,
    /// They are asked, for the first of these and with the second.
    Asked(PetId, PetId),
}

/// Tells somebody what comes of breeding their plant.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn courted(how: Courted) -> Result<Packet, WriteError> {
    let numbers_ = match how {
        Courted::Off => [1, 0, 0],
        Courted::On => [2, 0, 0],
        Courted::Asked(theirs, other) => [3, theirs.get(), other.get()],
    };
    numbers(COURTED, &numbers_)
}

/// A seed that came of two plants, for its owner to see.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeedShown {
    /// Which piece of furniture it is.
    pub item: ItemId,
    /// The number of its drawing.
    pub sprite: i32,
    /// What it is called in the catalogue.
    pub name: String,
    /// Whose it is.
    pub owner: crate::furniture::Owner,
    /// How rare its plant was.
    pub rarity: i32,
    /// Whether it is of the rare kind.
    pub is_rare: bool,
}

/// Shows somebody the seeds that came of two plants: that of the one and that of the other, where there is one.
///
/// # Errors
///
/// [`WriteError`] when a name is too long to send.
pub fn seeds(both: &[Option<SeedShown>; 2]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SEEDS);
    for seed in both {
        let seed = seed.as_ref();
        packet.write_i32(seed.map_or(0, |seed| seed.item.shown()));
        packet.write_i32(seed.map_or(0, |seed| seed.sprite));
        packet.write_string(seed.map_or("", |seed| &seed.name))?;
        packet.write_i32(seed.map_or(0, |seed| seed.owner.id));
        packet.write_string(seed.map_or("", |seed| &seed.owner.name))?;
        packet.write_i32(seed.map_or(0, |seed| seed.rarity));
        packet.write_bool(seed.is_some_and(|seed| seed.is_rare));
    }
    Packet::seal(packet)
}

/// Why a pet does not go to a nest to breed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoNest {
    /// There is none.
    Nowhere,
    /// There is none for its kind.
    NoneSuitable,
    /// There are two in every one.
    Full,
    /// It is in one.
    InOneAlready,
    /// It cannot get there.
    OutOfReach,
    /// It is too tired.
    TooTired,
}

/// Tells somebody why their pet does not go to a nest to breed.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn no_nest(why: NoNest) -> Result<Packet, WriteError> {
    let number = match why {
        NoNest::Nowhere => 0,
        NoNest::NoneSuitable => 1,
        NoNest::Full => 2,
        NoNest::InOneAlready => 4,
        NoNest::OutOfReach => 5,
        NoNest::TooTired => 6,
    };
    numbers(NO_NEST, &[number])
}

/// Asks somebody what the young of two in a nest is to be called, and shows how likely each kind of it is.
///
/// # Errors
///
/// [`WriteError`] when a name is too long to send.
pub fn breeding(nest: ItemId, pets: [&Pet; 2], young: &Young) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PARENTS);
    packet.write_i32(nest.shown());
    for pet in pets {
        packet.write_i32(pet.id.get());
        packet.write_string(&pet.name)?;
        packet.write_i32(pet.level());
        packet.write_string(&pet.colour)?;
        packet.write_string(&pet.owner.name)?;
    }
    let chances = chances(pets.map(Pet::level));
    packet.write_i32(length(chances.len()));
    // The rarest come first.
    for (rarity, chance) in (1..).zip(chances).collect::<Vec<_>>().into_iter().rev() {
        packet.write_i32(chance);
        let breeds = young.as_rare_as(rarity);
        packet.write_i32(length(breeds.clone().count()));
        for breed in breeds {
            packet.write_i32(breed);
        }
    }
    packet.write_i32(young.species);
    Packet::seal(packet)
}

/// What comes of naming the young of two in a nest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NestAnswer {
    /// It is seen to, or the nest is left alone. Either way there is nothing more to ask.
    Done,
    /// The nest is not waiting for a name.
    NoNest,
    /// The two are not in it any more, or neither is theirs.
    NoParents,
    /// The name will not do.
    BadName,
}

/// Tells somebody what comes of naming the young of two in a nest.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn nest_answered(nest: ItemId, answer: NestAnswer) -> Result<Packet, WriteError> {
    let number = match answer {
        NestAnswer::Done => 0,
        NestAnswer::NoNest => 1,
        NestAnswer::NoParents => 2,
        NestAnswer::BadName => 3,
    };
    numbers(NEST_ANSWERED, &[nest.shown(), number])
}

/// Tells somebody which pet has come out of a nest for them, and how rare it is: nought is the rarest.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn born(pet: PetId, rarity: i32) -> Result<Packet, WriteError> {
    numbers(BORN, &[pet.get(), rarity])
}

/// Tells somebody what it costs to have a pet retire. `None` is that none does in this hotel.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn retirement_price(price: Option<i32>) -> Result<Packet, WriteError> {
    numbers(PRICE, &[price.unwrap_or(-1)])
}

/// What comes of having a pet retire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Retirement {
    /// It has.
    Done,
    /// None does in this hotel.
    NotOffered,
    /// It is not theirs, or it is in a room.
    NotYours,
    /// They cannot pay for it.
    TooDear,
    /// It could not be written down.
    Failed,
}

/// Tells somebody what comes of having a pet retire.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn retired(pet: PetId, how: Retirement) -> Result<Packet, WriteError> {
    let number = match how {
        Retirement::Done => 0,
        Retirement::NotOffered => 1,
        Retirement::NotYours => 2,
        Retirement::TooDear => 3,
        Retirement::Failed => 4,
    };
    numbers(RETIRED, &[pet.get(), number])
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
    packet.write_i32(id.shown());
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
    packet.write_i32(id.shown());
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
