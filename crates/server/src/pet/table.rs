//! Everybody's pets, and what the hotel knows of animals.

use std::collections::{BTreeMap, HashMap, HashSet};

use mysql::prelude::Queryable;
use mysql::{PooledConn, Row, TxOpts, params};
use polaris_game::floor::{Direction, Position};
use polaris_game::furniture::Owner;
use polaris_game::room::pet::{
    Horse, Lodging, Looks, MonsterPlant, Moods, Needs, Species, Teaching, Uses, Vocal, Young,
};
use polaris_game::walking::Status;
use polaris_game::{Pet, PetId};
use polaris_persistence::Prepared;

use super::attire::saddle;
use super::{Breed, Fauna, Unpacking, Whereabouts};
use crate::furniture::{StoredItem, table as furniture};
use crate::shop::till::id_of;
use crate::store::{Columns, StoreError};

type Conn = Prepared<PooledConn>;

const HORSE: i32 = 15;
/// Plants, which grow in place of learning.
pub(super) const MONSTER_PLANT: i32 = 16;
const GNOME: i32 = 26;
const LEPRECHAUN: i32 = 27;

/// The young of an animal that has none.
const NO_YOUNG: i32 = -1;

/// The room of a pet that is in none.
const NO_ROOM: i32 = 0;

/// Where a pet is that is nowhere on a floor.
const NOWHERE: Position = Position::new(u16::MAX, u16::MAX);

/// How many of somebody's pets they are told the whereabouts of.
const MOST_FOUND: i32 = 200;

/// Pets, with the names of their owners and what there is to the saddles of horses. What they are to
/// be of follows.
const PETS: &str = "SELECT p.*, u.username AS owner_name, s.item_name AS saddle_name, \
        s.customparams AS saddle_look, s.id AS saddle_article \
    FROM users_pets p \
    JOIN users u ON u.id = p.user_id \
    LEFT JOIN items_base s ON s.id = p.saddle_item_id ";

/// The pets in a room.
pub(crate) fn in_room(
    conn: &mut Conn,
    room: i32,
    fauna: &Fauna,
) -> Result<Vec<Lodging>, StoreError> {
    let rows: Vec<Row> = conn.exec(format!("{PETS} WHERE p.room_id = ? ORDER BY p.id"), (room,))?;
    rows.into_iter()
        .map(|row| lodging(&mut Columns(row), fauna))
        .collect()
}

/// The pets somebody has that are in no room.
pub(crate) fn of_user(conn: &mut Conn, user: i32, fauna: &Fauna) -> Result<Vec<Pet>, StoreError> {
    let rows: Vec<Row> = conn.exec(
        format!("{PETS} WHERE p.user_id = ? AND p.room_id = 0 ORDER BY p.id"),
        (user,),
    )?;
    rows.into_iter()
        .map(|row| Ok(lodging(&mut Columns(row), fauna)?.pet))
        .collect()
}

/// One pet, if there is such a one.
pub(crate) fn one<C: Queryable>(
    conn: &mut Prepared<C>,
    pet: i32,
    fauna: &Fauna,
) -> Result<Option<Pet>, StoreError> {
    let row: Option<Row> = conn.exec_first(format!("{PETS} WHERE p.id = ?"), (pet,))?;
    row.map(|row| Ok(lodging(&mut Columns(row), fauna)?.pet))
        .transpose()
}

/// Has a pet come out of a box, which is gone then, and a piece it lies in. `None` when there is no such box of theirs.
pub(crate) fn unpack(
    conn: &mut Conn,
    unpacking: &Unpacking,
    fauna: &Fauna,
) -> Result<Option<(Pet, Option<StoredItem>)>, StoreError> {
    let Unpacking {
        item,
        owner,
        name,
        pet,
        nest,
        now,
    } = unpacking;
    let mut work = conn.transaction(TxOpts::default())?;
    let gone = work
        .exec_iter(
            "DELETE FROM items WHERE id = ? AND user_id = ?",
            (item, owner),
        )?
        .affected_rows();
    if gone != 1 {
        work.rollback()?;
        return Ok(None);
    }
    let born = id_of(&work.exec_iter(
        "INSERT INTO users_pets (user_id, room_id, name, race, type, color, experience, \
             energy, respect, created) VALUES (?, 0, ?, ?, ?, ?, 0, 100, 0, ?)",
        (owner, name, pet.breed, pet.species, &pet.colour, now),
    )?);
    if let Some(looks) = &pet.looks {
        work.exec_drop(
            "UPDATE users_pets SET gnome_data = ? WHERE id = ?",
            (looks, born),
        )?;
    }
    let Some(born) = one(&mut work, born, fauna)? else {
        work.rollback()?;
        return Ok(None);
    };
    let mut lies_in = None;
    if let Some(article) = nest {
        let nest = id_of(&work.exec_iter(
            "INSERT INTO items (user_id, item_id, extra_data, limited_data) VALUES (?, ?, '', '0:0')",
            (owner, article),
        )?);
        lies_in = furniture::one(&mut work, nest)?;
    }
    work.commit()?;
    Ok(Some((born, lies_in)))
}

/// Where the pets of somebody are that are in a room.
pub(crate) fn whereabouts(conn: &mut Conn, user: i32) -> Result<Vec<Whereabouts>, StoreError> {
    let rows: Vec<Row> = conn.exec(
        "SELECT p.id, p.name, p.type, p.race, p.color, p.room_id, r.name AS room_name \
         FROM users_pets p JOIN rooms r ON r.id = p.room_id \
         WHERE p.user_id = ? ORDER BY r.name, p.name, p.id LIMIT ?",
        (user, MOST_FOUND),
    )?;
    let pets = rows.into_iter().map(|row| {
        let mut row = Columns(row);
        Ok(Whereabouts {
            pet: PetId::new(row.get("id")?),
            name: row.get("name")?,
            species: row.get("type")?,
            breed: row.get("race")?,
            colour: row.get("color")?,
            room: row.get("room_id")?,
            room_name: row.get("room_name")?,
        })
    });
    pets.collect()
}

/// Writes down that a pet is in no room, and how it is.
pub(crate) fn put_away(conn: &mut Conn, pet: &Pet) -> Result<(), StoreError> {
    let nowhere = Lodging {
        pet: pet.clone(),
        position: Position::new(0, 0),
        height: 0.0,
        facing: Direction::North,
    };
    put(conn, NO_ROOM, &nowhere)
}

/// Writes down where in a room a pet is, and how it is.
pub(crate) fn put(conn: &mut Conn, room: i32, lodging: &Lodging) -> Result<(), StoreError> {
    let pet = &lodging.pet;
    if let Looks::Horse(horse) = &pet.looks {
        put_horse(conn, pet, horse)?;
    }
    // A plant goes by its looks, and its name may be longer than there is room for.
    let mut name = pet.name.as_str();
    if let Looks::Plant(plant) = &pet.looks {
        put_plant(conn, pet.id, plant, pet.born)?;
        name = "";
    }
    Ok(conn.exec_drop(
        "UPDATE users_pets SET room_id = :room, name = :name, experience = :experience, \
             happiness = :happiness, energy = :energy, hunger = :hunger, thirst = :thirst, \
             respect = :respect, x = :x, y = :y, z = :z, rot = :facing \
         WHERE id = :id",
        params! {
            "id" => pet.id.get(),
            "room" => room,
            "name" => name,
            "experience" => pet.experience,
            "happiness" => pet.needs.happiness,
            "energy" => pet.needs.energy,
            "hunger" => pet.needs.hunger,
            "thirst" => pet.needs.thirst,
            "respect" => pet.respect,
            "x" => lodging.position.x,
            "y" => lodging.position.y,
            "z" => lodging.height,
            "facing" => lodging.facing.rotation(),
        },
    )?)
}

/// Writes down how a plant looks and is, and when it was planted.
pub(super) fn put_plant<C: Queryable>(
    conn: &mut Prepared<C>,
    pet: PetId,
    plant: &MonsterPlant,
    born: i64,
) -> Result<(), StoreError> {
    let flag = |is_so: bool| if is_so { "1" } else { "0" };
    let ([nose, nose_hue], [eyes, eyes_hue], [mouth, mouth_hue]) =
        (plant.nose, plant.eyes, plant.mouth);
    Ok(conn.exec_drop(
        "UPDATE users_pets SET mp_type = :body, mp_color = :hue, mp_nose = :nose, \
             mp_nose_color = :nose_hue, mp_eyes = :eyes, mp_eyes_color = :eyes_hue, \
             mp_mouth = :mouth, mp_mouth_color = :mouth_hue, mp_death_timestamp = :dies_at, \
             mp_breedable = :may_breed, mp_allow_breed = :is_public, mp_is_dead = :has_died, \
             created = :born \
         WHERE id = :id",
        params! {
            "body" => plant.body,
            "hue" => plant.hue,
            nose,
            nose_hue,
            eyes,
            eyes_hue,
            mouth,
            mouth_hue,
            "dies_at" => plant.dies_at,
            "may_breed" => flag(plant.may_breed),
            "is_public" => flag(plant.is_public),
            "has_died" => plant.has_died,
            born,
            "id" => pet.get(),
        },
    )?)
}

/// Writes down how a horse looks. Which saddle it had on last stays known once it is off.
fn put_horse(conn: &mut Conn, pet: &Pet, horse: &Horse) -> Result<(), StoreError> {
    let article = horse.saddle.map(|saddle| saddle.article);
    Ok(conn.exec_drop(
        "UPDATE users_pets SET race = ?, hair_style = ?, hair_color = ?, saddle = ?, ride = ?, \
             saddle_item_id = COALESCE(?, saddle_item_id) WHERE id = ?",
        (
            pet.breed,
            horse.mane,
            horse.mane_colour,
            if horse.saddle.is_some() { "1" } else { "0" },
            if horse.is_for_all { "1" } else { "0" },
            article.filter(|&article| article > 0),
            pet.id.get(),
        ),
    )?)
}

/// Does away with pets, unless one is in a room.
pub(crate) fn delete(conn: &mut Conn, pets: &[PetId]) -> Result<(), StoreError> {
    for pet in pets {
        conn.exec_drop(
            "DELETE FROM users_pets WHERE id = ? AND room_id = 0",
            (pet.get(),),
        )?;
    }
    Ok(())
}

/// Everything the hotel knows of animals.
pub(crate) fn fauna(conn: &mut Conn) -> Result<Fauna, StoreError> {
    let mut species = BTreeMap::new();
    let rows: Vec<(i32, String, String, String, Option<String>)> = conn.exec(
        "SELECT pet_type, happy_actions, tired_actions, random_actions, can_swim FROM pet_actions \
         ORDER BY pet_type",
        (),
    )?;
    let mut families = families(conn)?;
    for (number, happy, sad, any, swims) in rows {
        let (name, young) = families.remove(&number).unwrap_or_default();
        let moods = Moods {
            happy: statuses(&happy),
            sad: statuses(&sad),
            any: statuses(&any),
        };
        species.insert(
            number,
            Species {
                number,
                moods,
                swims: swims.as_deref() == Some("1"),
                name,
                young,
                ..Species::default()
            },
        );
    }
    read_tricks(conn, &mut species)?;
    read_vocals(conn, &mut species)?;
    read_uses(conn, &mut species)?;
    let fauna: Fauna = species.into_values().collect();
    Ok(fauna.with_breeds(breeds(conn)?))
}

/// What every animal is called, and what two of them can have, if anything.
fn families(conn: &mut Conn) -> Result<HashMap<i32, (String, Option<Young>)>, StoreError> {
    let mut breeds: HashMap<i32, Vec<(i32, i32)>> = HashMap::new();
    let rows: Vec<(i32, i32, i32)> = conn.exec(
        "SELECT pet_type, rarity_level, breed FROM pet_breeding_races ORDER BY rarity_level, breed",
        (),
    )?;
    for (species, rarity, breed) in rows {
        breeds.entry(species).or_default().push((rarity, breed));
    }
    let rows: Vec<(i32, String, i32)> = conn.exec(
        "SELECT pet_type, pet_name, offspring_type FROM pet_actions",
        (),
    )?;
    let families = rows.into_iter().map(|(number, name, species)| {
        let breeds = breeds.get(&species).cloned().unwrap_or_default();
        let young = (species != NO_YOUNG).then_some(Young { species, breeds });
        (number, (name, young))
    });
    Ok(families.collect())
}

/// Every breed that is sold, in order.
fn breeds(conn: &mut Conn) -> Result<Vec<Breed>, StoreError> {
    let rows: Vec<Row> = conn.exec(
        "SELECT race, color_one, color_two, has_color_one, has_color_two, club_only \
         FROM pet_breeds ORDER BY race, color_one, color_two",
        (),
    )?;
    let breeds = rows.into_iter().map(|row| {
        let mut row = Columns(row);
        Ok(Breed {
            species: row.get("race")?,
            colours: (row.get("color_one")?, row.get("color_two")?),
            has_colours: (row.flag("has_color_one")?, row.flag("has_color_two")?),
            is_for_the_club: row.flag("club_only")?,
        })
    });
    breeds.collect()
}

/// What an animal is seen doing, by the client's words for it.
fn statuses(list: &str) -> Vec<Status> {
    let words = list
        .split(';')
        .map(str::trim)
        .filter(|word| !word.is_empty());
    words
        .filter_map(|word| {
            let status = Status::named(word);
            if status.is_none() {
                tracing::warn!(word, "nobody knows how to do that: no pet does");
            }
            status
        })
        .collect()
}

fn read_tricks(conn: &mut Conn, known: &mut BTreeMap<i32, Species>) -> Result<(), StoreError> {
    let rows: Vec<(i32, i32, String, i32, i32, i32, i32)> = conn.exec(
        "SELECT c.pet_id, d.command_id, d.text, d.required_level, d.reward_xp, d.cost_happiness, \
             d.cost_energy \
         FROM pet_commands c JOIN pet_commands_data d ON d.command_id = c.command_id \
         ORDER BY c.pet_id, d.required_level, d.command_id",
        (),
    )?;
    for (species, number, word, level, experience, happiness, energy) in rows {
        if let Some(species) = known.get_mut(&species) {
            species.tricks.push(Teaching {
                number,
                word,
                level,
                experience,
                happiness,
                energy,
            });
        }
    }
    Ok(())
}

fn read_vocals(conn: &mut Conn, known: &mut BTreeMap<i32, Species>) -> Result<(), StoreError> {
    let rows: Vec<(i32, String, String)> =
        conn.exec("SELECT pet_id, type, message FROM pet_vocals", ())?;
    for (whose, kind, line) in rows {
        let Some(&vocal) = Vocal::ALL
            .iter()
            .find(|vocal| vocal.key().eq_ignore_ascii_case(&kind))
        else {
            continue;
        };
        // One of nobody's is for all of them.
        for species in known.values_mut() {
            if whose < 0 || whose == species.number {
                let lines = species.vocals.entry(vocal).or_default();
                lines.push(line.clone());
            }
        }
    }
    Ok(())
}

fn read_uses(conn: &mut Conn, known: &mut BTreeMap<i32, Species>) -> Result<(), StoreError> {
    let rows: Vec<(i32, i32, String)> = conn.exec(
        "SELECT p.pet_id, i.id, i.interaction_type \
         FROM pet_items p JOIN items_base i ON i.id = p.item_id",
        (),
    )?;
    for (whose, item, behaviour) in rows {
        for species in known.values_mut() {
            if (whose == -1 || whose == species.number)
                && let Some(these) = uses_of(&mut species.uses, &behaviour)
            {
                these.get_or_insert_default().insert(item);
            }
        }
    }
    Ok(())
}

/// Which of the things an animal has a use for are furniture that behaves like this.
fn uses_of<'a>(uses: &'a mut Uses, behaviour: &str) -> Option<&'a mut Option<HashSet<i32>>> {
    match behaviour.to_ascii_lowercase().as_str() {
        "nest" => Some(&mut uses.nests),
        "pet_food" => Some(&mut uses.food),
        "pet_drink" => Some(&mut uses.drinks),
        "pet_toy" | "pet_trampoline" => Some(&mut uses.toys),
        _ => None,
    }
}

fn lodging(row: &mut Columns, fauna: &Fauna) -> Result<Lodging, StoreError> {
    let (x, y): (i32, i32) = (row.get("x")?, row.get("y")?);
    let position = u16::try_from(x).ok().zip(u16::try_from(y).ok());
    let species = row.get("type")?;
    let looks = looks(row, species)?;
    let name = match &looks {
        Looks::Plant(plant) => plant.name(),
        _ => row.get("name")?,
    };
    Ok(Lodging {
        pet: Pet {
            id: PetId::new(row.get("id")?),
            name,
            owner: Owner {
                id: row.get("user_id")?,
                name: row.get::<String>("owner_name")?.into(),
            },
            species: fauna.species(species),
            breed: row.get("race")?,
            colour: row.get("color")?,
            looks,
            needs: Needs {
                happiness: row.get("happiness")?,
                energy: row.get("energy")?,
                hunger: row.get("hunger")?,
                thirst: row.get("thirst")?,
            },
            experience: row.get("experience")?,
            respect: row.get("respect")?,
            born: row.get("created")?,
        },
        position: position.map_or(NOWHERE, |(x, y)| Position::new(x, y)),
        height: row.get("z")?,
        facing: Direction::from_rotation(row.get("rot")?),
    })
}

fn looks(row: &mut Columns, species: i32) -> Result<Looks, StoreError> {
    Ok(match species {
        HORSE => {
            let saddle = saddle(
                row.get_or("saddle_article", 0)?,
                &row.get_or::<String>("saddle_name", String::new())?,
                &row.get_or::<String>("saddle_look", String::new())?,
            );
            Looks::Horse(Horse {
                mane: row.get("hair_style")?,
                mane_colour: row.get("hair_color")?,
                saddle: row.flag("saddle")?.then_some(saddle),
                is_for_all: row.flag("ride")?,
            })
        }
        GNOME | LEPRECHAUN => Looks::Gnome(row.get("gnome_data")?),
        MONSTER_PLANT => Looks::Plant(MonsterPlant {
            body: row.get("mp_type")?,
            hue: row.get("mp_color")?,
            nose: [row.get("mp_nose")?, row.get("mp_nose_color")?],
            eyes: [row.get("mp_eyes")?, row.get("mp_eyes_color")?],
            mouth: [row.get("mp_mouth")?, row.get("mp_mouth_color")?],
            dies_at: row.get("mp_death_timestamp")?,
            may_breed: row.flag("mp_breedable")?,
            is_public: row.flag("mp_allow_breed")?,
            has_died: row.get::<i32>("mp_is_dead")? == 1,
            stage: 0,
        }),
        _ => Looks::Plain,
    })
}

#[cfg(test)]
mod tests {
    use polaris_game::walking::Status;

    use super::statuses;

    #[test]
    fn what_nobody_can_do_no_pet_does() {
        assert_eq!(
            statuses("lay; SIT;;fly"),
            [Status::Lay, Status::Sit],
            "the client's words, in capitals or not"
        );
        assert_eq!(statuses(""), []);
    }
}
