//! What there is to win from the recycler and how it is drawn, held to what the emulator's own classes made of it.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::sync::Arc;

use polaris_protocol::Packet;
use polaris_server::furniture::{Article, Catalogue, Sort, packet::unwrapped};
use polaris_server::recycler::{Prize, Prizes, RecyclerCare, counts_for, day_on, packet};
use polaris_server::sample;

use super::hex;

fn number(text: &str) -> i32 {
    text.parse().unwrap()
}

/// All furniture up to a number, but for one in 40. One in five hangs on a wall.
fn article(id: i32) -> Article {
    let mut article = sample::article(id);
    let definition = Arc::make_mut(&mut article.definition);
    definition.name = format!("item_{id}");
    if id % 5 == 0 {
        definition.mount = polaris_game::furniture::Mount::Wall;
        article.sort = Sort::Wall;
    }
    article
}

/// What is told of one hotel, and how much of it is right.
#[derive(Default)]
struct Told {
    stored: Vec<(i32, Prize)>,
    chances: BTreeMap<i32, i32>,
}

impl Told {
    /// Whether what the emulator said of a hotel is said here as well. `None` is a line that says what there is in one.
    fn check(&mut self, line: &[&str], catalogue: &Catalogue) -> Option<()> {
        let care = || RecyclerCare::new(true, "", 0, 0, self.chances.clone());
        let prizes = || Prizes::new(self.stored.iter().copied(), catalogue);
        match line {
            ["hotel"] => *self = Self::default(),
            ["prize", level, article, bubble] => {
                let bubble = number(bubble);
                let prize = if bubble > 0 {
                    Prize::Bubble(bubble)
                } else {
                    Prize::Furniture(number(article))
                };
                self.stored.push((number(level), prize));
            }
            ["chance", level, chance] => {
                self.chances.insert(number(level), number(chance));
            }
            ["list", right] => {
                let told = packet::prizes(&prizes(), &care(), catalogue).unwrap();
                assert_eq!(hex(&told), *right);
                return Some(());
            }
            ["level", what, right] => {
                let prize = Prize::in_box(number(what)).unwrap();
                assert_eq!(prizes().level_of(prize), number(right), "{what}");
                return Some(());
            }
            ["draw", of, level, right] => {
                let of: Vec<i32> = of.split(',').map(number).collect();
                let mut at = 0;
                let mut below = |limit: i32| {
                    let drawn = of[at % of.len()].rem_euclid(limit);
                    at += 1;
                    drawn
                };
                let drawn = care().draw_level(&mut below);
                assert_eq!(drawn, number(level));
                let owned: HashSet<i32> = (30..42).step_by(2).collect();
                let prize = match prizes().draw(drawn, &owned, &mut below) {
                    None => "-".to_owned(),
                    Some(Prize::Furniture(_)) => "some".to_owned(),
                    Some(bubble) => bubble.number().to_string(),
                };
                assert_eq!(prize, *right, "{of:?}");
                return Some(());
            }
            _ => {
                single(line);
                return Some(());
            }
        }
        None
    }
}

/// The same for what does not depend on a hotel.
fn single(line: &[&str]) {
    let is = |packet: Packet, right: &str| assert_eq!(hex(&packet), right, "{line:?}");
    match line {
        ["finished", gives, right] => is(packet::finished(gives.parse().ok()).unwrap(), right),
        ["state", is_open, wait, right] => {
            is(packet::state(*is_open == "1", number(wait)).unwrap(), right);
        }
        ["bubble", bubble, right] => is(packet::bubble_opened(number(bubble)).unwrap(), right),
        ["removed", items, right] => {
            let items: Vec<i32> = items.split(',').map(number).collect();
            is(packet::items_removed(&items).unwrap(), right);
        }
        ["opened", id, day, right] => {
            let mut item = sample::item(6000, 1);
            item.definition = article(number(id)).definition;
            is(unwrapped(&item, Some(day)).unwrap(), right);
        }
        ["counts", level, right] => assert_eq!(counts_for(number(level)).join(","), *right),
        ["box", name, right] => {
            let care = RecyclerCare::new(true, name, 0, 0, BTreeMap::new());
            assert_eq!(care.gives_mystery_boxes, *right == "matic_box", "{name:?}");
        }
        ["day", name, day, right] => {
            let at = i64::from(number(day)) * 86_400 + 5;
            assert_eq!(day_on(name, at, "UTC"), *right);
        }
        ["clamp", is, costs, pause] => {
            let care = RecyclerCare::new(true, "", number(is), number(is), BTreeMap::new());
            assert_eq!(care.costs, number(costs));
            assert_eq!(care.pause, i64::from(number(pause)));
        }
        _ => panic!("{line:?}"),
    }
}

#[test]
#[ignore = "recycler.txt is made, and is still to be put into tests/golden by hand"]
fn prizes_are_drawn_and_told_the_same() {
    let place = std::env::var("POLARIS_RECYCLER_GOLDEN");
    let place = place.unwrap_or_else(|_| "tests/golden/recycler.txt".to_owned());
    let text = fs::read_to_string(place).unwrap();
    let catalogue: Catalogue = (1..=120).filter(|id| id % 40 != 7).map(article).collect();
    let mut told = Told::default();
    let lines = text.lines().filter(|line| !line.starts_with('#'));
    let right = lines.filter_map(|line| {
        let line: Vec<&str> = line.split('\t').collect();
        told.check(&line, &catalogue)
    });
    assert_eq!(right.count(), 1072);
}
