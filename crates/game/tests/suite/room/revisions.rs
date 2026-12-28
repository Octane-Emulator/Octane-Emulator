//! What changes for the people in a room once its owner has set it otherwise.

use polaris_game::room::Revision;
use polaris_game::{
    Command, Departure, IdleRules, Layout, Rights, Room, Rules, Settings, Voice, WiredPass,
};
use polaris_runtime::Room as _;

use super::stage::{Ear, arrival, at, bare, enter, line, room_with, settle, tick};

/// As a room is without anything having been set.
pub(super) fn revision() -> Revision {
    let settings = Settings::default();
    Revision {
        owner: settings.owner,
        name: String::new(),
        allows_walkthrough: settings.walking.allow_walkthrough,
        allows_underpass: false,
        leave_by_door: settings.leave_by_door,
        idling: settings.idling,
        hearing_distance: settings.chat.distance,
        welcomes_pets: true,
        silences_pets: false,
    }
}

fn revise(room: &mut Room<Ear>, revision: Revision) {
    room.apply(Command::Revise(Box::new(revision)));
}

#[test]
fn people_walk_through_each_other_from_then_on() {
    let settings = Settings {
        walking: Rules {
            allow_walkthrough: false,
            ..Rules::default()
        },
        ..Settings::default()
    };
    let mut room = bare(Layout::parse("0000000000", 0, 0, 2).unwrap(), settings);
    let (first, _) = enter(&mut room, 1);
    settle(&mut room, first, at(6, 0));
    let (second, ear) = enter(&mut room, 2);
    ear.take();
    room.apply(Command::Walk(second, at(8, 0)));
    tick(&mut room);
    assert_eq!(ear.take(), [""; 0], "somebody is in the way");

    revise(
        &mut room,
        Revision {
            allows_walkthrough: true,
            ..revision()
        },
    );
    room.apply(Command::Walk(second, at(8, 0)));
    tick(&mut room);
    assert_eq!(ear.take(), ["1 at 0,0 facing 2 /mv 1,0,0.0/"]);
}

#[test]
fn people_are_heard_as_far_as_it_says_now() {
    let mut room = bare(
        Layout::parse("0000000000", 0, 0, 2).unwrap(),
        Settings::default(),
    );
    let (far, far_ear) = enter(&mut room, 1);
    settle(&mut room, far, at(5, 0));
    let (speaker, _) = enter(&mut room, 2);
    far_ear.take();
    let says = |room: &mut Room<Ear>| {
        room.apply(Command::Say(speaker, Box::new(line(Voice::Talk, "hi"))));
        far_ear.take()
    };
    assert_eq!(says(&mut room), ["1 stops typing", "1 says hi"]);
    let revised = Revision {
        hearing_distance: 3,
        ..revision()
    };
    revise(&mut room, revised);
    assert_eq!(says(&mut room), ["1 stops typing"]);
}

#[test]
fn people_may_do_nothing_for_as_long_as_it_says_now() {
    let mut room = room_with(Settings::default());
    let (_, ear) = enter(&mut room, 1);
    ear.take();
    let rules = IdleRules {
        sleep_after: 1,
        leave_after: 4,
    };
    let revised = Revision {
        idling: Some(rules),
        ..revision()
    };
    revise(&mut room, revised);
    for _ in 0..4 {
        tick(&mut room);
    }
    assert_eq!(
        ear.take(),
        [
            "0 sleeps",
            "hotel view",
            &format!("left: {:?}", Departure::Idle)
        ]
    );
}

#[test]
fn the_door_keeps_people_in_from_then_on() {
    let mut room = room_with(Settings::default());
    let mut host = arrival(1, 1, &Ear::default());
    host.rights = Rights::Owner;
    room.apply(Command::Enter(Box::new(host)));
    let (visit, ear) = enter(&mut room, 2);
    settle(&mut room, visit, at(1, 1));
    let revised = Revision {
        leave_by_door: false,
        ..revision()
    };
    revise(&mut room, revised);
    settle(&mut room, visit, at(0, 1));
    tick(&mut room);
    assert!(!ear.take().contains(&"hotel view".to_owned()));
}

#[test]
fn everybody_sees_that_somebody_has_other_rights() {
    let mut room = room_with(Settings::default());
    let (visit, ear) = enter(&mut room, 1);
    settle(&mut room, visit, at(1, 1));
    ear.take();
    room.apply(Command::Entitle(visit, Rights::Given, WiredPass::default()));
    tick(&mut room);
    let told = ear.take();
    assert!(
        told.iter().any(|line| line.contains("flatctrl 1")),
        "{told:?}"
    );
}
