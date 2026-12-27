//! Tents, and furniture that has something to say.

use std::sync::Arc;

use polaris_game::furniture::FloorItem;
use polaris_game::{
    Arrangement, Command, Direction, Echoes, Item, ItemId, Line, Position, Rights, Room, Settings,
    Talker, VisitId, Voice, room,
};
use polaris_runtime::Room as _;

use super::building::{enter, item};
use super::stage::{Ear, Pages, at, furnished, line, settle, tick};

const THING: ItemId = ItemId::new(5);

/// A room with these, where the parrot says one thing.
fn with(items: Vec<(Item, Position)>, talker: Talker) -> (Room<Ear>, Pages) {
    let floor = items.into_iter().map(|(item, position)| FloorItem {
        item,
        position,
        rotation: Direction::East,
        z: 0.0,
    });
    let echoes = Echoes {
        tent: "Tent".to_owned(),
        heard_within: 1,
        talkers: [("parrot".to_owned(), talker)].into(),
    };
    let settings = Settings {
        gear: Arc::new(room::Gear {
            echoes,
            ..room::Gear::default()
        }),
        ..Settings::default()
    };
    furnished(settings, Arrangement::new(floor, [], false))
}

fn squawk() -> Talker {
    Talker {
        lines: vec!["Squawk!".to_owned()],
        bubble: 28,
        gives_way: false,
    }
}

/// Three squares deep and one wide, but it lies on its side.
fn tent() -> Item {
    let mut tent = item("tent", THING, "0");
    let definition = Arc::make_mut(&mut tent.definition);
    (definition.width, definition.length) = (1, 3);
    definition.allows_walking = true;
    tent
}

fn parrot(id: i32) -> Item {
    let mut parrot = item("talking_furni", ItemId::new(id), "0");
    let definition = Arc::make_mut(&mut parrot.definition);
    "parrot".clone_into(&mut definition.name);
    definition.states = 2;
    parrot
}

fn say(room: &mut Room<Ear>, visit: VisitId, voice: Voice, stirs: Option<i32>) {
    let line = Line {
        stirs,
        ..line(voice, "hi")
    };
    room.apply(Command::Say(visit, Box::new(line)));
}

/// What somebody has heard others say.
fn heard(ear: &Ear) -> Vec<String> {
    let mut heard = ear.take();
    heard.retain(|what| {
        !what.contains("typing") && !what.contains("heights") && !what.contains(" at ")
    });
    heard
}

#[test]
fn what_is_said_in_a_tent_stays_there() {
    let (mut room, _) = with(vec![(tent(), at(2, 1))], squawk());
    let (inside, ear) = enter(&mut room, 1, Rights::None);
    let (beside, close) = enter(&mut room, 2, Rights::None);
    let (outside, far) = enter(&mut room, 3, Rights::Owner);
    settle(&mut room, inside, at(4, 1));
    settle(&mut room, beside, at(3, 1));
    settle(&mut room, outside, at(3, 2));
    for ear in [&ear, &close, &far] {
        ear.take();
    }
    for (voice, said) in [(Voice::Talk, "0 says hi"), (Voice::Shout, "0 shouts hi")] {
        say(&mut room, inside, voice, None);
        assert_eq!(heard(&ear), [said]);
        assert_eq!(heard(&close), [said]);
        assert_eq!(heard(&far), [""; 0]);
    }
    // They are heard inside, and whispers go as far as ever.
    say(&mut room, outside, Voice::Talk, None);
    assert_eq!(heard(&ear), ["2 says hi"]);
    say(&mut room, inside, Voice::Whisper(3), None);
    assert!(heard(&far).contains(&"0 whispers hi".to_owned()));
}

#[test]
fn whoever_may_reads_what_is_said_in_a_tent() {
    let (mut room, _) = with(vec![(tent(), at(2, 1))], squawk());
    let (inside, _) = enter(&mut room, 1, Rights::None);
    let (staff, ear) = enter(&mut room, 2, Rights::None);
    settle(&mut room, inside, at(4, 1));
    let ears = polaris_game::Ears {
        hears_tents: true,
        ..polaris_game::Ears::default()
    };
    room.apply(Command::Hear(staff, Box::new(ears)));
    ear.take();
    say(&mut room, inside, Voice::Shout, None);
    assert_eq!(heard(&ear), ["0 whispers [Tent] hi"]);
    settle(&mut room, staff, at(3, 1));
    ear.take();
    say(&mut room, inside, Voice::Shout, None);
    assert_eq!(heard(&ear), ["0 shouts hi"]);
}

#[test]
fn a_parrot_answers_whoever_is_near_it_and_is_silent_again() {
    let (mut room, _) = with(vec![(parrot(5), at(3, 1))], squawk());
    let (visit, ear) = enter(&mut room, 1, Rights::None);
    say(&mut room, visit, Voice::Talk, Some(0));
    assert_eq!(heard(&ear).len(), 1, "it is too far away");
    settle(&mut room, visit, at(2, 1));
    ear.take();
    for (voice, stirs) in [(Voice::Talk, None), (Voice::Whisper(1), Some(0))] {
        say(&mut room, visit, voice, stirs);
        assert_eq!(heard(&ear).len(), 1);
    }
    say(&mut room, visit, Voice::Shout, Some(0));
    assert_eq!(
        heard(&ear),
        ["0 shouts hi", "0 says Squawk!", "item 5 is 1"]
    );
    // It does not say more than one thing at a time.
    say(&mut room, visit, Voice::Shout, Some(0));
    assert_eq!(heard(&ear), ["0 shouts hi"]);
    for _ in 0..3 {
        tick(&mut room);
    }
    assert_eq!(heard(&ear), [""; 0]);
    tick(&mut room);
    assert_eq!(heard(&ear), ["item 5 is 0"]);
}

#[test]
fn only_one_of_two_parrots_answers() {
    let parrots = vec![(parrot(5), at(3, 1)), (parrot(6), at(1, 1))];
    let (mut room, _) = with(parrots, squawk());
    let (visit, ear) = enter(&mut room, 1, Rights::None);
    settle(&mut room, visit, at(2, 1));
    ear.take();
    say(&mut room, visit, Voice::Talk, Some(0));
    let answers = |heard: Vec<String>| heard.iter().filter(|h| h.contains("Squawk")).count();
    assert_eq!(answers(heard(&ear)), 1);
    // The other has not said anything yet.
    say(&mut room, visit, Voice::Talk, Some(0));
    assert_eq!(answers(heard(&ear)), 1);
    say(&mut room, visit, Voice::Talk, Some(0));
    assert_eq!(answers(heard(&ear)), 0);
}

#[test]
fn a_parrot_that_is_taken_away_while_it_talks_is_silent() {
    let (mut room, pages) = with(vec![(parrot(5), at(3, 1))], squawk());
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    settle(&mut room, visit, at(2, 1));
    say(&mut room, visit, Voice::Talk, Some(0));
    assert!(heard(&ear).contains(&"item 5 is 1".to_owned()));
    pages.take_all();
    room.apply(Command::PickUp(visit, THING));
    let entries = pages.take_all();
    let [polaris_game::Entry::PickedUp(_, taken)] = entries.as_slice() else {
        panic!("{entries:?}")
    };
    assert_eq!(taken.state, "0");
}
