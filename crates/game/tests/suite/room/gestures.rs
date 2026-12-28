//! What people do for the others to see.

use std::collections::BTreeSet;
use std::sync::Arc;

use polaris_game::furniture::{FloorItem, ItemId};
use polaris_game::room::packet::{self, Unworthy};
use polaris_game::{
    Arrangement, Client as _, Command, Direction, Entry, Gear, Gesture, Rights, Room, Settings,
    Stage, VisitId,
};
use polaris_runtime::Room as _;

use super::building::{enter, item};
use super::stage::{Ear, Pages, at, furnished, settle, tick};

const THING: ItemId = ItemId::new(5);

fn room(kind: &str, state: &str, podium: Option<Stage>) -> (Room<Ear>, Pages) {
    let thing = FloorItem {
        item: item(kind, THING, state),
        position: at(2, 1),
        rotation: Direction::North,
        z: 0.0,
    };
    let settings = Settings {
        gear: Arc::new(Gear {
            stage: podium,
            ..Gear::default()
        }),
        ..Settings::default()
    };
    furnished(settings, Arrangement::new([thing], [], false))
}

fn states(pages: &Pages) -> Vec<String> {
    let states = pages
        .take_all()
        .into_iter()
        .filter_map(|entry| match entry {
            Entry::Changed(record) => Some(record.state),
            _ => None,
        });
    states.collect()
}

fn sign(room: &mut Room<Ear>, visit: VisitId, sign: u8) {
    room.apply(Command::Gesture(visit, Gesture::Sign(sign)));
}

#[test]
fn everybody_votes_once_with_a_sign_until_the_vote_is_opened_again() {
    let (mut room, pages) = room("vote_counter", "0,7", None);
    let (one, _) = enter(&mut room, 1, Rights::Given);
    settle(&mut room, one, at(0, 0));
    let (two, _) = enter(&mut room, 2, Rights::None);
    pages.take_all();

    sign(&mut room, one, 11);
    assert_eq!(states(&pages), [""; 0], "it is no number");
    sign(&mut room, one, 10);
    sign(&mut room, one, 9);
    sign(&mut room, two, 1);
    assert_eq!(states(&pages), ["0,17", "0,18"]);

    room.apply(Command::Use(one, THING));
    sign(&mut room, one, 3);
    assert_eq!(states(&pages), ["1,18"]);
    room.apply(Command::Use(one, THING));
    sign(&mut room, one, 3);
    assert_eq!(states(&pages), ["0,0", "0,3"]);
}

#[test]
fn a_sign_is_seen_at_the_next_cycle_and_no_later() {
    let (mut room, _) = room("default", "0", None);
    let (one, ear) = enter(&mut room, 1, Rights::None);
    settle(&mut room, one, at(0, 0));
    ear.take();
    sign(&mut room, one, 4);
    assert_eq!(ear.take(), [""; 0]);
    tick(&mut room);
    let heard = ear.take();
    assert!(heard.len() == 1 && heard[0].contains("sign 4"), "{heard:?}");
    tick(&mut room);
    assert_eq!(ear.take(), [""; 0]);
}

#[test]
fn on_a_stage_somebody_is_respected_before_an_audience() {
    let stage = Stage {
        names: BTreeSet::from(["tile_walkmagic".to_owned()]),
        audience: 3,
    };
    let (mut room, pages) = room("tile_walkmagic", "0", Some(stage));
    let (one, ear) = enter(&mut room, 1, Rights::None);
    settle(&mut room, one, at(0, 0));
    let (two, _) = enter(&mut room, 2, Rights::None);
    let says = |why| {
        let ear = Ear::default();
        ear.send(&packet::unworthy(why).unwrap());
        ear.take()
    };
    ear.take();

    room.apply(Command::WantToRespect(one, 2));
    assert_eq!(ear.take(), says(Unworthy::NotOnStage));
    settle(&mut room, two, at(2, 1));
    ear.take();
    room.apply(Command::WantToRespect(one, 2));
    assert_eq!(ear.take(), says(Unworthy::NoAudience));

    enter(&mut room, 3, Rights::None);
    pages.take_all();
    room.apply(Command::WantToRespect(one, 2));
    room.apply(Command::WantToRespect(one, 9));
    assert!(
        matches!(pages.take_all()[..], [Entry::Respects(by, whom)] if (by, whom) == (one, two))
    );
}
