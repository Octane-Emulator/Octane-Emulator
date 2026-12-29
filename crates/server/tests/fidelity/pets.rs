//! What a client is told of where somebody's pets are and how one is, and what one may be called.

use polaris_game::room::pet::packet::NameFault;
use polaris_game::room::pet::{Condition, Needs};
use polaris_game::{Pet, PetId};
use polaris_server::command::PetInfo;
use polaris_server::command::packet::Window;
use polaris_server::knowledge::Texts;
use polaris_server::pet::{Whereabouts, packet};
use polaris_server::{House, sample};

use crate::{Fields, lines_of};

const GOLDEN: &str = include_str!("../golden/pets.txt");

fn lines(kind: &str) -> impl Iterator<Item = Fields> {
    lines_of(GOLDEN, kind)
}

#[test]
fn a_pet_may_be_called_the_same() {
    let care = House::default().pets;
    let mut only_here = Vec::new();
    for mut line in lines("name") {
        let name = line.unescaped();
        let theirs = match line.read() {
            0 => Ok(()),
            1 => Err(NameFault::TooShort),
            2 => Err(NameFault::TooLong),
            3 => Err(NameFault::BadCharacters),
            other => panic!("no such fault: {other}"),
        };
        let ours = care.check_name(&name, str::to_owned);
        if ours != theirs {
            assert_eq!(ours, Ok(()), "{name:?}");
            only_here.push(name);
        }
    }
    // Signs that stand for a number or a letter, and are neither.
    assert_eq!(only_here, ["x²y", "Ⅷabc", "½abc", "ⓐbc"]);
}

#[test]
fn where_pets_are_is_told_the_same() {
    let mut out = lines("out");
    let mut pet = || {
        let mut line = out.next().expect("another pet");
        Whereabouts {
            pet: PetId::new(line.read()),
            name: line.unescaped(),
            species: line.read(),
            breed: line.read(),
            colour: line.text(),
            room: line.read(),
            room_name: line.unescaped(),
        }
    };
    // The first tells of none, the next of one more every time.
    for (count, mut line) in lines("found").enumerate() {
        let pets: Vec<Whereabouts> = (0..count).map(|_| pet()).collect();
        line.compare("whereabouts", &packet::whereabouts(&pets).unwrap());
    }
}

#[test]
fn how_a_pet_is_is_told_the_same() {
    const NOW: i64 = 1_800_000_000;
    let words = PetInfo::new(&Texts::default(), Window::Plain);
    for mut line in lines("info") {
        let (id, name, age): (i32, String, i64) = (line.read(), line.unescaped(), line.read());
        let experience = line.read();
        let pet = Pet {
            name,
            born: NOW - age,
            experience,
            needs: Needs {
                happiness: line.read(),
                energy: line.read(),
                hunger: line.read(),
                thirst: line.read(),
            },
            respect: line.read(),
            ..sample::pet(id, 1)
        };
        let doing: &'static str = line.text().leak();
        let condition = Condition {
            pet,
            doing: Some(doing).filter(|doing| *doing != "-"),
            may_roam: line.read(),
        };
        line.compare("info", &words.about(&condition, NOW).unwrap());
    }
}
