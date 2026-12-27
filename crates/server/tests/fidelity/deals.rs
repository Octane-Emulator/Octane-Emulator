//! What is told of a deal, held to the emulator's own packets.

use std::collections::HashMap;

use polaris_server::command::packet::notes;
use polaris_server::shop::deal::{deal, no_deal};
use polaris_server::shop::{Deal, Dealings};

use super::hex;

const NOW: i64 = 1_790_000_000;

/// The answers, which only somebody who works on the hotel can put beside the others.
fn golden() -> String {
    let path = std::env::var("POLARIS_DEALS_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/deals.txt").into());
    std::fs::read_to_string(path).unwrap()
}

#[test]
#[ignore = "the emulator's answers are not beside the others yet"]
fn deals_are_told_of_as_by_the_emulator() {
    let mut told = HashMap::new();
    for (number, words) in (0_i32..).zip(["", "a;b", ";", "a;;b;;", " ; "]) {
        let ours = Deal {
            id: 3 + number,
            code: "spring_ë".to_owned(),
            title: "Title".to_owned(),
            description: "What it is".to_owned(),
            image: "a/big.png".to_owned(),
            icon: "a/small.png".to_owned(),
            ends: NOW - 10 + i64::from(number) * 100,
            credits: 25,
            points: 7,
            currency: 103,
            most: 5,
            offer: 11,
            words: words.to_owned(),
        };
        for (who, (state, had)) in [(0, 0), (1, 2), (-7, 5), (4, 99)].into_iter().enumerate() {
            let dealings = Dealings { state, had };
            told.insert(format!("deal {number}/{who}"), deal(&ours, dealings, NOW));
        }
    }
    told.insert("none".to_owned(), no_deal());
    let list = ["All (2):", "1: a b", "2: ë c"].map(str::to_owned);
    told.insert("list".to_owned(), notes(&list));
    told.insert("empty list".to_owned(), notes(&[]));

    let golden = golden();
    let answers: Vec<_> = golden
        .lines()
        .filter(|line| !line.starts_with('#'))
        .collect();
    assert_eq!(answers.len(), told.len());
    for answer in answers {
        let (what, theirs) = answer.split_once('\t').unwrap();
        let ours = told.remove(what).unwrap().unwrap();
        assert_eq!(hex(&ours), theirs, "{what}");
    }
}
