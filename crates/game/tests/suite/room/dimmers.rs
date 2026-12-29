//! The light in a room, and the dimmer that sets it.

use std::sync::Arc;

use polaris_game::furniture::{Kind, Light, Lights, Mount, Owner, WallItem, WallPlace, packet};
use polaris_game::{
    Arrangement, Command, Definition, Dimming, Entry, Item, ItemId, Placement, Rights, Room,
    Settings, VisitId,
};
use polaris_runtime::Room as _;

use super::stage::{Ear, Pages, arrival, furnished};

/// The second of these is on.
const LIT: &str = "1,1,2,#74F5F5,100;2,2,1,#0053F7,76,1;1,3,1,#E759DE,200;";

fn dimmer(id: i32, state: &str) -> WallItem {
    WallItem {
        item: Item {
            id: ItemId::new(id),
            definition: Arc::new(Definition {
                id: 1,
                title: String::new(),
                sprite: 1,
                name: "roomdimmer".to_owned(),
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
                kind: Kind::named("dimmer"),
                service: polaris_game::furniture::Service::default(),
                drawing: polaris_game::furniture::Drawing::default(),
            }),
            owner: Owner {
                id: 1,
                name: "user 1".into(),
            },
            borrower: None,
            state: state.to_owned(),
            limited: None,
            rented_for: -1,
            allows_underpass: false,
            stage: polaris_game::furniture::Stage::default(),
            leads_to: None,
            crest: None,
            colour: None,
            video: None,
            growth: None,
            chest: None,
            scores: None,
            window: None,
        },
        place: WallPlace::parse(":w=1,1 l=1,1 l").unwrap(),
    }
}

fn room(lights: &str, dimmers: impl IntoIterator<Item = WallItem>) -> (Room<Ear>, Pages) {
    let settings = Settings {
        lights: Lights::read(lights),
        ..Settings::default()
    };
    furnished(settings, Arrangement::new([], dimmers, false))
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

/// What the ledger has of the light: how it is kept, and the states of dimmers.
fn kept(pages: &Pages) -> Vec<String> {
    let entries = pages.take_all().into_iter();
    entries
        .map(|entry| match entry {
            Entry::Lit(lights) => lights.to_string(),
            Entry::Placed(_, record) | Entry::Changed(record) => record.state,
            other => panic!("nothing else happens here: {other:?}"),
        })
        .collect()
}

fn light(number: i32) -> Light {
    Light {
        number,
        is_on: false,
        is_behind: true,
        colour: "#EA4532".to_owned(),
        brightness: 90,
        spares_lamps: false,
    }
}

fn hex(packet: &polaris_protocol::Packet) -> String {
    use std::fmt::Write;
    packet.frame().iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").unwrap();
        hex
    })
}

/// These are what the emulator's own classes write.
#[test]
fn clients_are_told_of_the_light_as_by_the_emulator() {
    for (kept, theirs) in [
        (
            "",
            "000000550a9600000003000000020000000200000002000723303030303030000000ff0000000100000002\
             000723303030303030000000ff0000000300000002000723303030303030000000ff010000002a00000003\
             000000",
        ),
        (
            LIT,
            "000000550a96000000030000000200000002000000010007233030353346370000004c0000000100000002\
             000723373446354635000000640000000300000001000723453735394445000000c8010000002a00000003\
             010000",
        ),
        (
            "1,3,2,#74F5F5,100;1,1,1,#0053F7,76,1;1,2,1,#E759DE,200,0;",
            "000000550a9600000003000000010000000200000001000723453735394445000000c80000000100000001\
             0007233030353346370000004c000000030000000200072337344635463500000064010000002a00000003\
             000100",
        ),
    ] {
        let dimmer = dimmer(42, "2,1,2,#FF00FF,255");
        let ours = packet::lights(&Lights::read(kept), Some(&dimmer.item));
        assert_eq!(hex(&ours.unwrap()), theirs);
    }
}

#[test]
fn whoever_has_rights_switches_the_dimmer() {
    let (mut room, pages) = room(LIT, [dimmer(5, "2,1,2,#74F5F5,100")]);
    let (guest, _) = enter(&mut room, 1, Rights::None);
    let (friend, ear) = enter(&mut room, 2, Rights::Given);
    room.apply(Command::Dim(guest, Dimming::Switch));
    assert_eq!(kept(&pages), [""; 0]);
    let states = ["1,2,1,#0053F7,76,1", "2,2,1,#0053F7,76,1"];
    for state in states {
        room.apply(Command::Dim(friend, Dimming::Switch));
        assert_eq!(ear.take(), [format!("5 hangs there, {state}")]);
        assert_eq!(kept(&pages), [state]);
    }
}

#[test]
fn a_light_is_set_and_shines_when_it_is_applied() {
    let (mut room, pages) = room(LIT, [dimmer(5, "1,2,1,#0053F7,76,1")]);
    let (guest, other) = enter(&mut room, 1, Rights::None);
    let (owner, ear) = enter(&mut room, 2, Rights::Owner);
    other.take();
    let set =
        |visit, number, is_applied| Command::Dim(visit, Dimming::Set(light(number), is_applied));
    room.apply(set(guest, 1, true));
    assert_eq!(kept(&pages), [""; 0]);

    room.apply(set(owner, 1, false));
    let first = "1,1,2,#EA4532,90;2,2,1,#0053F7,76,1;1,3,1,#E759DE,200;";
    assert_eq!(kept(&pages), [first]);
    assert_eq!(ear.take(), ["lights, 2 of them on"]);
    assert_eq!(other.take(), [""; 0]);

    room.apply(set(owner, 3, true));
    let third = "2,3,2,#EA4532,90";
    let all = format!("1,1,2,#EA4532,90;1,2,1,#0053F7,76,1;{third};");
    assert_eq!(kept(&pages), [third, &*all]);
    let shown = format!("5 hangs there, {third}");
    assert_eq!(ear.take(), [&*shown, "lights, 3 of them on"]);
    assert_eq!(other.take(), [shown]);

    // The window of a guest may be open as well.
    room.apply(Command::Dim(guest, Dimming::Look));
    assert_eq!(other.take(), ["lights, 3 of them on"]);
}

#[test]
fn a_room_has_one_dimmer_which_shines_at_once() {
    let (mut room, pages) = room(LIT, []);
    let (owner, ear) = enter(&mut room, 1, Rights::Owner);
    let place = |id| {
        let WallItem { item, place } = dimmer(id, "");
        Command::Place(owner, Box::new(item), Placement::Wall(place))
    };
    room.apply(place(5));
    let state = "2,2,1,#0053F7,76,1";
    let shown = [
        "5 hangs there, ".to_owned(),
        format!("5 hangs there, {state}"),
    ];
    assert_eq!(ear.take(), shown);
    assert_eq!(kept(&pages), ["", state]);

    room.apply(place(6));
    assert_eq!(ear.take(), ["refused"]);
    let refused = Entry::Refused(owner, ItemId::new(6));
    assert_eq!(pages.take_all(), [refused]);
    // Once the first is gone there is room for it.
    room.apply(Command::PickUp(owner, ItemId::new(5)));
    room.apply(place(6));
    assert!(ear.take().contains(&format!("6 hangs there, {state}")));
}
