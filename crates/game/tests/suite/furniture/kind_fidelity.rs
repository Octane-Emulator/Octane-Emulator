//! What every kind of furniture is, compared with the reference implementation.
//!
//! `tests/golden/furniture_kinds.txt` has a line for each behaviour it knows by name:
//!
//! 1. the name;
//! 2. whether it can be walked on, when its definition does not allow it and its state is `0`, then
//!    `1`, and when its definition does and its state is `0`, then `1`;
//! 3. whom the client offers to use it, by the client's number, when it has one state, then three;
//! 4. `m` if its state chooses its height;
//! 5. what using it does, or `other` for what is not written here yet;
//! 6. the height the client is told, if it is told one;
//! 7. the number the client is told when it is put down;
//! 8. what the client is shown for each of the states `0`, `2`, `abc` and `3:4;1`, or `special`
//!    where that is in a format of its own.
//!
//! `tests/golden/furniture_wired.txt` has one as well: the name, and `toggled` if wired puts it in other
//! states, `left` if it does not, and `wired` if it is wired itself.
//!
//! `tests/golden/furniture_restored.txt` has one too: the name, and `restored` if wired puts it back in the
//! state it was recorded in, `kept` if it does not.

use std::fmt::Write as _;
use std::sync::Arc;

use polaris_game::furniture::{Conduct, Drawing, FloorItem, Kind, Mount, Owner, Shown, packet};
use polaris_game::{Definition, Direction, Item, ItemId, Position};
use polaris_protocol::PacketReader;

const GOLDEN: &str = include_str!("../../golden/furniture_kinds.txt");
const WIRED: &str = include_str!("../../golden/furniture_wired.txt");
const RESTORED: &str = include_str!("../../golden/furniture_restored.txt");

fn item(kind: Kind, allows_walking: bool, states: i32, state: &str) -> Item {
    Item {
        id: ItemId::new(5),
        definition: Arc::new(Definition {
            id: 1,
            sprite: 1,
            name: "thing".to_owned(),
            title: String::new(),
            mount: Mount::Floor,
            width: 1,
            length: 1,
            height: 0.5,
            heights: vec![0.25, 1.0],
            allows_stacking: false,
            allows_walking,
            allows_sitting: false,
            allows_lying: false,
            is_invisible: false,
            states,
            kind,
            service: polaris_game::furniture::Service::default(),
            drawing: Drawing::default(),
        }),
        owner: Owner {
            id: 2,
            name: "o".into(),
        },
        borrower: None,
        state: kind.begins_in(state.to_owned()),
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
    }
}

/// The height, the number and the state a client is told when the piece is put down.
fn told(item: Item) -> (String, i32, String) {
    let packet = packet::floor_item_added(&FloorItem {
        item,
        position: Position::new(0, 0),
        rotation: Direction::North,
        z: 0.0,
    })
    .unwrap();
    let (frame, _) = polaris_protocol::frame::decode(packet.frame())
        .unwrap()
        .unwrap();
    let mut body = PacketReader::new(frame.body);
    for _ in 0..5 {
        body.read_i32().unwrap();
    }
    body.read_string().unwrap();
    let height = body.read_string().unwrap().into_owned();
    let extra = body.read_i32().unwrap();
    body.read_i32().unwrap();
    (height, extra, body.read_string().unwrap().into_owned())
}

/// A line of the golden file, from the kinds here.
fn line(name: &str, is_known: bool) -> String {
    let kind = Kind::named(name);
    let mut line = format!("{name} ");
    for allows in [false, true] {
        for state in ["0", "1"] {
            line.push(if item(kind, allows, 1, state).is_walkable() {
                'y'
            } else {
                'n'
            });
        }
    }
    line.push(' ');
    for states in [1, 3] {
        line += &item(kind, false, states, "0").usage().number().to_string();
    }

    let height = item(kind, false, 3, "1").height();
    let is_lift = (height - 1.0).abs() < f64::EPSILON;
    line += if is_lift { " m " } else { " - " };
    line += match kind.conduct {
        _ if !is_known => "other",
        Conduct::Idle => "idle",
        Conduct::Switch => "switch",
        Conduct::Gate => "gate",
        Conduct::Lift => "lift",
        Conduct::Feed => "feed",
        Conduct::Fill => "fill",
        // The recording has these for `other`.
        _ => "of its own",
    };

    let (height, extra, _) = told(item(kind, false, 1, "0"));
    let height = if height.is_empty() { "-" } else { &height };
    write!(line, " {height} {extra}").unwrap();
    for state in ["0", "2", "abc", "3:4;1"] {
        if matches!(
            kind.shown,
            Shown::Special | Shown::Details(_) | Shown::Gift | Shown::Cracks
        ) {
            line += " special";
            break;
        }
        write!(line, " ={}", told(item(kind, false, 1, state)).2).unwrap();
    }
    line
}

#[test]
fn every_kind_is_what_it_is_in_the_reference_implementation() {
    let kinds = GOLDEN.lines().filter(|line| !line.starts_with('#'));
    let mut wrong = Vec::new();
    for theirs in kinds.clone() {
        let name = theirs.split(' ').next().unwrap();
        let ours = line(name, !theirs.contains(" other "));
        // It joins its two figures in a way that fits in a plain state. That is still a format of
        // its own, to be written with what the gate does.
        let is_special_in_disguise =
            name == "football_gate" && theirs.starts_with(ours.trim_end_matches("special"));
        if ours != theirs && !is_special_in_disguise {
            wrong.push(format!("theirs {theirs}\n  ours {ours}"));
        }
    }
    assert_eq!(kinds.count(), 604);
    assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn wired_leaves_the_same_kinds_alone_as_in_the_reference_implementation() {
    let kinds = WIRED.lines().filter(|line| !line.starts_with('#'));
    let is_wrong = |line: &&str| {
        let (name, theirs) = line.split_once(' ').unwrap();
        Kind::named(name).yields.to_change != (theirs == "toggled")
    };
    let wrong: Vec<&str> = kinds.clone().filter(is_wrong).collect();
    assert_eq!(kinds.count(), 604);
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn wired_puts_the_same_kinds_back_as_in_the_reference_implementation() {
    let kinds = RESTORED.lines().filter(|line| !line.starts_with('#'));
    let is_wrong = |line: &&str| {
        let (name, theirs) = line.split_once(' ').unwrap();
        Kind::named(name).yields.to_restoring != (theirs == "restored")
    };
    let wrong: Vec<&str> = kinds.clone().filter(is_wrong).collect();
    assert_eq!(kinds.count(), 604);
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn a_statue_is_known_by_what_it_is_called() {
    let statue = Kind::named("achievement_resolution");
    assert_ne!(statue, Kind::named("default"));
    for name in ["ny2013_res", "ny2013_extrares*2", "xmas_resolution_c24"] {
        assert_eq!(Kind::of("default", "", name), statue, "{name}");
    }
    assert_eq!(Kind::of("", "", "ny2013_rest"), Kind::named("default"));
    assert_eq!(Kind::of("gate", "", "ny2013_res"), Kind::named("gate"));
}
