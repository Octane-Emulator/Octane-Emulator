//! Boxes with a pet in them.

use std::sync::Arc;

use octane_game::furniture::{FloorItem, Item, ItemId, Parcel};
use octane_game::room::pet::packet::NameFault;
use octane_game::room::pet::{PetEntry, PetRules};
use octane_game::{
    Arrangement, Command, Direction, End, Entry, Licence, Naming, Rights, Room, Settings, Unpacked,
    VisitId,
};
use octane_runtime::Room as _;

use super::building::{enter, item};
use super::pets::pet;
use super::stage::{Ear, Pages, at, furnished};

const BOX: ItemId = ItemId::new(5);
const NEST: ItemId = ItemId::new(9);

/// A box of the first user's.
fn parcel(state: &str, change: impl FnOnce(&mut Item)) -> Arrangement {
    let mut item = item("default", BOX, state);
    Arc::make_mut(&mut item.definition).service.parcel = Parcel::of("box", "3 nest_x");
    change(&mut item);
    let parcel = FloorItem {
        item,
        position: at(2, 1),
        rotation: Direction::East,
        z: 0.0,
    };
    Arrangement::new([parcel], [], false)
}

fn pets(limit: usize, welcomes_all: bool) -> Settings {
    Settings {
        pets: PetRules {
            limit,
            welcomes_all,
            ..PetRules::default()
        },
        ..Settings::default()
    }
}

fn open(room: &mut Room<Ear>, visit: VisitId, fault: Option<NameFault>, licence: Licence) {
    let naming = Naming {
        name: "Rex".to_owned(),
        fault: fault.map(|fault| (fault, "15".to_owned())),
        licence,
    };
    let end = End::Parcel(Box::new(naming));
    room.apply(Command::UseUp(visit, BOX, end));
}

/// What was written down about boxes, pets and what they lie in.
fn entries(pages: &Pages) -> Vec<String> {
    let name = |entry| match entry {
        Entry::UsedUp(_, End::Parcel(naming), item) => {
            format!("{} for {}", item.id.get(), naming.name)
        }
        Entry::Changed(record) => format!("nest {}", record.id.get()),
        Entry::Cleared(items) => format!("back {}", items.len()),
        Entry::Pet(PetEntry::Changed(lodging)) => {
            format!("pet {} at {:?}", lodging.pet.id.get(), lodging.position)
        }
        Entry::Pet(PetEntry::MovedOut(pet)) => format!("pet {} back", pet.id.get()),
        other => format!("{other:?}"),
    };
    pages.take_all().into_iter().map(name).collect()
}

fn contents(nest: bool) -> Box<Unpacked> {
    Box::new(Unpacked {
        pet: pet(70, 1),
        nest: nest.then(|| item("default", NEST, "")),
    })
}

#[test]
fn a_box_makes_way_for_its_nest_and_its_pet() {
    let (mut room, pages) = furnished(pets(1, false), parcel("", |_| {}));
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    pages.take_all();
    open(&mut room, visit, None, Licence::default());
    open(&mut room, visit, None, Licence::default());
    assert_eq!(entries(&pages), ["5 for Rex"], "it is opened once");
    ear.take();

    room.apply(Command::Unpack(BOX, contents(true)));
    let place = format!("pet 70 at {:?}", at(2, 1));
    assert_eq!(entries(&pages), ["nest 9", &*place]);
    let told = ear.take();
    let gone = told.iter().position(|told| told == "picked up 5");
    let there = told.iter().position(|told| told.contains("pet 70"));
    assert!(gone.is_some() && gone < there, "{told:?}");
    // There is one now, which is as many as may be, and so the next box would not open.
    room.apply(Command::Unpack(BOX, contents(false)));
    assert_eq!(
        entries(&pages),
        ["pet 70 back"],
        "nothing is where that box was"
    );
}

#[test]
fn a_box_that_was_not_opened_after_all_can_be_opened_again() {
    let (mut room, pages) = furnished(pets(1, false), parcel("", |_| {}));
    let (visit, _) = enter(&mut room, 1, Rights::Owner);
    pages.take_all();
    open(&mut room, visit, None, Licence::default());
    room.apply(Command::Spent(BOX, false));
    open(&mut room, visit, None, Licence::default());
    assert_eq!(entries(&pages), ["5 for Rex", "5 for Rex"]);
}

#[test]
fn a_box_stays_shut_where_a_pet_may_not_be() {
    let (all, no) = (
        Licence {
            anywhere: true,
            without_limit: true,
        },
        Licence::default(),
    );
    let bad = Some(NameFault::TooLong);
    for (user, rights, limit, welcome, fault, licence, opens) in [
        (1, Rights::Owner, 1, false, None, no, true),
        (1, Rights::Given, 1, false, None, no, false),
        (1, Rights::None, 1, true, None, no, true),
        (1, Rights::None, 0, false, None, all, true),
        (1, Rights::Owner, 0, false, None, no, false),
        (1, Rights::Owner, 1, false, bad, all, false),
        (2, Rights::Owner, 1, true, None, all, false),
    ] {
        let (mut room, pages) = furnished(pets(limit, welcome), parcel("", |_| {}));
        let (visit, _) = enter(&mut room, user, rights);
        pages.take_all();
        open(&mut room, visit, fault, licence);
        assert_eq!(
            entries(&pages).len(),
            usize::from(opens),
            "{user} {rights:?} {limit} {fault:?}"
        );
    }
    let (mut room, pages) = furnished(pets(1, true), parcel("", |item| item.rented_for = 60));
    let (visit, _) = enter(&mut room, 1, Rights::Owner);
    pages.take_all();
    open(&mut room, visit, None, Licence::default());
    assert_eq!(entries(&pages), [""; 0], "it is only lent");
}

#[test]
fn whoever_uses_a_box_is_asked_for_a_name_while_there_is_room_for_a_pet() {
    for (state, limit, right) in [
        ("0", 1, &["box 5 asks for a name"][..]),
        ("3 7 ff00aa", 1, &["box 5 asks for a name: 3 7 FF00AA"]),
        ("4 7 ff00aa", 1, &["box 5 asks for a name"]),
        ("0", 0, &[]),
    ] {
        let (mut room, _) = furnished(pets(limit, false), parcel(state, |_| {}));
        let (visit, ear) = enter(&mut room, 2, Rights::None);
        ear.take();
        room.apply(Command::Use(visit, BOX));
        assert_eq!(ear.take(), right, "{state} {limit}");
    }
}

#[test]
fn whoever_may_not_open_a_box_is_told_why() {
    let bad = Some(NameFault::TooLong);
    for (user, rights, limit, fault, right) in [
        (2, Rights::Owner, 1, None, "box 5 is named: 0 "),
        (1, Rights::Owner, 1, bad, "box 5 is named: 1 15"),
        (1, Rights::None, 1, bad, "pet refused: 1"),
        (1, Rights::Owner, 0, None, "pet refused: 2"),
    ] {
        let (mut room, _) = furnished(pets(limit, false), parcel("0", |_| {}));
        let (visit, ear) = enter(&mut room, user, rights);
        ear.take();
        open(&mut room, visit, fault, Licence::default());
        assert_eq!(ear.take(), [right], "{user} {rights:?} {limit} {fault:?}");
    }
}

/// A box with a pet in it and a seed, both the first user's.
fn two_to_come() -> Arrangement {
    let laid = |item, x| FloorItem {
        item,
        position: at(x, 1),
        rotation: Direction::East,
        z: 0.0,
    };
    let mut with_a_pet = item("default", BOX, "");
    Arc::make_mut(&mut with_a_pet.definition).service.parcel = Parcel::of("box", "3 nest_x");
    let seed = item("monsterplant_seed", ItemId::new(6), "");
    Arrangement::new([laid(with_a_pet, 2), laid(seed, 3)], [], false)
}

#[test]
fn a_pet_that_is_to_come_out_of_something_counts_as_there() {
    let (mut room, pages) = furnished(pets(1, false), two_to_come());
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    let plant = || Command::UseUp(visit, ItemId::new(6), End::Plant(false));
    pages.take_all();
    ear.take();
    open(&mut room, visit, None, Licence::default());
    assert_eq!(entries(&pages), ["5 for Rex"]);
    // The hotel has not said yet what comes out of the box.
    room.apply(plant());
    let own = Box::new(pet(71, 1));
    room.apply(Command::PlacePet(visit, own, None, Licence::default()));
    let refused = PetEntry::Refused(visit, pet(71, 1).id);
    assert_eq!(pages.take_all(), [Entry::Pet(refused)]);
    assert_eq!(ear.take().len(), 2, "both times they are told");
    // Nothing did.
    room.apply(Command::Spent(BOX, false));
    room.apply(plant());
    assert!(matches!(
        &pages.take_all()[..],
        [Entry::UsedUp(_, End::Plant(false), _)]
    ));
    open(&mut room, visit, None, Licence::default());
    assert_eq!(entries(&pages), [""; 0], "now it is the plant that comes");
}
