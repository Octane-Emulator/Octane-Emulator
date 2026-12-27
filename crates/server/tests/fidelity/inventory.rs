//! What a client is told of the furniture somebody has.

use std::sync::Arc;

use polaris_game::furniture::{Kind, Limited, Mount};
use polaris_game::{Definition, Item, ItemId};
use polaris_server::furniture::{Article, Catalogue, Category, packet};
use polaris_server::sample;

use crate::{Fields, lines_of};

const GOLDEN: &str = include_str!("../golden/inventory.txt");

fn lines(kind: &str) -> impl Iterator<Item = Fields> {
    lines_of(GOLDEN, kind)
}

#[test]
fn a_piece_is_shown_among_the_same_things() {
    for mut line in lines("behaviour") {
        let behaviour = line.text();
        let category: i32 = line.read();
        let ours = Category::of(&behaviour, "thing").number();
        assert_eq!(ours, category, "{behaviour}");
    }
    for mut line in lines("name") {
        let name = line.text();
        let category: i32 = line.read();
        assert_eq!(Category::of("default", &name).number(), category, "{name}");
    }
}

/// The piece a line was written from, and the copy of it.
fn piece(line: &mut Fields) -> (Article, Item) {
    let (behaviour, name) = (line.text(), line.text());
    let is_for_a_wall: bool = line.read();
    let state = line.text().replace("\\n", "\n");
    let (of, number): (i32, i32) = (line.read(), line.read());
    let rented_for = line.read();
    let plain = sample::article(1);
    let article = Article {
        category: Category::of(&behaviour, &name),
        is_recyclable: line.read(),
        is_tradable: line.read(),
        is_stackable: line.read(),
        is_sellable: line.read(),
        definition: Arc::new(Definition {
            sprite: 70,
            mount: if is_for_a_wall {
                Mount::Wall
            } else {
                Mount::Floor
            },
            kind: Kind::of(&behaviour, &name, &name),
            service: polaris_game::furniture::Service::default(),
            name,
            ..Definition::clone(&plain.definition)
        }),
        ..plain.clone()
    };
    let item = Item {
        definition: Arc::clone(&article.definition),
        state,
        limited: (of > 0).then_some(Limited { number, of }),
        rented_for,
        ..sample::item(1234, 2)
    };
    (article, item)
}

#[test]
fn what_somebody_has_is_told_the_same() {
    for mut line in lines("item") {
        let (article, item) = piece(&mut line);
        let name = article.definition.name.clone();
        let changed = packet::item_changed(&item, &article).unwrap();
        let catalogue: Catalogue = [article].into_iter().collect();
        let list = packet::inventory(&[&item], &catalogue).unwrap();

        assert_eq!(list.len(), 1);
        line.compare(&name, &list[0]);
        line.compare(&name, &changed);
    }
}

#[test]
fn what_is_said_of_any_piece_is_the_same() {
    let id = ItemId::new(1234);
    let mut compared = 0;
    for mut line in lines("always") {
        let name = line.text();
        let ours = match name.as_str() {
            "empty" => packet::inventory(&[], &Catalogue::default()).map(|mut list| list.remove(0)),
            "added" => packet::items_are_new([id].into_iter()),
            "removed" => packet::item_removed(id.get()),
            "stale" => packet::out_of_date(),
            other => panic!("nothing is known of {other}"),
        };
        line.compare(&name, &ours.unwrap());
        compared += 1;
    }
    assert_eq!(compared, 4);
}

/// The recordings are of one piece each. A list longer than a packet holds is numbered.
#[test]
fn a_long_list_comes_in_parts() {
    let catalogue: Catalogue = [sample::article(1)].into_iter().collect();
    let items: Vec<Item> = (1..=2001).map(|id| sample::item(id, 2)).collect();
    let items: Vec<&Item> = items.iter().collect();
    let parts: Vec<[i32; 3]> = packet::inventory(&items, &catalogue)
        .unwrap()
        .iter()
        .map(|packet| {
            let mut numbers = packet.frame()[6..].chunks(4).take(3);
            [0; 3].map(|_: i32| i32::from_be_bytes(numbers.next().unwrap().try_into().unwrap()))
        })
        .collect();
    assert_eq!(parts, [[3, 0, 1000], [3, 1, 1000], [3, 2, 1]]);
}
