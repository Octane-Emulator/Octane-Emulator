//! Furniture that decides something for the whole room, or for the part of it around it.

use std::sync::{Arc, Mutex};

use octane_game::furniture::{FloorItem, Item, ItemId, Owner};
use octane_game::room::packet::{self, Ruling};
use octane_game::{
    Adorning, Arrangement, Arrival, Client, Command, Departure, Direction, Entry, ExactSpot,
    Layout, Order, Placement, Position, Rights, Room, Settings, VisitId, Voice,
};
use octane_protocol::Packet;
use octane_runtime::{Room as _, RoomId};

use super::building::{enter, item};
use super::stage::{DOOR, Ear, Pages, arrival, at, furnished, line, settle, tick};

const CONTROL: ItemId = ItemId::new(5);
const THING: ItemId = ItemId::new(6);

fn standing(item: Item, position: Position) -> FloorItem {
    FloorItem {
        item,
        position,
        rotation: Direction::North,
        z: 0.0,
    }
}

/// A room with something in a corner of it, and whatever else.
fn room(kind: &str, state: &str, others: Vec<FloorItem>) -> (Room<Ear>, Pages) {
    let control = standing(item(kind, CONTROL, state), at(4, 2));
    let items = std::iter::once(control).chain(others);
    furnished(Settings::default(), Arrangement::new(items, [], false))
}

/// Something that belongs to user 2.
fn theirs(kind: &str) -> Item {
    let mut item = item(kind, THING, "0");
    item.owner = Owner {
        id: 2,
        name: "user 2".into(),
    };
    item
}

fn owner(room: &mut Room<Ear>) -> (VisitId, Ear) {
    let (visit, ear) = enter(room, 1, Rights::Owner);
    settle(room, visit, at(1, 0));
    ear.take();
    (visit, ear)
}

fn states(pages: &Pages) -> Vec<String> {
    let words = |entry| match entry {
        Entry::Changed(record) => record.state,
        Entry::Placed(..) => "placed".to_owned(),
        Entry::PickedUp(..) => "picked up".to_owned(),
        Entry::Cleared(items) => {
            let of = |item: &Item| format!("{} of {}", item.id, item.owner.id);
            format!("back: {:?}", items.iter().map(of).collect::<Vec<_>>())
        }
        Entry::Refused(..) => "refused".to_owned(),
        Entry::CameraOff(is_off) => format!("camera off: {is_off}"),
        Entry::KickWars(is_on) => format!("kick wars: {is_on}"),
        other => panic!("nothing else happens here: {other:?}"),
    };
    pages.take_all().into_iter().map(words).collect()
}

fn put(room: &mut Room<Ear>, visit: VisitId, item: Item, to: Position) {
    let place = Placement::Floor(to, Direction::North);
    room.apply(Command::Place(visit, Box::new(item), place));
}

fn set(values: &[(&str, &str)]) -> Adorning {
    let own = |&(name, value): &(&str, &str)| (name.to_owned(), value.to_owned());
    Adorning::Set {
        values: values.iter().map(own).collect(),
        may_advertise: false,
        may_link: false,
        hosts: String::new(),
        sign: Some(Arc::clone(&item("sign", THING, "").definition)),
    }
}

#[test]
fn a_switch_is_told_to_everybody_and_to_whoever_comes_later() {
    for (kind, on) in [
        ("conf_chooser_disable", "rules: [0, 1, 0, 0, 0, 0]"),
        ("wf_conf_camera_disable", "rules: [0, 0, 0, 0, 0, 1]"),
    ] {
        let (mut room, pages) = room(kind, "0", vec![]);
        let (one, ear) = owner(&mut room);
        let (two, other) = enter(&mut room, 2, Rights::None);
        room.apply(Command::Use(two, CONTROL));
        assert_eq!(states(&pages), [""; 0], "{kind} is for those with rights");

        ear.take();
        room.apply(Command::Use(one, CONTROL));
        let said = states(&pages);
        // The hotel is who takes photos, so it has to know as well.
        let is_camera = kind == "wf_conf_camera_disable";
        assert_eq!(said.first().map(String::as_str), Some("1"));
        assert_eq!(said.contains(&"camera off: true".to_owned()), is_camera);
        assert!(ear.take().contains(&on.to_owned()), "{kind}");
        assert!(other.take().contains(&on.to_owned()));

        let late = Ear::default();
        room.apply(Command::Enter(Box::new(arrival(3, 3, &late))));
        assert!(late.take().contains(&on.to_owned()));

        room.apply(Command::PickUp(one, CONTROL));
        let off = "rules: [0, 0, 0, 0, 0, 0]".to_owned();
        assert!(ear.take().contains(&off), "it is gone, and rules nothing");
    }
}

#[test]
fn what_is_out_of_sight_is_listed_while_a_switch_is_on() {
    let mut hidden = item("default", THING, "0");
    Arc::make_mut(&mut hidden.definition).is_invisible = true;
    let (mut room, _) = room(
        "conf_invis_control",
        "0",
        vec![standing(hidden.clone(), at(3, 0))],
    );
    let (one, ear) = owner(&mut room);
    room.apply(Command::Use(one, CONTROL));
    let heard = ear.take();
    assert!(heard.contains(&"unseen: true [6]".to_owned()), "{heard:?}");
    assert!(heard.contains(&"rules: [0, 0, 0, 1, 0, 0]".to_owned()));

    hidden.id = ItemId::new(7);
    put(&mut room, one, hidden, at(2, 0));
    let heard = ear.take();
    assert!(
        heard.iter().any(|w| w == "unseen: true [6, 7]"),
        "{heard:?}"
    );
    room.apply(Command::Use(one, CONTROL));
    assert!(ear.take().contains(&"unseen: false []".to_owned()));
}

#[test]
fn nobody_hands_anything_over_while_their_hands_are_tied() {
    let (mut room, _) = room("wf_conf_handitem_block", "0", vec![]);
    let (one, ear) = owner(&mut room);
    let (two, other) = enter(&mut room, 2, Rights::None);
    room.apply(Command::Order(one, Order::Hold(7)));
    settle(&mut room, two, at(2, 0));
    ear.take();
    other.take();

    room.apply(Command::Use(one, CONTROL));
    assert!(ear.take().contains(&"hands are tied: true".to_owned()));
    room.apply(Command::HandTo(one, 2));
    room.apply(Command::PutAway(one));
    assert_eq!(ear.take(), [""; 0]);

    room.apply(Command::Use(one, CONTROL));
    ear.take();
    other.take();
    room.apply(Command::HandTo(one, 9));
    assert_eq!(ear.take(), [""; 0], "there is nobody like that");
    room.apply(Command::HandTo(one, 2));
    assert_eq!(ear.take(), ["0 holds 0", "1 holds 7"]);
    assert_eq!(other.take(), ["0 holds 0", "handed 7 by 0", "1 holds 7"]);
    room.apply(Command::PutAway(two));
    assert_eq!(ear.take(), ["1 holds 0"]);
}

#[test]
fn a_door_may_let_nobody_out() {
    for (state, leaves) in [("0", true), ("1", false)] {
        let (mut room, _) = room("conf_doorkick_disable", state, vec![]);
        let (one, ear) = owner(&mut room);
        settle(&mut room, one, DOOR);
        let has_left = ear.take().iter().any(|word| word.starts_with("left"));
        assert_eq!(has_left, leaves, "{state}");
    }
}

#[test]
fn everybody_may_be_let_show_everybody_out() {
    let (mut room, pages) = room("conf_kickwars_enable", "1", vec![]);
    let (one, _) = owner(&mut room);
    assert_eq!(states(&pages), ["kick wars: true"]);
    enter(&mut room, 2, Rights::None);
    room.apply(Command::Use(one, CONTROL));
    assert_eq!(states(&pages), ["0", "kick wars: false"]);
}

#[test]
fn nobody_is_heard_in_an_area_that_is_on() {
    let area = "state=1;tilesLeft=0;tilesRight=1;tilesFront=0;tilesBack=1;";
    let (mut room, pages) = room("mutearea", area, vec![]);
    let (one, _) = owner(&mut room);
    let (two, _) = enter(&mut room, 2, Rights::None);
    settle(&mut room, two, at(2, 0));
    let (three, ear) = enter(&mut room, 3, Rights::None);

    let says = |room: &mut Room<Ear>, from: Position, voice: Voice| {
        settle(room, two, from);
        ear.take();
        room.apply(Command::Say(two, Box::new(line(voice, "hello"))));
        ear.take().iter().any(|word| word.contains("hello"))
    };
    assert!(says(&mut room, at(2, 1), Voice::Shout), "outside it");
    assert!(
        !says(&mut room, at(3, 1), Voice::Shout),
        "in a corner of it"
    );
    assert!(!says(&mut room, at(3, 1), Voice::Whisper(3)));
    assert!(says(&mut room, at(3, 0), Voice::Shout), "beyond it");

    settle(&mut room, two, at(3, 1));
    room.apply(Command::Use(three, CONTROL));
    assert!(!says(&mut room, at(3, 1), Voice::Shout), "it is still on");
    states(&pages);
    room.apply(Command::Use(one, CONTROL));
    assert!(says(&mut room, at(3, 1), Voice::Shout), "it is off");
    assert!(states(&pages).concat().contains("state=0"));
}

#[test]
fn whoever_is_named_builds_in_an_area_with_what_is_theirs() {
    let (mut room, pages) = room("buildarea", "0", vec![]);
    let (one, _) = owner(&mut room);
    let named = [
        ("tilesRight", "1"),
        ("tilesBack", "1"),
        ("builders", "user 2;user 4"),
    ];
    room.apply(Command::Adorn(one, CONTROL, set(&named)));
    assert_eq!(states(&pages).len(), 1);

    let (two, _) = enter(&mut room, 2, Rights::None);
    let (three, _) = enter(&mut room, 3, Rights::None);
    put(&mut room, two, theirs("default"), at(2, 1));
    assert_eq!(states(&pages), ["refused"], "it is not in the area");
    put(&mut room, three, theirs("default"), at(3, 1));
    assert_eq!(states(&pages), ["refused"], "they are not named");
    put(&mut room, two, theirs("roller"), at(3, 1));
    assert_eq!(states(&pages), ["refused"], "that is for those with rights");
    put(&mut room, two, theirs("default"), at(3, 1));
    assert_eq!(states(&pages), ["placed"]);

    let to = |square| Command::Move(two, THING, square, Direction::North);
    room.apply(to(at(2, 0)));
    assert_eq!(states(&pages), [""; 0], "it stays in the area");
    room.apply(to(at(4, 1)));
    assert_eq!(states(&pages), ["0"]);

    // The area no longer reaches there, and what is there goes back.
    room.apply(Command::Adorn(one, CONTROL, set(&[("tilesRight", "0")])));
    let kept = states(&pages);
    assert_eq!(kept.last().unwrap(), "back: [\"6 of 2\"]", "{kept:?}");
}

#[test]
fn an_area_that_is_put_elsewhere_gives_back_what_was_built_in_it() {
    for is_exact in [false, true] {
        let (mut room, pages) = room(
            "buildarea",
            "0",
            vec![standing(theirs("default"), at(3, 1))],
        );
        let (one, _) = owner(&mut room);
        let named = [
            ("tilesRight", "1"),
            ("tilesBack", "1"),
            ("builders", "user 2"),
        ];
        room.apply(Command::Adorn(one, CONTROL, set(&named)));
        states(&pages);
        room.apply(if is_exact {
            let spot = ExactSpot {
                square: at(1, 2),
                rotation: Direction::North,
                z: 0.5,
                may_choose_height: true,
            };
            Command::PutAt(one, CONTROL, spot)
        } else {
            Command::Move(one, CONTROL, at(1, 2), Direction::North)
        });
        let back = "back: [\"6 of 2\"]".to_owned();
        assert!(states(&pages).contains(&back), "exactly: {is_exact}");
    }
}

#[test]
fn whoever_sets_an_area_sees_for_a_while_how_far_it_reaches() {
    let (mut room, _) = room("mutearea", "0", vec![]);
    let (one, ear) = owner(&mut room);
    let (_, other) = enter(&mut room, 2, Rights::None);
    ear.take();
    room.apply(Command::Adorn(one, CONTROL, set(&[("tilesBack", "1")])));
    let heard = ear.take().len();
    assert_eq!(heard, other.take().len() + 1, "the signs are for one");
    for _ in 0..5 {
        tick(&mut room);
    }
    ear.take();
    tick(&mut room);
    assert_eq!(ear.take().len(), 2, "two signs are gone");
}

#[test]
fn wired_boxes_are_kept_from_newcomers_as_a_room_wants() {
    let boxed = item("wf_trg_says_something", THING, "0");
    for (state, count) in [("0", 2), ("1", 1)] {
        let control = item("wf_conf_hidewired", CONTROL, state);
        let items = [control, boxed.clone()];
        let items = (1..).zip(items).map(|(x, item)| standing(item, at(x, 1)));
        let (mut room, ear) = quiet(Arrangement::new(items, [], false));
        room.apply(Command::Enter(Box::new(come(&ear))));
        let floor = ear.last(1778).unwrap();
        let shown = ["wf_conf_hidewired", "wf_trg_says_something"]
            .iter()
            .zip([CONTROL, THING])
            .filter(|(_, id)| floor.contains(&format!("{:08x}00000001", id.get())))
            .count();
        assert_eq!(shown, count, "{floor}");
    }
}

/// Hears packets as they are.
#[derive(Debug, Clone, Default)]
struct Raw(Arc<Mutex<Vec<(u16, String)>>>);

impl Client for Raw {
    fn send(&self, packet: &Packet) {
        let heard = (packet.header().get(), hex(packet));
        self.0.lock().unwrap().push(heard);
    }

    fn left(self, _: Departure) {}
}

fn hex(packet: &Packet) -> String {
    use std::fmt::Write;
    packet.frame().iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").unwrap();
        hex
    })
}

impl Raw {
    /// The last packet of a sort since last asked.
    fn last(&self, sort: u16) -> Option<String> {
        let heard = std::mem::take(&mut *self.0.lock().unwrap());
        let of_sort = heard.into_iter().filter(|(header, _)| *header == sort);
        of_sort.map(|(_, hex)| hex).next_back()
    }
}

fn quiet(arrangement: Arrangement) -> (Room<Raw>, Raw) {
    let room = Room::new(
        RoomId::new(12),
        Layout::parse("0000\r0000", 0, 0, 2).unwrap(),
        Settings::default(),
        arrangement,
        Pages::default(),
    );
    (room, Raw::default())
}

/// User 1, whose room it is.
fn come(ear: &Raw) -> Arrival<Raw> {
    let arrival = arrival(1, 1, &Ear::default());
    Arrival {
        client: ear.clone(),
        rights: Rights::Owner,
        by: arrival.by,
        visit: arrival.visit,
        profile: arrival.profile,
        presence: arrival.presence,
        ears: arrival.ears,
        words: arrival.words,
        keys: arrival.keys,
        wired: arrival.wired,
        understands: arrival.understands,
        pocket: arrival.pocket,
        headway: arrival.headway,
        effect: arrival.effect,
        effect_for: 0,
        muted_until: 0,
        silenced_until: 0,
        pace: arrival.pace,
        welcome: arrival.welcome,
        afterword: arrival.afterword,
        sent: arrival.sent,
        poll: arrival.poll,
    }
}

/// What somebody with rights hears of this sort, once these are put down and then the first picked up.
fn heard(items: Vec<Item>, sort: u16) -> [Option<String>; 2] {
    let (mut room, ear) = quiet(Arrangement::new([], [], false));
    let arrival = come(&ear);
    let visit = arrival.visit;
    room.apply(Command::Enter(Box::new(arrival)));
    ear.last(sort);
    let first = items[0].id;
    for (x, item) in (1..).zip(items) {
        let place = Placement::Floor(at(x, 1), Direction::North);
        room.apply(Command::Place(visit, Box::new(item), place));
    }
    let placed = ear.last(sort);
    room.apply(Command::PickUp(visit, first));
    [placed, ear.last(sort)]
}

#[test]
fn what_rules_a_room_is_told_as_the_emulator_tells_it() {
    let path = std::env::var("OCTANE_RULING_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/ruling.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let (id, other) = (ItemId::new(1), ItemId::new(77));
    let mut lines = 0;
    for line in golden.lines().filter(|line| !line.starts_with('#')) {
        let (what, right) = line.split_once('\t').unwrap();
        let (subject, rest) = what.split_once(' ').unwrap();
        let ours = match subject {
            "rules" => {
                let on = |place| rest.as_bytes()[place] == b'1';
                let ruling = Ruling {
                    ties_hands: on(0),
                    hides_people: on(1),
                    moves_furniture: on(2),
                    hides_unseen: on(3),
                    forbids_photos: on(4),
                };
                hex(&packet::ruling(&ruling).unwrap())
            }
            "hides" => {
                let (is_there, state) = rest.split_once(' ').unwrap();
                let [placed, gone] = heard(vec![item("conf_area_hide", other, state)], 6001);
                if is_there == "true" {
                    placed.unwrap()
                } else if state.starts_with("state=1") {
                    gone.unwrap()
                } else {
                    assert_eq!(gone, None, "it hid nothing");
                    continue;
                }
            }
            "unseen" => {
                let (state, details) = rest.split_once(' ').unwrap();
                let mut target = item("default", other, "0");
                // How that is read is the server's to test.
                let is_invisible = ["is_invisible", "x-is_invisible!", "éis_invisible"]
                    .contains(&details)
                    || details.contains("IS_INVISIBLE");
                Arc::make_mut(&mut target.definition).is_invisible = is_invisible;
                let [placed, _] = heard(vec![item("conf_invis_control", id, state), target], 5104);
                placed.unwrap()
            }
            "hands" => {
                let control = item("conf_handitem_block", id, rest);
                let [placed, _] = heard(vec![control], 5105);
                placed.unwrap()
            }
            other => panic!("{other}"),
        };
        assert_eq!(ours, right, "{what}");
        lines += 1;
    }
    assert!(lines > 55, "{lines} lines");
}
