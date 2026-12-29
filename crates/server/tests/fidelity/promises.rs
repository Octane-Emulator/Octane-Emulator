//! What clients are told of promises on statues, held to what the emulator's own classes answered.

use std::sync::Arc;

use polaris_game::furniture::{FloorItem, Item, ItemId, Kind, Owner, Stage, packet as furniture};
use polaris_game::{Direction, Position};
use polaris_server::achievement::{Achievement, Level};
use polaris_server::promise::{Candidate, Promise, packet};
use polaris_server::purse::Currency;
use polaris_server::sample;

use super::hex;

/// The answers, which only somebody who works on the hotel can put beside the others.
fn golden() -> String {
    let path = std::env::var("POLARIS_PROMISES_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/promises.txt").into()
    });
    std::fs::read_to_string(path).unwrap()
}

fn walk() -> Arc<Achievement> {
    let level = |(level, needed)| Level {
        level,
        reward: 0,
        currency: Currency::CREDITS,
        points: 0,
        needed,
    };
    Arc::new(Achievement {
        id: 4,
        name: "Walk".to_owned(),
        category: "explore".to_owned(),
        subcategory: String::new(),
        state: 1,
        display: 0,
        levels: [(1, 2), (2, 5), (3, 9)]
            .map(level)
            .map(|level| (level.level, level))
            .into(),
    })
}

fn promise() -> Promise {
    Promise {
        item: 77,
        user: 7,
        achievement: 4,
        level: 2,
        badge: "ACH_Walk2".to_owned(),
        since: 1_800_000_000,
        until: 1_800_604_800,
        kept_at: 0,
    }
}

fn statue(state: &str) -> FloorItem {
    let mut definition = (*sample::article(6).definition).clone();
    definition.kind = Kind::named("achievement_resolution");
    FloorItem {
        item: Item {
            borrower: None,
            id: ItemId::new(77),
            definition: definition.into(),
            owner: Owner {
                id: 7,
                name: "ada".into(),
            },
            state: state.to_owned(),
            limited: None,
            rented_for: -1,
            stage: Stage::default(),
            crest: None,
            growth: None,
            video: None,
            colour: None,
            leads_to: None,
            allows_underpass: false,
            chest: None,
            scores: None,
            window: None,
        },
        position: Position::new(0, 0),
        rotation: Direction::North,
        z: 0.0,
    }
}

#[test]
#[ignore = "promises.txt is made, and is still to be put into tests/golden by hand"]
fn a_promise_is_told_as_the_emulator_tells_it() {
    let golden = golden();
    let mut lines = 0;
    for line in golden.lines().filter(|line| !line.starts_with('#')) {
        let (what, right) = line.rsplit_once('\t').unwrap();
        let words: Vec<_> = what.split(' ').collect();
        let number = |word: &str| word.parse::<i32>().unwrap();
        let ours = match *words.as_slice() {
            ["pick"] => packet::pick(0, &[], 0),
            ["pick", item, seconds] => {
                let all = [(0, 1, 0), (1, 2, 2), (3, 3, 1)].map(|(at, to, obstacle)| Candidate {
                    achievement: walk(),
                    at,
                    to,
                    obstacle,
                });
                packet::pick(number(item), &all, number(seconds))
            }
            ["standing", far, now] => {
                packet::standing(&promise(), (number(far), 5), now.parse().unwrap())
            }
            ["kept"] => packet::kept("ny_resolution*2", "ACH_Walk2"),
            // What is on a statue, with a sign in place of each tab.
            ["statue", state] => {
                let ours = furniture::floor_item_added(&statue(&state.replace('|', "\t")));
                let ours = hex(&ours.unwrap());
                assert!(ours.contains(right), "{what}: {ours} has no {right}");
                lines += 1;
                continue;
            }
            // What is written on one at some time.
            ["state", kept_at, now] => {
                let promise = Promise {
                    kept_at: kept_at.parse().unwrap(),
                    ..promise()
                };
                let engraving = promise.engraving("ada", now.parse().unwrap(), "UTC");
                assert_eq!(engraving.state().replace('\t', "|"), right, "{what}");
                lines += 1;
                continue;
            }
            _ => panic!("{what}"),
        };
        assert_eq!(hex(&ours.unwrap()), right, "{what}");
        lines += 1;
    }
    assert_eq!(lines, 18);
}
