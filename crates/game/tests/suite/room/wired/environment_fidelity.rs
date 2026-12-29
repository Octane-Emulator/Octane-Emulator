//! What clients are told of the achievements people can get further with in a room, held to the emulator byte for byte.
//!
//! `tests/golden/wired_environment.txt` has rooms at random. A `>` says whether the hotel lets wired get people further, how
//! much of that somebody can have, and with what; `gives` is a box in the room that gets people one step further with an
//! achievement, `names` an extra with some, and `<` the packet. The emulator has the boxes in no order.

use std::sync::{Arc, Mutex};

use polaris_game::furniture::wired::{Deed, Extra, Progress, Setup, UserSource};
use polaris_game::{
    Arrangement, Census, Client, Command, Departure, ItemId, Layout, Room, Settings, WiredRules,
};
use polaris_protocol::{Packet, PacketReader};
use polaris_runtime::{Room as _, RoomId};

use super::super::stage::{MODEL, Pages, arrival};
use super::{at, effect, piece};

const GOLDEN: &str = include_str!("../../../golden/wired_environment.txt");

/// Somebody who only keeps this packet, as it is sent.
#[derive(Debug, Clone, Default)]
struct Wire(Arc<Mutex<Vec<Vec<u8>>>>);

impl Client for Wire {
    fn send(&self, packet: &Packet) {
        if packet.header().get() == 347 {
            self.0.lock().unwrap().push(packet.frame().to_vec());
        }
    }

    fn left(self, _: Departure) {}
}

/// A packet with its achievements in order.
fn in_order(frame: &[u8]) -> (Vec<u8>, Vec<String>, Vec<u8>) {
    let mut body = PacketReader::new(&frame[7..]);
    let count = body.read_i32().unwrap();
    let names = (0..count).map(|_| body.read_string().unwrap().into_owned());
    let mut names: Vec<String> = names.collect();
    let length: usize = names.iter().map(|name| 2 + name.len()).sum();
    names.sort_unstable();
    (frame[..7].to_vec(), names, frame[11 + length..].to_vec())
}

/// What somebody who comes into a room with these boxes is told.
fn told(allowed: &str, boxes: &[Setup]) -> Vec<u8> {
    let rules = WiredRules {
        achievements: Arc::new(
            allowed
                .split([',', ';', ' '])
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
                .collect(),
        ),
        ..WiredRules::default()
    };
    let setups = (10..).map(ItemId::new).zip(boxes.iter().cloned());
    let setups: Vec<(ItemId, Setup)> = setups.collect();
    let floor = setups.iter().map(|(id, setup)| {
        let mut lies = piece(id.get(), "wf_act_show_message", 1, at(3, 1), 0.0);
        let mut definition = (*lies.item.definition).clone();
        definition.kind.nature = polaris_game::furniture::Nature::Wired(Some(setup.kind()));
        lies.item.definition = Arc::new(definition);
        lies
    });
    let settings = Settings {
        wired: rules,
        ..Settings::default()
    };
    let room = Room::new(
        RoomId::new(1),
        Layout::parse(MODEL, 0, 1, 2).unwrap(),
        settings,
        Arrangement::new(floor, [], false),
        Pages::default(),
    );
    let mut room = room.with_wired(setups, Arc::new(Census::default()));
    let wire = Wire::default();
    room.apply(Command::Enter(Box::new(arrival(1, 1, &wire))));
    let sent = std::mem::take(&mut *wire.0.lock().unwrap());
    assert_eq!(sent.len(), 1);
    sent.into_iter().flatten().collect()
}

#[test]
fn clients_know_as_the_emulator_has_it_what_people_can_get_further_with() {
    let (mut allowed, mut boxes, mut rooms) = ("", Vec::new(), 0);
    for line in GOLDEN.lines().filter(|line| !line.starts_with('#')) {
        let (word, rest) = line.split_once(' ').unwrap();
        match word {
            ">" => {
                boxes.clear();
                let words: Vec<&str> = rest.splitn(3, ' ').collect();
                let is_on = words[0] == "1" && words[1].parse::<i32>().unwrap() > 0;
                allowed = if is_on { words[2] } else { "" };
            }
            "gives" => boxes.push(effect(Deed::Progress(Box::new(Progress::Achieve {
                name: rest.to_owned(),
                users: UserSource::Trigger,
            })))),
            "names" => boxes.push(Setup::Extra(Extra::Achievements(Progress::listed(
                rest.split("\\t"),
            )))),
            "<" => {
                let theirs = (0..rest.len())
                    .step_by(2)
                    .map(|at| u8::from_str_radix(&rest[at..at + 2], 16));
                let theirs: Vec<u8> = theirs.map(Result::unwrap).collect();
                assert_eq!(
                    in_order(&told(allowed, &boxes)),
                    in_order(&theirs),
                    "{line}"
                );
                rooms += 1;
            }
            _ => panic!("what is this: {line}"),
        }
    }
    assert_eq!(rooms, 60);
}
