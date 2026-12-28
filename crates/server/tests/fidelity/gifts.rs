//! What is told of gifts, held to the emulator's own packets.

use std::collections::HashMap;

use polaris_game::furniture::{FloorItem, Kind, Limited, Mount, Stage, packet as room};
use polaris_game::{Direction, Item, Position};
use polaris_protocol::{Packet, WriteError};
use polaris_server::furniture::{Article, Catalogue, Category, packet};
use polaris_server::purse::Currency;
use polaris_server::sample;
use polaris_server::shop::notice;

use super::hex;

/// The answers, which only somebody who works on the hotel can put beside the others.
fn golden() -> String {
    let path = std::env::var("POLARIS_GIFTS_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/gifts.txt").into());
    std::fs::read_to_string(path).unwrap()
}

/// What boxes have written on them, some of it by nobody who knew how.
const CARDS: [&str; 15] = [
    "1\t9\t3\t10\t1\tfor you ë\tBea\thd-180-1\t0",
    "2\t9\t10\t0\t0\t1\t\tBea\thd-180-1\t1",
    "1\t9\t8\t4\t0\tsecret\tBea\thd-180-1\t1",
    "1\t9\t8\t4\t1\told\tBea\thd-180-1",
    "1\t9\t8\t4\t1\tolder",
    "0\t0\t0\t0\tmoney\t0\t0\t1\tc:-1:500",
    "",
    "0",
    "nothing",
    "x\t9\t3\t10\t1\tm\tBea\thd-1\t1",
    "9\t1\t2\t3\t4\t5",
    "1\t9\tx\t10\t1\tm\tBea\thd-1\t1",
    "1\t9\t3\tx\t1\tm\tBea\thd-1\t1",
    "1\t9\t3\t10\t1\t\t\t\t\t",
    "1\t2\t3\t4",
];

fn copy(id: i32, name: &str, kind: &str, mount: Mount) -> (Item, Article) {
    let article = sample::article(1);
    let mut definition = (*article.definition).clone();
    name.clone_into(&mut definition.name);
    (definition.kind, definition.mount) = (Kind::named(kind), mount);
    let article = Article {
        definition: definition.into(),
        category: if kind == "gift" {
            Category::Present
        } else {
            Category::Plain
        },
        ..article
    };
    let mut item = sample::item(id, 7);
    item.owner.name = "Bea".into();
    item.definition = article.definition.clone();
    (item, article)
}

fn standing(item: &Item) -> FloorItem {
    FloorItem {
        item: item.clone(),
        position: Position::new(0, 0),
        rotation: Direction::North,
        z: 0.0,
    }
}

fn boxes(told: &mut HashMap<String, Result<Packet, WriteError>>) {
    for (number, card) in CARDS.into_iter().enumerate() {
        for (is_limited, limited) in [(0, None), (1, Some(Limited { number: 2, of: 9 }))] {
            let (mut gift, article) = copy(5, "present_wrap*1", "gift", Mount::Floor);
            card.clone_into(&mut gift.state);
            gift.limited = limited;
            let mut tell = |what: &str, packet| {
                told.insert(format!("{what} {number}/{is_limited}"), packet);
            };
            tell("added", room::floor_item_added(&standing(&gift)));
            tell("changed", room::floor_item_changed(&standing(&gift)));
            tell("held", packet::item_changed(&gift, &article));
            gift.stage = Stage::Bursting;
            tell("bursting", room::floor_item_changed(&standing(&gift)));
        }
    }
}

#[test]
#[ignore = "the emulator's answers are not beside the others yet"]
fn gifts_are_told_of_as_by_the_emulator() {
    let mut told = HashMap::new();
    boxes(&mut told);
    let (gift, _) = copy(5, "present_wrap*1", "gift", Mount::Floor);
    told.insert("gone".to_owned(), room::box_removed(&standing(&gift)));
    for (letter, mount) in [("S", Mount::Floor), ("I", Mount::Wall)] {
        let (mut item, article) = copy(9, "Chair", "default", mount);
        "1".clone_into(&mut item.state);
        told.insert(
            format!("unwrapped {letter}"),
            packet::unwrapped(&item, None),
        );
        item.stage = Stage::Unwrapped;
        let changed = packet::item_changed(&item, &article);
        told.insert(format!("mine {letter}"), changed);
        let catalogue: Catalogue = [article].into_iter().collect();
        let list = packet::inventory(&[&item], &catalogue).unwrap();
        told.extend(
            list.into_iter()
                .map(|part| (format!("list {letter}"), Ok(part))),
        );
    }
    for (kind, amount) in [(-1, 500), (0, 20), (5, 1), (103, 1_000_000)] {
        told.insert(
            format!("money {kind}/{amount}"),
            packet::money_unwrapped(Currency::new(kind), amount),
        );
    }
    told.insert("nobody".to_owned(), notice::nobody_there());
    for (name, is_club) in [("received.gift", true), ("received.badge", false)] {
        told.insert(
            format!("notice {name}"),
            notice::gift_notice(is_club, "Bea ë"),
        );
    }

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
