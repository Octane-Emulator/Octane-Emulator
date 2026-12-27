//! Everybody's pets, and what the hotel knows of animals.

use std::collections::{BTreeMap, HashSet};

use mysql::prelude::Queryable;
use mysql::{PooledConn, Row, TxOpts, params};
use polaris_game::floor::{Direction, Position};
use polaris_game::furniture::Owner;
use polaris_game::room::pet::{
    Horse, Lodging, Looks, Moods, Needs, Saddle, Species, Teaching, Uses, Vocal,
};
use polaris_game::walking::Status;
use polaris_game::{Pet, PetId};
use polaris_persistence::Prepared;

use super::{Breed, Fauna, Unpacking, Whereabouts};
use crate::furniture::{StoredItem, table as furniture};
use crate::shop::till::id_of;
use crate::store::{Columns, StoreError};

type Conn = Prepared<PooledConn>;

const HORSE: i32 = 15;
/// Plants that grow in place of learning, which this hotel leaves alone.
const MONSTER_PLANT: i32 = 16;
const GNOME: i32 = 26;
const LEPRECHAUN: i32 = 27;

/// The room of a pet that is in none.
const NO_ROOM: i32 = 0;

/// Where a pet is that is nowhere on a floor.
const NOWHERE: Position = Position::new(u16::MAX, u16::MAX);

/// How many of somebody's pets they are told the whereabouts of.
const MOST_FOUND: i32 = 200;

/// Pets, with the names of their owners and what there is to the saddles of horses. What they are to
/// be of follows.
const PETS: &str = "SELECT p.*, u.username AS owner_name, s.item_name AS saddle_name, \
        s.customparams AS saddle_look \
    FROM users_pets p \
    JOIN users u ON u.id = p.user_id \
    LEFT JOIN items_base s ON s.id = p.saddle_item_id ";

/// The pets in a room.
pub(crate) fn in_room(
    conn: &mut Conn,
    room: i32,
    fauna: &Fauna,
) -> Result<Vec<Lodging>, StoreError> {
    let rows: Vec<Row> = conn.exec(
        format!("{PETS} WHERE p.room_id = ? AND p.type <> ? ORDER BY p.id"),
        (room, MONSTER_PLANT),
    )?;
    rows.into_iter()
        .map(|row| lodging(&mut Columns(row), fauna))
        .collect()
}

/// The pets somebody has that are in no room.
pub(crate) fn of_user(conn: &mut Conn, user: i32, fauna: &Fauna) -> Result<Vec<Pet>, StoreError> {
    let rows: Vec<Row> = conn.exec(
        format!("{PETS} WHERE p.user_id = ? AND p.room_id = 0 AND p.type <> ? ORDER BY p.id"),
        (user, MONSTER_PLANT),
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
    Ok(conn.exec_drop(
        "UPDATE users_pets SET room_id = :room, name = :name, experience = :experience, \
             happiness = :happiness, energy = :energy, hunger = :hunger, thirst = :thirst, \
             respect = :respect, x = :x, y = :y, z = :z, rot = :facing \
         WHERE id = :id",
        params! {
            "id" => pet.id.get(),
            "room" => room,
            "name" => &pet.name,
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
    for (number, happy, sad, any, swims) in rows {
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
    Ok(Lodging {
        pet: Pet {
            id: PetId::new(row.get("id")?),
            name: row.get("name")?,
            owner: Owner {
                id: row.get("user_id")?,
                name: row.get::<String>("owner_name")?.into(),
            },
            species: fauna.species(species),
            breed: row.get("race")?,
            colour: row.get("color")?,
            looks: looks(row, species)?,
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
        _ => Looks::Plain,
    })
}

/// The saddle a piece of furniture of this name is. It may say itself how it is drawn, in five
/// numbers: for which animal, on which layer, which part, in which colours, and how its rider sits.
fn saddle(name: &str, look: &str) -> Saddle {
    /// The layer of a horse that a saddle is drawn on.
    const LAYER: i32 = 4;

    let but_the_animal = look.split_whitespace().skip(1);
    let numbers: Option<Vec<i32>> = but_the_animal.map(|word| word.parse().ok()).collect();
    match numbers.as_deref() {
        Some(&[LAYER, part, palette, effect]) if part > 0 && palette >= 0 && effect > 0 => {
            Saddle { part, palette }
        }
        _ if name.eq_ignore_ascii_case("horse_saddle2") => Saddle {
            part: 10,
            palette: 0,
        },
        _ => Saddle {
            part: 9,
            palette: 0,
        },
    }
}

#[cfg(test)]
mod tests {
    use polaris_game::walking::Status;

    use super::{saddle, statuses};

    #[test]
    fn a_saddle_says_itself_how_it_is_drawn() {
        let drawn = |name, look| {
            let saddle = saddle(name, look);
            (saddle.part, saddle.palette)
        };
        assert_eq!(drawn("horse_saddle1", ""), (9, 0));
        assert_eq!(drawn("Horse_Saddle2", ""), (10, 0));
        assert_eq!(drawn("horse_saddle2", " 15 4  12 3 77 "), (12, 3));
        for unclear in [
            "15 4 12 3",
            "15 4 12 3 77 1",
            "15 3 12 3 77",
            "15 4 0 3 77",
            "15 4 12 -1 77",
            "15 4 12 3 0",
            "15 4 12 x 3 77",
        ] {
            assert_eq!(drawn("horse_saddle2", unclear), (10, 0), "{unclear:?}");
        }
    }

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
