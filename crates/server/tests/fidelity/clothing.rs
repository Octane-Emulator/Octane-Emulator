//! Clothing that is sold, held to what the emulator's own classes answered.

use polaris_server::clothing::{Additions, Cloth, Clothing, additions, packet, sets_in};

fn golden() -> String {
    let path = std::env::var("POLARIS_CLOTHES_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/clothes.txt").into()
    });
    std::fs::read_to_string(path).unwrap()
}

fn pairs(text: &str) -> Vec<(String, String)> {
    text.split_terminator(';')
        .map(|pair| pair.split_once('|').unwrap())
        .map(|(name, sets)| (name.to_owned(), sets.to_owned()))
        .collect()
}

fn cloth(text: &str) -> Cloth {
    let (id, sets) = text.split_once(':').unwrap();
    Cloth {
        id: id.parse().unwrap(),
        name: format!("clothing_{id}"),
        sets: sets.split(',').map(|set| set.parse().unwrap()).collect(),
    }
}

#[test]
#[ignore = "clothes.txt is made, and is still to be put into tests/golden by hand"]
fn clothing_is_listed_and_told_of_as_in_the_emulator() {
    let mut compared = 0;
    for line in golden().lines().filter(|line| !line.starts_with('#')) {
        let (what, right) = line.split_once('\t').unwrap();
        let (sort, of) = what.split_once(' ').unwrap();
        let ours = match sort {
            "wardrobe" => {
                let (has, all) = of.split_once(' ').unwrap();
                let all: Clothing = all.split_terminator(';').map(cloth).collect();
                let packet = packet::wardrobe(&all, &[has.parse().unwrap()], &[]).unwrap();
                super::hex(&packet)
            }
            "sets" => sets_in(&of.replace("\\t", "\t")).unwrap_or_else(|| "null".to_owned()),
            _ => {
                let (furniture, listed) = of.split_once('/').unwrap();
                let Additions { missing, empty } = additions(&pairs(furniture), &pairs(listed));
                let plain = |pairs: Vec<(String, String)>| {
                    let pairs = pairs.iter().map(|(name, sets)| format!("{name}|{sets};"));
                    pairs.collect::<Vec<_>>().concat()
                };
                format!("{}/{}", plain(missing), plain(empty))
            }
        };
        assert_eq!(ours, right, "{what}");
        compared += 1;
    }
    assert!(compared > 450);
}
