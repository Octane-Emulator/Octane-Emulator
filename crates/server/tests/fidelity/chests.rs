//! What a client is told of chests.
//!
//! In `tests/golden/chests.txt` an `article` is a piece of furniture: its number, where it goes, its picture, its behaviour,
//! whether copies are piled up, and what it is called. A `chest` has its number, its behaviour, how often it was made
//! larger, the coins in it, what lots are drawn with for it, whether somebody looks into it, whether it is one of a limited
//! edition, and its state. How it is `set` follows, as the database has it, and what is `stowed` in it: the number of each
//! piece, what it came in with, its article, its number in a limited edition and its state. Then come its `looks` as they
//! are among the furniture of a room, the `text` it is written down as, every `part` of its furniture, what is told when so
//! many have `moved`, its `coins`, its `log`, and which pieces are given next in some order (`draw`). After them all there
//! are the packets that are the same for every chest, and what is on a `table` that somebody puts things on.

use std::sync::Arc;
use std::time::Instant;

use polaris_game::furniture::chest::{self, Chest, Inside, Order, Refusal, Seeds, Settled};
use polaris_game::furniture::{Kind, Limited, Mount, packet as furniture};
use polaris_game::{Definition, Item, ItemId};
use polaris_protocol::{Header, Packet, PacketWriter};
use polaris_server::chest::counter::{Counter, Mistake, Offer};
use polaris_server::chest::{Notice, StoredChest, StoredPiece, packet, settings, size};
use polaris_server::furniture::{Article, Catalogue, Category, StoredItem};
use polaris_server::sample;

use crate::{Fields, hex};

const GOLDEN: &str = include_str!("../golden/chests.txt");

/// A frame as the file has it, which is without its length.
fn frame(packet: &Packet) -> String {
    hex(packet)[8..].to_owned()
}

fn lines(kind: &'static str) -> impl Iterator<Item = &'static str> {
    GOLDEN.lines().filter_map(move |line| {
        let (word, rest) = line.split_once(' ')?;
        (word == kind).then_some(rest)
    })
}

fn numbers<const N: usize>(words: &[&str]) -> [i32; N] {
    std::array::from_fn(|index| words[index].parse().unwrap())
}

fn unescaped(text: &'static str) -> String {
    Fields(text.split('\t')).unescaped()
}

fn article(id: i32, name: &str, behaviour: &str) -> Article {
    let plain = sample::article(id);
    Article {
        category: Category::of(behaviour, name),
        definition: Arc::new(Definition {
            kind: Kind::of(behaviour, name, ""),
            name: name.to_owned(),
            ..Definition::clone(&plain.definition)
        }),
        ..plain
    }
}

fn catalogue() -> Catalogue {
    const CHESTS: [&str; 5] = [
        "wf_storage_coins1",
        "wf_storage_coins2",
        "wf_storage_furni1",
        "wf_storage_furni2",
        "wf_storage_furni_starter",
    ];
    let pieces = lines("article").map(|line| {
        let words: Vec<&str> = line.split(' ').collect();
        let [id] = numbers(&words);
        let mut article = article(id, words[5], words[3]);
        article.is_stackable = words[4] == "1";
        article.definition = Arc::new(Definition {
            sprite: words[2].parse().unwrap(),
            mount: if words[1] == "I" {
                Mount::Wall
            } else {
                Mount::Floor
            },
            ..Definition::clone(&article.definition)
        });
        article
    });
    let chests = (900_001..).zip(CHESTS);
    let chests = chests.map(|(id, name)| article(id, name, name));
    pieces.chain(chests).collect()
}

fn limited(text: &str) -> Option<Limited> {
    let (of, number) = text.split_once(':')?;
    let (of, number) = (of.parse().ok()?, number.parse().ok()?);
    (of > 0).then_some(Limited { number, of })
}

fn chest_of(item: &Item) -> &Arc<Chest> {
    item.chest.as_ref().unwrap()
}

/// Puts a chest in the place of another that draws its lots with something else.
fn with_seeds(item: &mut Item, seeds: Seeds, is_looked_into: bool) {
    let chest = chest_of(item);
    let inside = Inside {
        is_looked_into,
        ..chest.inside().clone()
    };
    let chest = Chest::new(chest.id, chest.size, true, seeds, inside);
    item.chest = Some(Arc::new(chest));
}

/// One chest, with everything the file says of it.
fn compare_chest(catalogue: &Catalogue, line: &'static str, about: &[&'static str]) {
    let words: Vec<&str> = line.split(' ').collect();
    let [id] = numbers(&words);
    let name = words[1];
    let find = |kind: &str| {
        let kind = format!("{kind} ");
        about
            .iter()
            .filter_map(move |line| line.strip_prefix(&*kind))
    };
    let furniture = find("stowed").map(|line| {
        let words: Vec<&str> = line.splitn(5, ' ').collect();
        let [id, batch, article] = numbers(&words);
        StoredPiece {
            id,
            batch: batch.into(),
            article,
            limited: limited(words[3]),
            state: words[4].to_owned(),
        }
    });
    let place = ["coins1", "coins2", "furni1", "furni2", "furni_starter"];
    let place = place.iter().position(|end| name.ends_with(end)).unwrap();
    let edition = Limited { number: 4, of: 9 };
    let edition = (words[7] == "1").then_some(edition);
    let stored = StoredItem {
        article: 900_001 + i32::try_from(place).unwrap(),
        state: words[8].replace('-', ""),
        limited: edition,
        chest: Some(StoredChest {
            level: words[2].parse().unwrap(),
            coins: words[3].parse().unwrap(),
            settings: unescaped(find("set").next().unwrap()),
            furniture: furniture.collect(),
        }),
        ..sample::stored(id, 2)
    };
    let mut item = catalogue.items(vec![stored], 0).remove(0);
    let seeds = Seeds {
        shown: words[4].parse().unwrap(),
        given: words[5].parse().unwrap(),
    };
    with_seeds(&mut item, seeds, words[6] == "1");
    let chest = chest_of(&item);
    assert_eq!(chest.size, size(chest.size.keeps, name));

    let mut looks = PacketWriter::new(Header::new(1));
    furniture::state(&mut looks, &item).unwrap();
    let looks = frame(&Packet::seal(looks).unwrap());
    assert_eq!(&looks[4..], find("looks").next().unwrap(), "{line}");

    // It is written down as it was, whatever sign stands for whatever other.
    let theirs = unescaped(find("text").next().unwrap());
    let ours = settings::write(chest.size, &chest.inside());
    let read = |text: &str| -> serde_json::Value { serde_json::from_str(text).unwrap() };
    assert_eq!(read(&ours), read(&theirs), "{line}");

    let parts = chest::furniture(chest).unwrap();
    let parts: Vec<String> = parts.iter().map(frame).collect();
    let theirs: Vec<&str> = find("part").collect();
    if !theirs.is_empty() {
        assert_eq!(parts, theirs, "{line}");
    }
    for theirs in find("moved") {
        let (count, theirs) = theirs.split_once(' ').unwrap();
        let count: usize = count.parse().unwrap();
        let all = &chest.inside().furniture;
        let gone: Vec<i32> = all[..count].iter().map(|stowed| stowed.id).collect();
        let moved = chest::moved(chest.id, &gone, &all[all.len() - count..]);
        assert_eq!(frame(&moved.unwrap()), theirs, "{line}");
    }
    for theirs in find("coins") {
        assert_eq!(frame(&chest::coins(chest, true).unwrap()), theirs);
    }
    let log = frame(&chest::history(chest).unwrap());
    assert_eq!(log, find("log").next().unwrap(), "{line}");
    for theirs in find("draw") {
        let words: Vec<&str> = theirs.split(' ').collect();
        let [order, most] = numbers(&words);
        let drawn = chest.draw(Order::of(order), 0, usize::try_from(most).unwrap());
        let drawn: Vec<String> = drawn.iter().map(|stowed| stowed.id.to_string()).collect();
        assert_eq!(drawn, words[2..], "{line}");
    }
}

#[test]
fn a_chest_looks_the_same_and_is_written_down_the_same() {
    let catalogue = catalogue();
    let all: Vec<&'static str> = GOLDEN.lines().collect();
    let chests = all.iter().enumerate().filter_map(|(index, line)| {
        let line = line.strip_prefix("chest ")?;
        let about = &all[index + 1..];
        let end = about.iter().position(|line| line.starts_with("chest "));
        Some((line, &about[..end.unwrap_or(about.len())]))
    });
    let chests: Vec<_> = chests.collect();
    assert!(chests.len() > 20);
    for (line, about) in chests {
        compare_chest(&catalogue, line, about);
    }
}

#[test]
fn what_is_done_with_a_chest_is_told_the_same() {
    let told = |kind| lines(kind).next().unwrap();
    let id = ItemId::new(5);
    let settled = [
        Settled::PutIn,
        Settled::TakenOut,
        Settled::Rewarded(&[], "", false),
        Settled::Paid,
        Settled::Traded,
    ];
    for (theirs, what) in lines("settled").zip(settled) {
        let ours = frame(&chest::settled(what).unwrap());
        assert_eq!(ours, theirs.split_once(' ').unwrap().1);
    }
    let notice = Notice {
        chest: id,
        reason: 1,
        name: "Tesoro".to_owned(),
        by: "Prova".to_owned(),
        amount: 40,
        room: 990_001,
    };
    for (kind, ours) in [
        ("opened", chest::opened(id)),
        ("arranged", chest::arranged(id, true)),
        ("upgraded", chest::upgraded(id, 7)),
        ("refused", chest::refused(Refusal::Forbidden)),
        ("notice", packet::notice(&notice)),
        ("closed", packet::closed(Refusal::TooFast)),
        ("done", packet::done()),
        ("mistake", packet::mistake(Mistake::NoRoom)),
    ] {
        assert_eq!(frame(&ours.unwrap()), told(kind), "{kind}");
    }
}

#[test]
fn what_somebody_puts_before_a_chest_is_shown_the_same() {
    let catalogue = catalogue();
    let counter = |article: i32| {
        let stored = StoredItem {
            article: 900_001 + article,
            ..sample::stored(5, 2)
        };
        let item = catalogue.items(vec![stored], 0).remove(0);
        let chest = Arc::clone(chest_of(&item));
        Counter::new((2, "Prova".to_owned()), 1, chest, Instant::now())
    };
    for (theirs, article) in lines("counter").zip([0, 2]) {
        let ours = packet::opened(&counter(article), article == 2);
        assert_eq!(frame(&ours.unwrap()), theirs.split_once(' ').unwrap().1);
    }

    let mut items = lines("items");
    let mut full = counter(2);
    for (index, line) in lines("table").enumerate() {
        let words: Vec<&str> = line.split(' ').collect();
        let [id, article] = numbers(&words);
        let stored = StoredItem {
            article,
            state: "1".to_owned(),
            ..sample::stored(id, 2)
        };
        let item = catalogue.items(vec![stored], 0).remove(0);
        let article = catalogue.article(article).unwrap();
        full.put(Offer::new(item, article, if index == 0 { 40 } else { 0 }));
    }
    let ours = packet::counter(&full, &catalogue);
    assert_eq!(frame(&ours.unwrap()), items.next().unwrap());
    let ours = packet::counter(&counter(2), &catalogue);
    assert_eq!(frame(&ours.unwrap()), items.next().unwrap());
}
