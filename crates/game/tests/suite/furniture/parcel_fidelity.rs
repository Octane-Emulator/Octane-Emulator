//! Boxes with a pet in them and seeds, held to what the emulator's own classes answered.

use polaris_game::furniture::{ItemId, Parcel, packet, rarity, seeded};
use polaris_game::room::pet::packet::{NameFault, parcel, parcel_named};

use super::details_fidelity::{hex, item};

fn golden() -> String {
    let path = std::env::var("POLARIS_PARCELS_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/parcels.txt").into()
    });
    std::fs::read_to_string(path).unwrap()
}

fn answer(what: &str) -> String {
    let id = ItemId::new(5);
    let (subject, rest) = what.split_once(' ').unwrap();
    let parts: Vec<&str> = rest.split('|').collect();
    match (subject, parts.as_slice()) {
        ("seed", &[limited, state]) => {
            let state = if rarity(state).is_some() {
                state.to_owned()
            } else {
                seeded("thing", 20)
            };
            let seed = item("monsterplant_seed", limited == "true", &state);
            hex(&packet::floor_item_changed(&seed).unwrap())
        }
        ("roll", &[name, luck]) => seeded(name, luck.parse().unwrap()),
        ("box", &[name, details]) => Parcel::of(name, details).map_or_else(
            || "none".to_owned(),
            |parcel| {
                assert!(parcel.opens);
                format!("{} {}", parcel.species, parcel.nest.unwrap())
            },
        ),
        ("asks", &[name, details, state]) => {
            let figure = Parcel::of(name, details).unwrap().figure(state);
            hex(&parcel(id, figure.as_ref()).unwrap())
        }
        ("named", &[code, said]) => {
            let fault = match code {
                "0" => None,
                "1" => Some(NameFault::TooLong),
                "2" => Some(NameFault::TooShort),
                "3" => Some(NameFault::BadCharacters),
                _ => Some(NameFault::Unseemly),
            };
            hex(&parcel_named(id, fault.map_or(Ok(()), Err), said).unwrap())
        }
        _ => panic!("{what}"),
    }
}

#[test]
#[ignore = "parcels.txt is made, and is still to be put into tests/golden by hand"]
fn boxes_and_seeds_are_as_the_emulator_has_them() {
    let mut compared = 0;
    for line in golden().lines().filter(|line| !line.starts_with('#')) {
        let (what, right) = line.split_once('\t').unwrap();
        let what = what.replace('~', "\t");
        assert_eq!(answer(&what), right, "{what}");
        compared += 1;
    }
    assert!(compared > 2_000);
}
