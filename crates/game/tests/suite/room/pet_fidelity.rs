//! What clients are told of pets, and what pets are told, held to the reference implementation.
//!
//! `tests/golden/pets.txt` was written by the emulator's own classes. Its first lines say what each
//! field is.

use polaris_game::furniture::Owner;
use polaris_game::room::pet::packet::{self, NameFault, PetRefusal};
use polaris_game::room::pet::{Horse, Looks, Needs, Saddle, Species, Teaching, Words};
use polaris_game::{Direction, Pet, PetId, Position, Unit};
use polaris_protocol::Packet;

const GOLDEN: &str = include_str!("../../golden/pets.txt");

/// The number of dragons, who the emulator was asked about.
const DRAGON: i32 = 12;

/// The fields of one line, taken in order.
struct Fields(std::str::Split<'static, char>);

impl Fields {
    fn text(&mut self) -> String {
        let field = self.0.next().expect("another field");
        let mut text = String::new();
        let mut chars = field.chars();
        while let Some(char) = chars.next() {
            text.push(match char {
                '\\' => match chars.next() {
                    Some('n') => '\n',
                    Some('r') => '\r',
                    Some('t') => '\t',
                    other => other.expect("something after a backslash"),
                },
                other => other,
            });
        }
        text
    }

    fn read<T: std::str::FromStr>(&mut self) -> T {
        let field = self.text();
        field
            .parse()
            .unwrap_or_else(|_| panic!("a field that cannot be read: {field:?}"))
    }

    fn pet(&mut self) -> Pet {
        Pet {
            id: PetId::new(self.read()),
            name: self.text(),
            owner: Owner {
                id: self.read(),
                name: self.text().into(),
            },
            species: Species {
                number: self.read(),
                ..Species::default()
            }
            .into(),
            breed: self.read(),
            colour: self.text(),
            experience: self.read(),
            needs: Needs {
                happiness: self.read(),
                energy: self.read(),
                ..Needs::default()
            },
            respect: self.read(),
            looks: self.looks(),
            born: 0,
        }
    }

    fn looks(&mut self) -> Looks {
        match self.text().as_str() {
            "plain" => Looks::Plain,
            "gnome" => Looks::Gnome(self.text()),
            "horse" => {
                let (mane, mane_colour, is_saddled) = (self.read(), self.read(), self.read());
                let saddle = Saddle {
                    article: 0,
                    part: self.read(),
                    palette: self.read(),
                    effect: 77,
                };
                Looks::Horse(Horse {
                    mane,
                    mane_colour,
                    saddle: bool::then_some(is_saddled, saddle),
                    is_for_all: self.read(),
                })
            }
            other => panic!("looks that are none: {other}"),
        }
    }
}

fn hex(packet: &Packet) -> String {
    use std::fmt::Write;
    packet.frame().iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").unwrap();
        hex
    })
}

/// Every line of some kind, after the word for it.
fn lines(kind: &str) -> impl Iterator<Item = Fields> {
    GOLDEN
        .lines()
        .filter(move |line| line.split('\t').next() == Some(kind))
        .map(|line| {
            let mut fields = Fields(line.split('\t'));
            fields.text();
            fields
        })
}

fn dragons() -> Species {
    let tricks = lines("teaches").map(|mut line| Teaching {
        number: line.read(),
        word: line.text(),
        level: line.read(),
        experience: 0,
        happiness: 0,
        energy: 0,
    });
    Species {
        number: DRAGON,
        tricks: tricks.collect(),
        ..Species::default()
    }
}

#[test]
fn lists_of_pets_are_told_as_the_emulator_tells_them() {
    let (mut standing, mut kept) = (Vec::new(), Vec::new());
    let mut compared = 0;
    for line in GOLDEN.lines().filter(|line| !line.starts_with('#')) {
        let mut line = Fields(line.split('\t'));
        match line.text().as_str() {
            "pet" => {
                let pet = line.pet();
                let unit = Unit::new(
                    line.read(),
                    Position::new(line.read(), line.read()),
                    line.read(),
                    Direction::from_rotation(line.read()),
                );
                standing.push((pet, unit));
            }
            "keeps" => kept.push(line.pet()),
            "room" => {
                let ours = packet::pets(standing.iter().map(|(pet, unit)| (pet, unit)));
                assert_eq!(hex(&ours.unwrap()), line.text(), "{standing:#?}");
                standing.clear();
                compared += 1;
            }
            "kept" => {
                let ours = packet::inventory(&kept.iter().collect::<Vec<_>>());
                assert_eq!(hex(&ours.unwrap()), line.text(), "{kept:#?}");
                kept.clear();
                compared += 1;
            }
            _ => {}
        }
    }
    assert_eq!(compared, 51);
}

#[test]
fn a_pet_is_told_of_as_the_emulator_tells_of_it() {
    let mut compared = 0;
    for mut line in lines("alone") {
        let pet = line.pet();
        let (unit, amount) = (line.read(), line.read());
        for ours in [
            packet::learnt(pet.id, unit, amount),
            packet::grown(pet.id, unit, pet.level()),
            packet::grown_up(&pet),
            packet::scratched(&pet),
            packet::pleased(&pet, unit, 0),
            packet::added(&pet),
            packet::removed(pet.id),
        ] {
            assert_eq!(hex(&ours.unwrap()), line.text(), "{pet:#?}");
            compared += 1;
        }
    }
    for mut line in lines("information") {
        let pet = line.pet();
        let ours = packet::information(&pet, line.read(), line.read(), false);
        assert_eq!(hex(&ours.unwrap()), line.text(), "{pet:#?}");
        compared += 1;
    }
    assert_eq!(compared, 39 * 8);
}

#[test]
fn answers_are_those_of_the_emulator() {
    for mut line in lines("refused") {
        let ours = packet::refused(match line.read::<i32>() {
            1 => PetRefusal::NotWelcome,
            2 => PetRefusal::TooMany,
            3 => PetRefusal::NoSpace,
            4 => PetRefusal::SquareTaken,
            other => panic!("no such refusal: {other}"),
        });
        assert_eq!(hex(&ours.unwrap()), line.text());
    }
    for mut line in lines("renamed") {
        let pet = PetId::new(line.read());
        let result = match line.read::<i32>() {
            0 => Ok(()),
            1 => Err(NameFault::TooShort),
            2 => Err(NameFault::TooLong),
            3 => Err(NameFault::BadCharacters),
            4 => Err(NameFault::Unseemly),
            5 => Err(NameFault::NotYours),
            other => panic!("no such fault: {other}"),
        };
        assert_eq!(hex(&packet::renamed(pet, result).unwrap()), line.text());
    }
    for mut line in lines("young") {
        let ours = packet::too_young(line.read(), line.read());
        assert_eq!(hex(&ours.unwrap()), line.text());
    }
}

#[test]
fn a_dragon_can_be_told_what_the_emulator_says_it_can() {
    let mut line = lines("pet").next().unwrap();
    let mut dragon = Pet {
        species: dragons().into(),
        ..line.pet()
    };
    let mut compared = 0;
    for mut line in lines("tricks") {
        dragon.id = PetId::new(line.read());
        dragon.experience = line.read();
        let ours = packet::tricks(&dragon);
        assert_eq!(hex(&ours.unwrap()), line.text());
        compared += 1;
    }
    assert_eq!(compared, 5);
}

#[test]
fn a_dragon_understands_what_it_does_in_the_emulator() {
    let dragons = dragons();
    let mut understood = 0;
    for mut line in lines("asks") {
        let words = line.text();
        let said = line.text();
        let level = line.read();
        let trick = dragons
            .trick(&said, &Words::parse(&words), level)
            .map_or_else(|| "none".to_owned(), |trick| trick.number.to_string());
        assert_eq!(trick, line.text(), "{said:?} with {words:?} at {level}");
        understood += u32::from(trick != "none");
    }
    assert_eq!(understood, 65);
}

#[test]
fn pets_grow_as_they_do_in_the_emulator() {
    let pet = lines("pet").next().unwrap().pet();
    for mut line in lines("level") {
        let pet = Pet {
            experience: line.read(),
            ..pet.clone()
        };
        assert_eq!((pet.level(), pet.vigour()), (line.read(), line.read()));
    }
}
