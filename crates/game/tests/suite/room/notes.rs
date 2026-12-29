//! Notes on the walls: sticking them there, writing on them, reading them and tearing them off.

use std::sync::Arc;

use polaris_game::furniture::placing::Limits;
use polaris_game::furniture::{
    Definition, Drawing, Kind, Mount, Owner, Service, Stage, WallItem, WallPlace,
};
use polaris_game::{
    Arrangement, Command, Entry, Item, ItemId, Rights, Room, Settings, VisitId, Writing,
};
use polaris_runtime::Room as _;

use super::stage::{Ear, Pages, arrival, furnished};

const NOTE: ItemId = ItemId::new(5);
const OTHER: ItemId = ItemId::new(6);

fn item(kind: &str, id: ItemId, owner: i32, state: &str) -> Item {
    Item {
        id,
        definition: Arc::new(Definition {
            id: 1,
            title: String::new(),
            sprite: 1,
            name: kind.to_owned(),
            mount: Mount::Wall,
            width: 1,
            length: 1,
            height: 0.0,
            heights: Vec::new(),
            allows_stacking: false,
            allows_walking: false,
            allows_sitting: false,
            allows_lying: false,
            is_invisible: false,
            states: 1,
            kind: Kind::named(kind),
            service: Service::default(),
            drawing: Drawing::default(),
        }),
        owner: Owner {
            id: owner,
            name: format!("user {owner}").into(),
        },
        borrower: None,
        state: state.to_owned(),
        limited: None,
        rented_for: -1,
        allows_underpass: false,
        stage: Stage::default(),
        leads_to: None,
        crest: None,
        colour: None,
        video: None,
        growth: None,
        chest: None,
        scores: None,
        window: None,
    }
}

fn place() -> WallPlace {
    WallPlace::parse(":w=1,1 l=1,1 l").unwrap()
}

fn room(items: impl IntoIterator<Item = Item>) -> (Room<Ear>, Pages) {
    let settings = Settings {
        furniture: Limits {
            notes: 2,
            ..Limits::default()
        },
        ..Settings::default()
    };
    let hanging = items.into_iter().map(|item| WallItem {
        item,
        place: place(),
    });
    furnished(settings, Arrangement::new([], hanging, false))
}

fn enter(room: &mut Room<Ear>, user: i32, rights: Rights) -> (VisitId, Ear) {
    let ear = Ear::default();
    let mut arrival = arrival(user, u64::try_from(user).unwrap(), &ear);
    arrival.rights = rights;
    let visit = arrival.visit;
    room.apply(Command::Enter(Box::new(arrival)));
    ear.take();
    (visit, ear)
}

fn stick(room: &mut Room<Ear>, visit: VisitId, owner: i32) {
    let note = item("postit", NOTE, owner, "9CCEFF what was on it");
    room.apply(Command::Stick(visit, Box::new(note), place()));
}

fn write(room: &mut Room<Ear>, visit: VisitId, colour: Option<&'static str>, to: Option<i32>) {
    let writing = Writing {
        colour,
        text: "hello you".to_owned(),
        left_to: to.map(|id| Owner {
            id,
            name: "the owner".into(),
        }),
    };
    room.apply(Command::WriteNote(visit, NOTE, Box::new(writing)));
}

/// What was written down: whose a note is and what it says, or what has become of it.
fn kept(pages: &Pages) -> Vec<String> {
    let entries = pages.take_all().into_iter();
    let words = |entry| match entry {
        Entry::Placed(_, note) => format!("{} hangs, {}: {}", note.id, note.owner, note.state),
        Entry::Changed(note) => format!("{} says, {}: {}", note.id, note.owner, note.state),
        Entry::Refused(_, note) => format!("{note} is kept"),
        Entry::Discarded(note) => format!("{note} is gone"),
        Entry::TouchedPole(visit) => format!("{visit:?} touches the pole"),
        other => panic!("nothing else happens here: {other:?}"),
    };
    entries.map(words).collect()
}

#[test]
fn whoever_has_rights_sticks_a_note_on_a_wall_with_nothing_on_it() {
    let (mut room, pages) = room([]);
    let (visit, ear) = enter(&mut room, 1, Rights::Given);
    stick(&mut room, visit, 1);
    assert_eq!(ear.take(), ["5 hangs there, FFFF33"]);
    assert_eq!(kept(&pages), ["5 hangs, 1: FFFF33"]);
}

#[test]
fn somebody_without_rights_leaves_one_where_there_is_a_pole() {
    let (mut room, pages) = room([]);
    let (visit, ear) = enter(&mut room, 1, Rights::None);
    stick(&mut room, visit, 1);
    assert_eq!(ear.take(), [""; 0], "nobody says why");
    assert_eq!(kept(&pages), ["5 is kept"]);

    let pole = item("sticky_pole", OTHER, 9, "0");
    let (mut room, pages) = self::room([pole]);
    let (visit, ear) = enter(&mut room, 1, Rights::None);
    let (_, onlooker) = enter(&mut room, 2, Rights::Owner);
    ear.take();
    stick(&mut room, visit, 1);
    assert_eq!(ear.take(), ["5 hangs there, FFFF33", "write on 5"]);
    assert_eq!(onlooker.take(), ["5 hangs there, FFFF33"]);
    kept(&pages);

    // It is the owner's once they have written on it, and never yellow.
    write(&mut room, visit, None, Some(9));
    let [note] = &kept(&pages)[..] else {
        panic!("it is written on")
    };
    let state = note.strip_prefix("5 says, 9: ").unwrap();
    assert!(state.ends_with(" hello you") && !state.starts_with("FFFF33"));
    let colour = &state[..6];
    assert_eq!(ear.take(), [format!("5 hangs there, {colour}")]);
    // They cannot write on it again.
    write(&mut room, visit, Some("9CCEFF"), Some(9));
    write(&mut room, visit, Some("9CCEFF"), None);
    assert_eq!(kept(&pages), [""; 0]);
}

#[test]
fn there_are_only_so_many_notes_in_a_room() {
    let others = [6, 7].map(|id| item("postit", ItemId::new(id), 1, "FFFF33"));
    let (mut room, pages) = room(others);
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    stick(&mut room, visit, 1);
    assert_eq!(kept(&pages), ["5 is kept"]);
    assert_eq!(ear.take(), ["refused"]);
}

#[test]
fn a_note_is_written_on_by_whoever_it_is_and_those_with_rights() {
    let (mut room, pages) = room([
        item("postit", NOTE, 1, "FFFF33"),
        item("default", OTHER, 1, "0"),
    ]);
    let (theirs, ear) = enter(&mut room, 1, Rights::None);
    let (guest, _) = enter(&mut room, 2, Rights::None);
    let (helper, _) = enter(&mut room, 3, Rights::Given);
    ear.take();
    write(&mut room, guest, Some("FF9CFF"), None);
    assert_eq!(kept(&pages), [""; 0]);
    write(&mut room, theirs, Some("FF9CFF"), None);
    write(&mut room, helper, Some("9CCEFF"), None);
    assert_eq!(
        kept(&pages),
        ["5 says, 1: FF9CFF hello you", "5 says, 1: 9CCEFF hello you"]
    );
    assert_eq!(
        ear.take(),
        ["5 hangs there, FF9CFF", "5 hangs there, 9CCEFF"],
        "what it says is only told to who reads it"
    );
}

#[test]
fn anybody_reads_a_note() {
    let (mut room, pages) = room([
        item("postit", NOTE, 1, "FF9CFF hello you"),
        item("postit", OTHER, 1, "0"),
    ]);
    let (guest, ear) = enter(&mut room, 2, Rights::None);
    for note in [NOTE, OTHER, ItemId::new(9)] {
        room.apply(Command::ReadNote(guest, note));
    }
    assert_eq!(ear.take(), ["5 reads FF9CFF hello you", "6 reads FFFF33"]);
    assert_eq!(kept(&pages), [""; 0]);
}

#[test]
fn a_note_is_torn_off_by_its_owner_and_the_rooms_and_never_picked_up() {
    let notes = || {
        [
            item("postit", NOTE, 1, "FFFF33"),
            item("external_image", OTHER, 1, "{}"),
            item("default", ItemId::new(7), 1, "0"),
        ]
    };
    for (user, rights, may) in [
        (1, Rights::None, true),
        (2, Rights::Owner, true),
        (2, Rights::GroupAdmin, false),
    ] {
        let (mut room, pages) = room(notes());
        let (visit, ear) = enter(&mut room, user, rights);
        room.apply(Command::PickUp(visit, NOTE));
        assert_eq!(kept(&pages), [""; 0]);
        for id in [5, 6, 7] {
            room.apply(Command::TearOff(visit, ItemId::new(id)));
        }
        let (gone, seen): (&[&str], &[&str]) = if may {
            (
                &["5 is gone", "6 is gone"],
                &["5 hangs no more", "6 hangs no more"],
            )
        } else {
            (&[], &[])
        };
        assert_eq!(kept(&pages), gone);
        assert_eq!(ear.take(), seen);
    }
}

#[test]
fn whoever_touches_the_pole_is_told_what_it_is_for() {
    let (mut room, pages) = room([item("sticky_pole", OTHER, 9, "0")]);
    let (guest, _) = enter(&mut room, 2, Rights::None);
    room.apply(Command::Use(guest, OTHER));
    assert_eq!(kept(&pages), [format!("{guest:?} touches the pole")]);
}
