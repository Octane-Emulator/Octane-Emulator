//! Things that are gone once somebody has used them.

use polaris_game::furniture::{FloorItem, ItemId};
use polaris_game::{Arrangement, Command, Direction, End, Entry, Objection, Rights, Settings};
use polaris_runtime::Room as _;

use super::building::{enter, item};
use super::stage::{Pages, at, furnished};

const COAT: ItemId = ItemId::new(5);

/// The first user's, if nothing is changed about it.
fn coat(rented_for: i32) -> Arrangement {
    called("coat", rented_for)
}

/// The same with a name of its own.
fn called(name: &str, rented_for: i32) -> Arrangement {
    let mut item = item("clothing", COAT, "");
    item.rented_for = rented_for;
    let mut definition = (*item.definition).clone();
    name.clone_into(&mut definition.name);
    item.definition = definition.into();
    let coat = FloorItem {
        item,
        position: at(2, 1),
        rotation: Direction::North,
        z: 0.0,
    };
    Arrangement::new([coat], [], false)
}

fn entries(pages: &Pages) -> Vec<String> {
    let name = |entry| match entry {
        Entry::UsedUp(_, End::Clothes, item) => format!("used up {}", item.id.get()),
        Entry::Objected(_, Objection::MayNotRedeem) => "may not".to_owned(),
        Entry::PickedUp(..) => "picked up".to_owned(),
        Entry::Cleared(items) => format!("cleared {}", items.len()),
        other => format!("{other:?}"),
    };
    pages.take_all().into_iter().map(name).collect()
}

#[test]
fn what_somebody_uses_up_stays_until_the_hotel_has_seen_to_it() {
    let (mut room, pages) = furnished(Settings::default(), coat(-1));
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    pages.take_all();
    room.apply(Command::UseUp(visit, COAT, End::Clothes));
    assert_eq!(entries(&pages), ["used up 5"]);
    // It is neither used up twice nor taken now.
    room.apply(Command::UseUp(visit, COAT, End::Clothes));
    room.apply(Command::PickUp(visit, COAT));
    room.apply(Command::PickAll(visit));
    assert_eq!(entries(&pages), [""; 0]);

    room.apply(Command::Spent(COAT, false));
    room.apply(Command::UseUp(visit, COAT, End::Clothes));
    assert_eq!(entries(&pages), ["used up 5"], "it was still what it is");
    ear.take();
    room.apply(Command::Spent(COAT, true));
    assert!(ear.take().iter().any(|told| told.contains('5')));
    room.apply(Command::PickUp(visit, COAT));
    assert_eq!(entries(&pages), [""; 0], "it is gone");
    // The hotel is not heard about what nobody has used up.
    room.apply(Command::Spent(COAT, true));
}

#[test]
fn only_what_is_somebodys_own_for_good_is_used_up() {
    for (user, rights, rented_for, right) in [
        (1, Rights::Given, -1, &["used up 5"][..]),
        (1, Rights::None, -1, &["may not"]),
        (1, Rights::None, 60, &["may not"]),
        (1, Rights::Owner, 60, &[]),
        (2, Rights::Owner, -1, &[]),
        (2, Rights::None, -1, &[]),
    ] {
        let (mut room, pages) = furnished(Settings::default(), coat(rented_for));
        let (visit, _) = enter(&mut room, user, rights);
        pages.take_all();
        room.apply(Command::UseUp(visit, COAT, End::Clothes));
        assert_eq!(entries(&pages), right, "{user} {rights:?} {rented_for}");
    }
}

#[test]
fn a_box_of_the_recycler_is_opened_like_a_gift() {
    let opened = |pages: &Pages| {
        let is_open = |entry: &Entry| matches!(entry, Entry::UsedUp(_, End::Prize, _));
        pages
            .take_all()
            .iter()
            .filter(|entry| is_open(entry))
            .count()
    };
    for name in ["ecotron_box", "matic_box", "ECOTRON_BOX", "coat"] {
        let (mut room, pages) = furnished(Settings::default(), called(name, -1));
        let (visit, ear) = enter(&mut room, 1, Rights::Owner);
        room.apply(Command::Unwrap(visit, COAT));
        room.apply(Command::Unwrap(visit, COAT));
        let is_box = name == "ecotron_box" || name == "matic_box";
        assert_eq!(opened(&pages), usize::from(is_box), "{name}");
        ear.take();
        room.apply(Command::Spent(COAT, true));
        assert_eq!(ear.take().is_empty(), !is_box, "{name}");
    }
}

#[test]
fn what_stands_for_emeralds_or_a_collectible_is_given_up_by_its_owner() {
    let emeralds = || called("nft_emerald_50", -1);
    let refused = |is_worth_any| Some(Objection::NoEmeralds(COAT, is_worth_any));
    let gives_nothing = || Some(Objection::GivesNothing);
    for (thing, user, end, right) in [
        (emeralds(), 1, End::Emeralds, None),
        (emeralds(), 2, End::Emeralds, refused(true)),
        (coat(-1), 1, End::Emeralds, refused(false)),
        // Nobody hears whose it is when it is worth nothing.
        (coat(-1), 2, End::Emeralds, refused(false)),
        (
            called("nft_emerald_50", 60),
            1,
            End::Emeralds,
            refused(false),
        ),
        (coat(-1), 1, End::Reward, None),
        (coat(-1), 2, End::Reward, gives_nothing()),
        (coat(60), 1, End::Reward, gives_nothing()),
    ] {
        let (mut room, pages) = furnished(Settings::default(), thing);
        let (visit, ear) = enter(&mut room, user, Rights::None);
        pages.take_all();
        room.apply(Command::UseUp(visit, COAT, end.clone()));
        let entries = pages.take_all();
        match (&entries[..], right) {
            ([Entry::UsedUp(_, given, item)], None) => {
                assert_eq!((given, item.id), (&end, COAT));
                ear.take();
                room.apply(Command::Reveal(COAT, Vec::new()));
                assert!(ear.take().iter().any(|told| told.contains('5')));
                room.apply(Command::PickUp(visit, COAT));
                assert!(pages.take_all().is_empty(), "it is gone");
            }
            ([Entry::Objected(_, fault)], Some(right)) => assert_eq!(*fault, right),
            other => panic!("{user} {end:?}: {other:?}"),
        }
    }
}

#[test]
fn what_is_not_there_is_no_box_and_nothing_is_said_of_emeralds() {
    let (mut room, pages) = furnished(Settings::default(), coat(-1));
    let (visit, _) = enter(&mut room, 1, Rights::Owner);
    pages.take_all();
    room.apply(Command::UseUp(visit, ItemId::new(77), End::Emeralds));
    assert_eq!(entries(&pages), [""; 0]);
    room.apply(Command::UseUp(visit, ItemId::new(77), End::Reward));
    let entries = pages.take_all();
    assert!(
        matches!(&entries[..], [Entry::Objected(_, Objection::GivesNothing)]),
        "{entries:?}"
    );
    // The room does not hear of what nobody has given up.
    room.apply(Command::Reveal(COAT, Vec::new()));
    room.apply(Command::UseUp(visit, COAT, End::Reward));
    assert_eq!(pages.take_all().len(), 1);
}
