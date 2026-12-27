//! Rollers, and the switch that says how fast they go.

use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

use polaris_game::floor::height;
use polaris_game::furniture::placing::Limits;
use polaris_game::furniture::{FloorItem, Item, ItemId, Spot};
use polaris_game::{
    Arrangement, Client, Command, Departure, Direction, Entry, Layout, Order, Placement, Position,
    Rights, RollerRules, Room, Settings, VisitId,
};
use polaris_protocol::Packet;
use polaris_runtime::{Room as _, RoomId, Tick};

use super::building::{enter, item};
use super::stage::{Ear, Pages, arrival, at, furnished, tick};

const ROLLER: ItemId = ItemId::new(5);
const NEXT: ItemId = ItemId::new(6);
const CRATE: ItemId = ItemId::new(7);
const DIAL: ItemId = ItemId::new(8);

fn standing(item: Item, position: Position, z: f64) -> FloorItem {
    FloorItem {
        item,
        position,
        rotation: Direction::East,
        z,
    }
}

/// Something that is so high, and that people can or cannot walk on.
fn thing(kind: &str, id: ItemId, height: f64, is_walked_on: bool) -> Item {
    let mut item = item(kind, id, "0");
    let definition = Arc::make_mut(&mut item.definition);
    definition.height = height;
    definition.allows_walking = is_walked_on;
    item
}

fn roller(id: ItemId, x: u16, y: u16) -> FloorItem {
    standing(thing("roller", id, 0.5, true), at(x, y), 0.0)
}

fn turning(speed: i32) -> Settings {
    Settings {
        rollers: RollerRules { speed, carries: 1 },
        ..Settings::default()
    }
}

fn room(settings: Settings, items: Vec<FloorItem>) -> (Room<Ear>, Pages) {
    furnished(settings, Arrangement::new(items, [], false))
}

/// Lets somebody in who owns the room, and puts them somewhere without their walking there.
fn owner_at(room: &mut Room<Ear>, to: Position) -> (VisitId, Ear) {
    let (visit, ear) = enter(room, 1, Rights::Owner);
    room.apply(Command::Order(visit, Order::Leap(true)));
    room.apply(Command::Walk(visit, to));
    room.apply(Command::Order(visit, Order::Leap(false)));
    ear.take();
    (visit, ear)
}

/// What somebody has heard of things and people that roll.
fn rolled(ear: &Ear) -> Vec<String> {
    let is_of_rolling = |what: &String| what.contains(" leaps ") || what.contains(" rolls ");
    ear.take().into_iter().filter(is_of_rolling).collect()
}

/// Where something was last written down to be.
fn written_down(pages: &Pages) -> Vec<(i32, Position, f64)> {
    let entries = pages.take_all().into_iter();
    let places = entries.filter_map(|entry| match entry {
        Entry::Changed(record) => match record.spot {
            Spot::Floor { position, z, .. } => Some((record.id.get(), position, z)),
            Spot::Wall(_) => None,
        },
        _ => None,
    });
    places.collect()
}

#[test]
fn a_roller_takes_people_and_things_to_the_next_and_they_go_on_from_there() {
    let crate_on_it = standing(thing("default", CRATE, 1.0, true), at(1, 1), 0.5);
    let items = vec![roller(ROLLER, 1, 1), roller(NEXT, 2, 1), crate_on_it];
    let (mut room, pages) = room(turning(0), items);
    let (_, ear) = owner_at(&mut room, at(1, 1));
    tick(&mut room);
    assert_eq!(
        rolled(&ear),
        [
            "0 leaps from 1,1 at 1.5 to 2,1 at 0.5",
            "7 rolls from 1,1 at 0.5 to 2,1 at 0.5 on 5"
        ]
    );
    // They go at every cycle, and in the end come down to the floor.
    tick(&mut room);
    assert_eq!(
        rolled(&ear)[1],
        "7 rolls from 2,1 at 0.5 to 3,1 at 0.0 on 6"
    );
    // What is on the floor is written down after a while, and only once.
    pages.take_all();
    for _ in 0..60 {
        tick(&mut room);
    }
    assert_eq!(written_down(&pages), [(7, at(3, 1), 0.0)]);
}

#[test]
fn rollers_go_as_often_as_the_room_says_and_not_at_all_at_minus_one() {
    let (mut room, _) = room(turning(2), vec![roller(ROLLER, 1, 1)]);
    let (visit, ear) = owner_at(&mut room, at(1, 1));
    let turns = |room: &mut Room<Ear>, cycles: u32| {
        let count = |_| {
            tick(room);
            let heard = ear.take();
            heard.iter().any(|what| what.contains("leaps"))
        };
        (0..cycles).map(count).collect::<Vec<_>>()
    };
    assert_eq!(turns(&mut room, 3), [false, false, true]);
    room.apply(Command::SetRollerSpeed(-1));
    room.apply(Command::Order(visit, Order::Leap(true)));
    room.apply(Command::Walk(visit, at(1, 1)));
    ear.take();
    assert_eq!(turns(&mut room, 5), [false; 5]);
    // They have waited long enough by the time they may turn again.
    room.apply(Command::SetRollerSpeed(4));
    assert_eq!(turns(&mut room, 1), [true]);
}

#[test]
fn what_somebody_has_just_put_on_a_roller_stays_there_for_a_cycle() {
    let (mut room, _) = room(turning(0), vec![roller(ROLLER, 1, 1)]);
    let (visit, ear) = owner_at(&mut room, at(4, 0));
    let crate_ = Box::new(thing("default", CRATE, 1.0, false));
    let place = Placement::Floor(at(1, 1), Direction::North);
    room.apply(Command::Place(visit, crate_, place));
    ear.take();
    tick(&mut room);
    assert_eq!(rolled(&ear), [""; 0]);
    tick(&mut room);
    assert_eq!(
        rolled(&ear)[0],
        "7 rolls from 1,1 at 0.5 to 2,1 at 0.0 on 5"
    );
}

#[test]
fn a_roller_goes_on_the_floor_itself() {
    let below = standing(thing("default", CRATE, 0.5, true), at(3, 1), 0.0);
    for (is_free, refused) in [(false, true), (true, false)] {
        let settings = Settings {
            furniture: Limits {
                rollers_are_free: is_free,
                ..Limits::default()
            },
            ..turning(-1)
        };
        let (mut room, pages) = room(settings, vec![below.clone()]);
        let (visit, _) = enter(&mut room, 1, Rights::Owner);
        let place = Placement::Floor(at(3, 1), Direction::North);
        let one = Box::new(thing("roller", ROLLER, 0.5, true));
        room.apply(Command::Place(visit, one, place));
        let entries = pages.take_all();
        assert_eq!(matches!(entries[..], [Entry::Refused(..)]), refused);
    }
}

#[test]
fn nobody_is_lifted_and_nobody_is_rolled_onto_somebody_else() {
    let step = standing(thing("default", CRATE, 1.0, true), at(2, 1), 0.0);
    let (mut room, _) = room(turning(0), vec![roller(ROLLER, 1, 1), step]);
    let (_, ear) = owner_at(&mut room, at(1, 1));
    tick(&mut room);
    assert_eq!(rolled(&ear), [""; 0]);

    let (mut room, _) = super::rolling::room(turning(0), vec![roller(ROLLER, 1, 1)]);
    let (_, ear) = owner_at(&mut room, at(1, 1));
    let (other, _) = enter(&mut room, 2, Rights::None);
    room.apply(Command::Order(other, Order::Leap(true)));
    room.apply(Command::Walk(other, at(2, 1)));
    ear.take();
    tick(&mut room);
    assert_eq!(rolled(&ear), [""; 0]);
}

#[test]
fn whoever_is_rolled_onto_a_plate_presses_it_once_they_are_there() {
    let plate = standing(thing("pressureplate", CRATE, 0.0, true), at(2, 1), 0.0);
    let (mut room, _) = room(turning(1), vec![roller(ROLLER, 1, 1), plate]);
    let (_, ear) = owner_at(&mut room, at(1, 1));
    tick(&mut room);
    tick(&mut room);
    assert_eq!(rolled(&ear), ["0 leaps from 1,1 at 0.5 to 2,1 at 0.0"]);
    tick(&mut room);
    assert!(!ear.take().iter().any(|what| what == "item 7 is 1"));
    tick(&mut room);
    assert!(ear.take().iter().any(|what| what == "item 7 is 1"));
}

#[test]
fn the_switch_says_how_fast_rollers_go_and_shows_it_with_running_lights() {
    let dial = standing(item("conf_queue_speed", DIAL, "0"), at(4, 2), 0.0);
    let (mut room, pages) = room(turning(9), vec![roller(ROLLER, 1, 1), dial]);
    let (visit, ear) = owner_at(&mut room, at(1, 1));
    let heard = |ear: &Ear| {
        let of_dial = |what: &String| what.starts_with("item 8 is ") || what.contains("leaps");
        ear.take().into_iter().filter(of_dial).collect::<Vec<_>>()
    };
    // It is what counts, and not what the room says.
    tick(&mut room);
    assert_eq!(
        heard(&ear),
        ["item 8 is 0", "0 leaps from 1,1 at 0.5 to 2,1 at 0.0"]
    );
    for lights in ["item 8 is 1", "item 8 is 2", "item 8 is 0", "item 8 is 1"] {
        tick(&mut room);
        assert_eq!(heard(&ear), [lights]);
    }
    // No light is written down, only what somebody chooses.
    assert_eq!(pages.take_all(), []);
    room.apply(Command::Use(visit, DIAL));
    assert_eq!(heard(&ear), ["item 8 is 3"]);
    let entries = pages.take_all();
    assert!(matches!(&entries[..], [Entry::Changed(record)] if record.state == "3"));
    tick(&mut room);
    assert_eq!(heard(&ear), [""; 0]);
    tick(&mut room);
    assert_eq!(heard(&ear), ["item 8 is 4"]);

    let (guest, _) = enter(&mut room, 2, Rights::None);
    room.apply(Command::Use(guest, DIAL));
    assert_eq!(heard(&ear), [""; 0]);
}

#[test]
fn what_was_rolled_is_written_down_when_the_room_is_taken_away() {
    let crate_on_it = standing(thing("default", CRATE, 1.0, true), at(1, 1), 0.5);
    let (mut room, pages) = room(turning(0), vec![roller(ROLLER, 1, 1), crate_on_it]);
    let _ = enter(&mut room, 1, Rights::Owner);
    tick(&mut room);
    assert_eq!(written_down(&pages), []);
    drop(room);
    assert_eq!(written_down(&pages), [(7, at(2, 1), 0.0)]);
}

/// Hears only of what rolls, as it is told.
#[derive(Clone, Default)]
struct Frames(Arc<Mutex<Vec<String>>>);

impl Client for Frames {
    fn send(&self, packet: &Packet) {
        if packet.header().get() == 3207 {
            let mut hex = String::new();
            for byte in packet.frame() {
                write!(hex, "{byte:02x}").unwrap();
            }
            self.0.lock().unwrap().push(hex);
        }
    }

    fn left(self, _: Departure) {}
}

fn read_thing(line: &str) -> FloorItem {
    let of: Vec<&str> = line.split(',').collect();
    let is = |place: usize| of[place] == "1";
    let mut one = thing(
        of[1],
        ItemId::new(of[0].parse().unwrap()),
        of[8].parse().unwrap(),
        is(10),
    );
    of[13].clone_into(&mut one.state);
    let definition = Arc::make_mut(&mut one.definition);
    (definition.width, definition.length) = (of[6].parse().unwrap(), of[7].parse().unwrap());
    definition.allows_stacking = is(9);
    definition.allows_sitting = is(11);
    definition.allows_lying = is(12);
    FloorItem {
        item: one,
        position: at(of[2].parse().unwrap(), of[3].parse().unwrap()),
        rotation: Direction::from_rotation(of[5].parse().unwrap()),
        z: of[4].parse().unwrap(),
    }
}

/// Has the rollers of a room turn once, and says what everybody was told and where everything ends up.
fn turn(scene: &str) -> String {
    let parts: Vec<&str> = scene.split('|').collect();
    let [rows, free, things, people] = parts[..] else {
        panic!("a scene has four parts: {scene}")
    };
    let settings = Settings {
        furniture: Limits {
            rollers_are_free: free == "1",
            ..Limits::default()
        },
        leave_by_door: false,
        ..turning(-1)
    };
    let things = things.split(';').filter(|thing| !thing.is_empty());
    let things: Vec<FloorItem> = things.map(read_thing).collect();
    let pages = Pages::default();
    let arrangement = Arrangement::new(things.clone(), [], false);
    let layout = Layout::parse(&rows.replace('/', "\r\n"), 0, 0, 2).unwrap();
    let mut room = Room::new(RoomId::new(1), layout, settings, arrangement, pages.clone());

    let hears = Frames::default();
    for person in people.split(';').filter(|person| !person.is_empty()) {
        let of: Vec<u16> = person.split(',').map(|n| n.parse().unwrap()).collect();
        let arrival = arrival(i32::from(of[0]) + 1, u64::from(of[0]) + 1, &hears);
        let visit = arrival.visit;
        room.apply(Command::Enter(Box::new(arrival)));
        room.apply(Command::Order(visit, Order::Leap(true)));
        room.apply(Command::Walk(visit, at(of[1], of[2])));
    }
    if people.is_empty() {
        // Rollers stand still for nobody.
        let nobody = arrival(1, 1, &hears);
        room.apply(Command::Enter(Box::new(nobody)));
    }
    let quiet = |room: &mut Room<Frames>| {
        room.tick(Tick {
            count: 0,
            skipped: 0,
        })
    };
    quiet(&mut room);
    hears.0.lock().unwrap().clear();
    room.apply(Command::SetRollerSpeed(0));
    quiet(&mut room);
    drop(room);

    let told: Vec<String> = hears
        .0
        .lock()
        .unwrap()
        .chunks(people.split(';').count())
        .map(|same| same[0].clone())
        .collect();
    let moved = written_down(&pages);
    let mut end = String::new();
    for thing in &things {
        let id = thing.item.id.get();
        let there = moved.iter().find(|(moved, ..)| *moved == id);
        let (at, z) = there.map_or((thing.position, thing.z), |(_, at, z)| (*at, *z));
        write!(end, "{id},{},{},{};", at.x, at.y, height::text(z)).unwrap();
    }
    format!("{}|{end}", told.join(" "))
}

#[test]
#[ignore = "rollers.txt is made, and is still to be put into tests/golden by hand"]
fn rollers_take_along_what_the_emulator_has_them_take_along() {
    let path = std::env::var("POLARIS_ROLLERS_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/rollers.txt").into()
    });
    let golden = std::fs::read_to_string(path).unwrap();
    let mut wrong = Vec::new();
    let mut turns = 0;
    for line in golden.lines().filter(|line| !line.starts_with('#')) {
        let (scene, right) = line.split_once('\t').unwrap();
        let (right, _people) = right.rsplit_once(' ').unwrap();
        let ours = turn(scene);
        if ours != right {
            wrong.push(format!("{scene}\n  right {right}\n  ours  {ours}"));
        }
        turns += 1;
    }
    assert!(turns > 100);
    assert!(
        wrong.is_empty(),
        "{} of {turns} are wrong, such as\n{}",
        wrong.len(),
        wrong[0]
    );
}
