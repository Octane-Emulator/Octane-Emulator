//! What is in a room on loan from the builders' club, which clients have numbers of their own for.

use std::sync::Arc;

use polaris_game::Goal;
use polaris_game::furniture::{Definition, FloorItem, Hues};
use polaris_game::{
    Arrangement, Command, Direction, Entry, Item, ItemId, Placement, Rights, Room, Settings,
    VisitId,
};
use polaris_runtime::Room as _;

use super::building::{enter, item};
use super::stage::{Ear, Pages, at, furnished};

/// What the clients call the first thing on loan in a room, and the second.
const FIRST: i32 = ItemId::FIRST_ON_LOAN;
const SECOND: i32 = FIRST + 1;

fn lent(id: i32, place: u16) -> Item {
    let mut item = item("lamp", ItemId::on_loan(id, place), "0");
    item.owner.name = "Builders Club".into();
    item.borrower = Some(7);
    item
}

/// A room with something on loan at (2, 1) and something of user 7 at (3, 1), whose owner is user 7.
fn room() -> (Room<Ear>, Pages, VisitId, Ear) {
    let own = {
        let mut own = item("lamp", ItemId::new(20), "0");
        own.owner.id = 7;
        own
    };
    let things = [(lent(10, 0), at(2, 1)), (own, at(3, 1))];
    let things = things.map(|(item, position)| FloorItem {
        item,
        position,
        rotation: Direction::North,
        z: 0.0,
    });
    let (mut room, pages) = furnished(Settings::default(), Arrangement::new(things, [], false));
    let (visit, ear) = enter(&mut room, 7, Rights::Owner);
    pages.take_all();
    pages.take_goals();
    (room, pages, visit, ear)
}

fn gone(pages: &Pages) -> Vec<String> {
    let entries = pages.take_all().into_iter();
    let words = entries.map(|entry| match entry {
        Entry::Discarded(item) => format!("{item} is no more"),
        Entry::PickedUp(_, item) => format!("{} is back", item.id),
        Entry::Cleared(items) => {
            let items: Vec<String> = items.iter().map(|item| item.id.to_string()).collect();
            format!("{} are back", items.join(", "))
        }
        other => panic!("nothing else happens here: {other:?}"),
    });
    words.collect()
}

#[test]
fn a_client_asks_for_it_by_a_number_of_its_own() {
    let (mut room, pages, visit, _ear) = room();
    let moved = |number| Command::Move(visit, ItemId::new(number), at(2, 2), Direction::North);
    room.apply(moved(FIRST));
    let entries = pages.take_all();
    let [Entry::Changed(record)] = &entries[..] else {
        panic!("it is moved: {entries:?}");
    };
    assert_eq!((record.id.get(), record.id.shown()), (10, FIRST));
    assert_eq!(record.owner, 7, "who has it stays written down");

    // A number that is nobody's is nothing, and not what the hotel has under it.
    room.apply(moved(SECOND));
    assert_eq!(pages.take_all(), []);
}

/// A chair in the colour of this number.
fn chair(article: i32) -> Arc<Definition> {
    let mut chair = item("lamp", ItemId::new(1), "0").definition;
    let definition = Arc::make_mut(&mut chair);
    definition.id = article;
    definition.name = format!("chair*{article}");
    chair
}

#[test]
fn of_the_colours_a_piece_comes_in_the_nearest_counts_that_is_like_it_otherwise() {
    let hues = Hues::default();
    let red = chair(1);
    let blue = chair(2);
    let mut high = chair(3);
    Arc::make_mut(&mut high).height += 1.0;
    let colours = [(1, [255, 0, 0]), (2, [0, 0, 255]), (3, [0, 255, 0])];
    hues.learn(colours.into(), [red.clone(), blue, high]);
    assert_eq!(hues.of(&red), Some([255, 0, 0]));
    let becomes = |wanted| hues.nearest(&red, wanted).map(|to| to.id);
    assert_eq!(becomes([200, 0, 0]), None, "it is that");
    assert_eq!(becomes([10, 0, 200]), Some(2));
    assert_eq!(becomes([0, 255, 0]), None, "what is higher does not count");
    assert_eq!(
        becomes([9, 0, 9]),
        None,
        "of two as near it stays what it is"
    );
}

#[test]
fn what_is_picked_up_goes_back_to_nobody() {
    let (mut room, pages, visit, ear) = room();
    ear.take();
    room.apply(Command::PickUp(visit, ItemId::new(FIRST)));
    assert_eq!(gone(&pages), ["10 is no more"]);
    let heard = ear.take();
    assert!(
        heard.iter().any(|words| words.contains(&FIRST.to_string())),
        "{heard:?}"
    );
    // Its number is free now.
    room.apply(Command::PickUp(visit, ItemId::new(FIRST)));
    assert_eq!(gone(&pages), [""; 0]);
}

#[test]
fn an_owner_clears_the_room_of_all_but_that_and_then_of_that() {
    let (mut room, pages, visit, _ear) = room();
    room.apply(Command::PickAll(visit));
    assert_eq!(gone(&pages), ["20 are back"]);
    let (guest, _) = enter(&mut room, 8, Rights::Given);
    room.apply(Command::ReturnLoans(guest));
    assert_eq!(gone(&pages), [""; 0], "it takes more than rights");
    room.apply(Command::ReturnLoans(visit));
    assert_eq!(gone(&pages), ["10 is no more"]);
}

#[test]
fn putting_it_down_counts_for_a_quest_of_its_own() {
    let (mut room, pages, visit, _ear) = room();
    let there = Placement::Floor(at(4, 1), Direction::North);
    room.apply(Command::Place(visit, Box::new(lent(11, 1)), there));
    assert_eq!(pages.take_goals(), [(7, Goal::PlaceBuildersFurniture)]);
    room.apply(Command::Use(visit, ItemId::new(SECOND)));
    let last = pages.take_all().pop();
    let Some(Entry::Changed(record)) = last else {
        panic!("it is used: {last:?}");
    };
    assert_eq!(record.id.get(), 11);
}

#[test]
fn nobody_uses_it_up() {
    let own = item("lamp", ItemId::new(20), "0");
    assert!(!own.is_borrowed());
    assert!(lent(10, 0).is_borrowed());
}
