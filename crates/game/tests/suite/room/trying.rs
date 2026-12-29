//! Trying a room out as a visitor would find it, and taking furniture of others out of a room.

use polaris_game::furniture::wired::Bounty;
use polaris_game::furniture::{FloorItem, Item, ItemId, Owner, Usage};
use polaris_game::room::bot::BotEntry;
use polaris_game::room::pet::PetEntry;
use polaris_game::{
    Arrangement, Command, Direction, Entry, Keys, Licence, Placement, Rights, Room, Settings, Sway,
    Tool, VisitId, WiredPass,
};
use polaris_runtime::Room as _;

use super::bots::bot;
use super::building::{enter, item};
use super::pets::pet;
use super::stage::{Ear, Pages, at, furnished};

const TRIES_OUT: WiredPass = WiredPass {
    may_look: false,
    may_set: Sway::Nothing,
    is_unkickable: false,
    bounty: Bounty::Nothing,
    is_testing: true,
    tries_out: true,
    owns_all: false,
};

fn of(owner: i32, kind: &str, id: i32) -> Item {
    let mut item = item(kind, ItemId::new(id), "0");
    std::sync::Arc::make_mut(&mut item.definition).states = 2;
    item.owner = Owner {
        id: owner,
        name: format!("user {owner}").into(),
    };
    item
}

/// A room of the first user, with a lamp of theirs, 5, and one of each of the second and third, 6 and 7.
fn room() -> (Room<Ear>, Pages) {
    let settings = Settings {
        owner: Owner {
            id: 1,
            name: "user 1".into(),
        },
        ..Settings::default()
    };
    let things = (1..=3_u8).map(|owner| FloorItem {
        item: of(owner.into(), "default", 4 + i32::from(owner)),
        position: at(owner.into(), 1),
        rotation: Direction::North,
        z: 0.0,
    });
    furnished(settings, Arrangement::new(things, [], false))
}

fn hand(room: &mut Room<Ear>, visit: VisitId, keys: Keys) {
    room.apply(Command::HandKeys(visit, keys, Vec::new()));
}

#[test]
fn an_owner_who_tries_the_room_out_builds_nothing() {
    let (mut room, pages) = room();
    let (one, ear) = enter(&mut room, 1, Rights::Owner);
    room.apply(Command::Entitle(one, Rights::Owner, TRIES_OUT));
    pages.take_all();
    ear.take();
    let lamp = ItemId::new(5);

    // Their client has moved it already, so it hears where it still is.
    room.apply(Command::Move(one, lamp, at(3, 3), Direction::East));
    assert_eq!(ear.take().len(), 2, "a refusal, and the lamp where it was");
    for command in [
        Command::PickUp(one, lamp),
        Command::PickUpMany(one, vec![lamp]),
        Command::Use(one, lamp),
        Command::UseAt(one, lamp, 0),
        Command::Build(one, Tool::Underpass(true)),
        // There is no such thing.
        Command::Move(one, ItemId::new(99), at(3, 3), Direction::East),
    ] {
        room.apply(command);
        assert_eq!(ear.take(), [""; 0]);
        assert_eq!(pages.take_all(), [] as [Entry; 0]);
    }

    // As soon as they do not, it is as it was.
    let builds = WiredPass {
        is_testing: false,
        tries_out: false,
        ..TRIES_OUT
    };
    room.apply(Command::Entitle(one, Rights::Owner, builds));
    room.apply(Command::PickUp(one, lamp));
    let taken = pages.take_all();
    assert!(matches!(&taken[..], [Entry::PickedUp(_, item)] if item.id == lamp));
}

#[test]
fn what_may_not_be_put_down_stays_with_whose_it_is() {
    let (mut room, pages) = room();
    let (one, ear) = enter(&mut room, 1, Rights::Owner);
    room.apply(Command::Entitle(one, Rights::Owner, TRIES_OUT));
    pages.take_all();
    ear.take();

    let lamp = of(1, "default", 8);
    let spot = Placement::Floor(at(0, 3), Direction::North);
    room.apply(Command::Place(one, Box::new(lamp), spot));
    assert_eq!(pages.take_all(), [Entry::Refused(one, ItemId::new(8))]);
    assert_eq!(ear.take().len(), 1);

    let frank = bot(3);
    let id = frank.id;
    let licence = Licence::default();
    room.apply(Command::PlaceBot(one, Box::new(frank), at(0, 3), licence));
    let refused = Entry::Bot(BotEntry::Refused(one, id));
    assert_eq!(pages.take_all(), [refused]);
    assert_eq!(ear.take().len(), 1);

    let rex = pet(3, 1);
    let id = rex.id;
    room.apply(Command::PlacePet(one, Box::new(rex), None, licence));
    let refused = Entry::Pet(PetEntry::Refused(one, id));
    assert_eq!(pages.take_all(), [refused]);
    assert_eq!(ear.take().len(), 1);
}

#[test]
fn what_is_for_everybody_still_works_while_a_room_is_tried_out() {
    let mut switch = of(1, "switch_remote_control", 8);
    std::sync::Arc::make_mut(&mut switch.definition).states = 5;
    assert_eq!(switch.usage(), Usage::Everybody);
    let things = [switch, of(1, "default", 5)].map(|item| FloorItem {
        item,
        position: at(1, 1),
        rotation: Direction::North,
        z: 0.0,
    });
    let (mut room, pages) = furnished(Settings::default(), Arrangement::new(things, [], false));
    let (one, _) = enter(&mut room, 1, Rights::Owner);
    room.apply(Command::Entitle(one, Rights::Owner, TRIES_OUT));
    room.apply(Command::Use(one, ItemId::new(8)));
    room.apply(Command::Use(one, ItemId::new(5)));
    // It goes on twice for whoever has rights, which they still do.
    let changed = pages.take_all().into_iter().map(|entry| match entry {
        Entry::Changed(record) => (record.id.get(), record.state),
        other => panic!("nothing else happens here: {other:?}"),
    });
    let changed: Vec<_> = changed.collect();
    assert_eq!(changed, [(8, "1".to_owned()), (8, "2".to_owned())]);
}

/// Who has what goes back to them once somebody with these rights has picked up everything there is.
fn picked_up(user: i32, rights: Rights, keys: Keys) -> Vec<(i32, i32)> {
    let (mut room, pages) = room();
    let (visit, _) = enter(&mut room, user, rights);
    hand(&mut room, visit, keys);
    pages.take_all();
    let all = [5, 6, 7].map(ItemId::new).to_vec();
    room.apply(Command::PickUpMany(visit, all));
    let entries = pages.take_all().into_iter();
    let items = entries.flat_map(|entry| match entry {
        Entry::PickedUp(_, item) => vec![*item],
        Entry::Cleared(items) => items,
        other => panic!("nothing else happens here: {other:?}"),
    });
    let mut back: Vec<_> = items.map(|item| (item.id.get(), item.owner.id)).collect();
    back.sort_unstable();
    back
}

#[test]
fn whoever_has_a_say_sends_what_others_have_there_back() {
    let none = Keys::default();
    let everything = [(5, 1), (6, 2), (7, 3)];
    assert_eq!(picked_up(1, Rights::Owner, none), everything);
    // The owner's stays with somebody they have only given rights.
    assert_eq!(picked_up(2, Rights::Given, none), [(6, 2), (7, 3)]);
    assert_eq!(picked_up(2, Rights::GroupAdmin, none), [(6, 2), (7, 3)]);
    // Decorating as a member of the group is not enough, unless the owner has given them rights as well.
    assert_eq!(picked_up(2, Rights::GroupMember, none), [(6, 2)]);
    assert_eq!(picked_up(2, Rights::None, none), [(6, 2)]);
    let given = Keys {
        has_rights: true,
        ..none
    };
    assert_eq!(picked_up(2, Rights::GroupMember, given), [(6, 2), (7, 3)]);
}

#[test]
fn what_staff_take_out_of_a_room_becomes_theirs() {
    let staff = Keys {
        owns_any_room: true,
        ..Keys::default()
    };
    let all = [(5, 9), (6, 9), (7, 9)];
    assert_eq!(picked_up(9, Rights::Owner, staff), all);
}
