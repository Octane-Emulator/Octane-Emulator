//! Having people do things, as the clients in the room see it.

use std::sync::{Arc, Mutex};

use polaris_game::Gesture;
use polaris_game::floor::Tile;
use polaris_game::room::packet;
use polaris_game::{
    Answer, Arrival, Command, Direction, Force, Layout, Line, Order, Pace, Question, Room, Rules,
    Settings, Shove, Survey, VisitId, Voice,
};
use polaris_runtime::Room as _;

use super::stage::{Ear, arrival, at, bare, enter, line, room, room_with, settle, tick};

/// A room with somebody in it, standing in the middle of its long side.
fn with_somebody() -> (Room<Ear>, VisitId, Ear) {
    let mut room = room();
    let (visit, ear) = enter(&mut room, 1);
    settle(&mut room, visit, at(3, 1));
    ear.take();
    (room, visit, ear)
}

/// What somebody hears of an order and of the cycle after it.
fn heard_of(room: &mut Room<Ear>, visit: VisitId, order: Order, ear: &Ear) -> Vec<String> {
    room.apply(Command::Order(visit, order));
    tick(room);
    ear.take()
}

#[test]
fn somebody_sits_on_the_floor_until_they_get_up_or_go() {
    let (mut room, visit, ear) = with_somebody();
    let sitting = ["0 at 3,1 facing 2 /sit 0.55 1/"];

    assert_eq!(heard_of(&mut room, visit, Order::Sit, &ear), sitting);
    for _ in 0..3 {
        tick(&mut room);
    }
    assert_eq!(ear.take(), [""; 0], "they stay down");
    assert_eq!(heard_of(&mut room, visit, Order::Sit, &ear), [""; 0]);

    let standing = ["0 at 3,1 facing 2 /"];
    assert_eq!(heard_of(&mut room, visit, Order::Stand, &ear), standing);

    heard_of(&mut room, visit, Order::Sit, &ear);
    room.apply(Command::Walk(visit, at(4, 1)));
    tick(&mut room);
    assert_eq!(ear.take(), ["0 at 3,1 facing 2 /mv 4,1,0.0/"]);
}

/// Sitting down on the way does not keep them there.
#[test]
fn somebody_who_walks_sits_down_when_told_to_stop() {
    let (mut room, visit, ear) = with_somebody();
    room.apply(Command::Walk(visit, at(0, 0)));
    tick(&mut room);
    ear.take();

    heard_of(&mut room, visit, Order::SitDown, &ear);
    for _ in 0..4 {
        tick(&mut room);
    }
    let heard = ear.take().join("; ");
    assert!(!heard.contains("mv"), "{heard}");
}

#[test]
fn whoever_lies_down_faces_along_the_walls_and_needs_the_room_for_it() {
    let (mut room, visit, ear) = with_somebody();
    // Facing the near wall: one square is left in front of them.
    assert_eq!(heard_of(&mut room, visit, Order::LieDown, &ear), [""; 0]);

    room.apply(Command::Look(visit, at(2, 0)));
    tick(&mut room);
    ear.take();
    assert_eq!(
        heard_of(&mut room, visit, Order::LieDown, &ear),
        ["0 at 3,1 facing 6 /lay 0.5/"]
    );
    // Lying down they do not turn, and once they are up again they do.
    room.apply(Command::Look(visit, at(4, 1)));
    heard_of(&mut room, visit, Order::Stand, &ear);
    room.apply(Command::Look(visit, at(4, 1)));
    tick(&mut room);
    assert_eq!(ear.take(), ["0 at 3,1 facing 2 /"]);
}

#[test]
fn whoever_swims_neither_sits_nor_lies_down() {
    let (mut room, visit, ear) = with_somebody();
    for effect in [29, 30, 185] {
        heard_of(&mut room, visit, Order::Wear(effect), &ear);
        assert_eq!(heard_of(&mut room, visit, Order::Sit, &ear), [""; 0]);
    }
    heard_of(&mut room, visit, Order::Wear(0), &ear);
    assert_eq!(heard_of(&mut room, visit, Order::Sit, &ear).len(), 1);
}

#[test]
fn what_people_do_is_told_to_the_room() {
    let (mut room, visit, ear) = with_somebody();
    for (order, told) in [
        (Order::Dance(2), vec!["0 dances 2"]),
        (Order::Act(67), vec!["0 dances 0", "0 does 67"]),
        (Order::Act(67), vec!["0 does 67"]),
        (Order::Wear(4), vec!["0 wears 4"]),
        (Order::PutOnOrOff(136), vec!["0 wears 136"]),
        (Order::PutOnOrOff(136), vec!["0 wears 0"]),
        (Order::Hold(5), vec!["0 holds 5"]),
        (
            Order::Recite(Box::new(line(Voice::Shout, "I am a fish"))),
            vec!["0 shouts I am a fish"],
        ),
    ] {
        assert_eq!(heard_of(&mut room, visit, order, &ear), told);
    }
}

/// One does not dance sitting down.
#[test]
fn sitting_down_ends_a_dance() {
    let (mut room, visit, ear) = with_somebody();
    heard_of(&mut room, visit, Order::Dance(1), &ear);
    assert_eq!(
        heard_of(&mut room, visit, Order::Sit, &ear),
        ["0 dances 0", "0 at 3,1 facing 2 /sit 0.55 1/"]
    );
}

#[test]
fn what_somebody_was_given_to_hold_is_gone_after_a_while() {
    let mut room = room_with(Settings {
        hold_for: Some(2),
        ..Settings::default()
    });
    let (visit, ear) = enter(&mut room, 1);
    heard_of(&mut room, visit, Order::Hold(5), &ear);
    tick(&mut room);
    assert_eq!(ear.take(), [""; 0]);
    tick(&mut room);
    assert_eq!(ear.take(), ["0 holds 0"]);
}

#[test]
fn a_newcomer_is_told_what_everybody_is_doing_and_the_others_what_they_wear() {
    let (mut room, visit, ear) = with_somebody();
    for order in [Order::Wear(4), Order::Hold(5), Order::Dance(3)] {
        room.apply(Command::Order(visit, order));
    }
    ear.take();

    let newcomer = Ear::default();
    room.apply(Command::Enter(Box::new(Arrival {
        effect: 12,
        ..arrival(2, 2, &newcomer)
    })));
    assert_eq!(ear.take().last().unwrap(), "1 wears 12");
    assert_eq!(
        newcomer.take()[4..8],
        ["0 dances 3", "0 holds 5", "0 wears 4", "1 wears 12"]
    );
}

#[test]
fn whoever_goes_fast_takes_two_squares_at_a_time() {
    let (mut room, visit, ear) = with_somebody();
    room.apply(Command::Order(visit, Order::Go(Pace::Fast)));
    room.apply(Command::Walk(visit, at(0, 0)));
    tick(&mut room);
    let heard = ear.take().join("");
    assert!(heard.contains("mv 1,"), "{heard}");
}

#[test]
fn somebody_may_come_in_going_fast() {
    let mut room = room();
    let ear = Ear::default();
    room.apply(Command::Enter(Box::new(Arrival {
        pace: Pace::Fast,
        ..arrival(1, 1, &ear)
    })));
    room.apply(Command::Walk(VisitId::new(1), at(4, 1)));
    ear.take();
    tick(&mut room);
    assert_eq!(ear.take(), ["0 at 0,1 facing 2 /mv 2,1,0.0/"]);
}

#[test]
fn whoever_leaps_is_there_at_once() {
    let layout = Layout::parse("00000\r\n00x50\r\n00000", 0, 1, 2).unwrap();
    let mut room = bare(layout, Settings::default());
    let (visit, ear) = enter(&mut room, 1);
    heard_of(&mut room, visit, Order::Leap(true), &ear);

    // Neither a wall nor a height is in their way.
    room.apply(Command::Walk(visit, at(3, 1)));
    assert_eq!(ear.take(), ["0 leaps from 0,1 at 0.0 to 3,1 at 5.0"]);
    tick(&mut room);
    assert_eq!(ear.take(), ["0 at 3,1 facing 2 /"]);
    room.apply(Command::Walk(visit, at(9, 9)));
    assert_eq!(ear.take(), [""; 0], "there is no such square");

    // Where they have come from is free again, and where they are is not.
    let (other, _) = enter(&mut room, 2);
    settle(&mut room, other, at(1, 0));
    heard_of(&mut room, visit, Order::Leap(false), &ear);
    room.apply(Command::Walk(visit, at(4, 1)));
    assert_eq!(ear.take(), [""; 0], "they walk now");
}

#[test]
fn whoever_has_to_stay_put_does_not_go_where_they_click() {
    let (mut room, visit, ear) = with_somebody();
    heard_of(&mut room, visit, Order::StayPut(true), &ear);
    room.apply(Command::Walk(visit, at(0, 0)));
    room.apply(Command::Order(visit, Order::Leap(true)));
    room.apply(Command::Walk(visit, at(0, 0)));
    tick(&mut room);
    assert_eq!(ear.take(), [""; 0]);

    room.apply(Command::Order(visit, Order::Leap(false)));
    room.apply(Command::Order(visit, Order::StayPut(false)));
    room.apply(Command::Walk(visit, at(0, 0)));
    tick(&mut room);
    assert_eq!(ear.take().len(), 1);
}

#[test]
fn whoever_goes_to_sleep_stops_dancing_and_wakes_like_anybody() {
    let (mut room, visit, ear) = with_somebody();
    heard_of(&mut room, visit, Order::Dance(1), &ear);
    assert_eq!(
        heard_of(&mut room, visit, Order::Sleep, &ear),
        ["0 dances 0", "0 sleeps"]
    );
    room.apply(Command::SayNothing(visit));
    assert_eq!(ear.take(), ["0 wakes", "0 stops typing"]);
}

/// The door is four squares away, and they are asked to go there.
#[test]
fn whoever_is_shown_the_door_walks_out_of_it() {
    let (mut room, visit, ear) = with_somebody();
    room.apply(Command::Order(visit, Order::GetOut));
    // Too late to go somewhere else.
    room.apply(Command::Walk(visit, at(4, 2)));
    for _ in 0..4 {
        tick(&mut room);
    }
    let heard = ear.take();
    assert!(heard.contains(&"left: Door".to_owned()), "{heard:?}");
}

#[test]
fn whoever_does_not_get_to_the_door_in_time_is_put_out() {
    let layout = Layout::parse("0000000000", 0, 0, 2).unwrap();
    let mut room = bare(layout, Settings::default());
    let (visit, ear) = enter(&mut room, 1);
    room.apply(Command::Walk(visit, at(9, 0)));
    for _ in 0..12 {
        tick(&mut room);
    }
    ear.take();

    room.apply(Command::Order(visit, Order::GetOut));
    for _ in 0..4 {
        tick(&mut room);
    }
    // Being told once more gives them no more time.
    room.apply(Command::Order(visit, Order::GetOut));
    assert!(!ear.take().iter().any(|what| what.starts_with("left")));
    tick(&mut room);
    assert_eq!(ear.take()[..], ["hotel view", "left: Kicked"]);
}

#[test]
fn whoever_has_no_way_to_the_door_is_put_out_at_once() {
    // Beside the door there is nothing to walk to it.
    let (mut room, visit, ear) = with_somebody();
    room.apply(Command::Walk(visit, at(1, 1)));
    for _ in 0..4 {
        tick(&mut room);
    }
    ear.take();
    room.apply(Command::Order(visit, Order::GetOut));
    assert_eq!(ear.take()[..], ["hotel view", "left: Kicked"]);

    let mut public = room_with(Settings {
        is_public: true,
        ..Settings::default()
    });
    let (visit, ear) = enter(&mut public, 1);
    settle(&mut public, visit, at(4, 1));
    ear.take();
    public.apply(Command::Order(visit, Order::GetOut));
    assert_eq!(ear.take()[..], ["hotel view", "left: Kicked"]);
}

/// A row of seven with the door at the left, somebody at 2 facing right, and somebody else.
fn face_to_face(other: u16) -> (Room<Ear>, VisitId, VisitId, Ear) {
    let layout = Layout::parse("0000000", 0, 0, 2).unwrap();
    let mut room = bare(layout, Settings::default());
    let (whom, _) = enter(&mut room, 2);
    settle(&mut room, whom, at(other, 0));
    let (by, ear) = enter(&mut room, 1);
    settle(&mut room, by, at(2, 0));
    ear.take();
    (room, by, whom, ear)
}

fn shove(room: &mut Room<Ear>, by: VisitId, whom: VisitId, force: Force) {
    let shove = Shove {
        force,
        line: line(Voice::Talk, "* does it *"),
        out_of_reach: "too far".to_owned(),
        at_the_door: "not there".to_owned(),
    };
    room.apply(Command::Shove(by, whom, Box::new(shove)));
}

#[test]
fn one_pushes_whoever_stands_right_in_front() {
    let (mut room, by, whom, ear) = face_to_face(3);
    shove(&mut room, by, whom, Force::Push);
    assert_eq!(ear.take(), ["1 says * does it *"]);
    tick(&mut room);
    assert_eq!(ear.take(), ["0 at 3,0 facing 2 /mv 4,0,0.0/"]);

    for _ in 0..2 {
        tick(&mut room);
    }
    ear.take();
    shove(&mut room, by, whom, Force::Push);
    assert_eq!(ear.take(), ["1 whispers too far"]);
}

#[test]
fn one_pulls_whoever_is_close_and_with_a_rope_anybody() {
    let (mut room, by, whom, ear) = face_to_face(4);
    shove(&mut room, by, whom, Force::Pull);
    tick(&mut room);
    assert_eq!(
        ear.take(),
        ["1 says * does it *", "0 at 4,0 facing 6 /mv 3,0,0.0/"]
    );

    let (mut room, by, whom, ear) = face_to_face(6);
    shove(&mut room, by, whom, Force::Pull);
    assert_eq!(ear.take(), ["1 whispers too far"]);
    shove(&mut room, by, whom, Force::PullFromAfar);
    assert_eq!(ear.take(), ["1 says * does it *"]);
}

#[test]
fn nobody_is_pushed_out_of_the_door_or_through_a_wall() {
    let (mut room, by, whom, ear) = face_to_face(3);
    // Somebody at the first square faces the door.
    settle(&mut room, by, at(1, 0));
    room.apply(Command::Look(by, at(0, 0)));
    tick(&mut room);
    ear.take();
    shove(&mut room, by, whom, Force::PullFromAfar);
    assert_eq!(ear.take(), ["1 whispers not there"]);

    let (mut room, by, whom, ear) = face_to_face(6);
    settle(&mut room, by, at(5, 0));
    ear.take();
    shove(&mut room, by, whom, Force::Push);
    assert_eq!(ear.take(), [""; 0], "there is nothing behind them");
}

#[test]
fn a_question_about_a_square_is_answered_to_whoever_asks() {
    let (mut room, visit, ear) = with_somebody();
    let answers: Arc<Mutex<Vec<Survey>>> = Arc::default();
    let mut ask = |square| {
        let answers = Arc::clone(&answers);
        let question = Question::new(square, move |survey| {
            answers.lock().unwrap().push(survey.clone());
            match survey.tile {
                Some(_) => Answer::Packets(vec![packet::hotel_view()]),
                None => Answer::Notice("nowhere".to_owned()),
            }
        });
        room.apply(Command::Survey(visit, question));
    };
    ask(None);
    ask(Some(at(0, 2)));
    ask(Some(at(9, 9)));

    assert_eq!(
        ear.take(),
        ["hotel view", "hotel view", "0 whispers nowhere"]
    );
    let answers = std::mem::take(&mut *answers.lock().unwrap());
    let squares: Vec<_> = answers
        .iter()
        .map(|survey| survey.tile.map(Tile::position))
        .collect();
    assert_eq!(squares, [Some(at(3, 1)), Some(at(0, 2)), None]);
    assert_eq!(answers[0].body, Direction::East);
    assert_eq!(answers[0].sitting, None);
}

#[test]
fn a_room_may_stop_letting_people_walk_diagonally() {
    let mut room = room_with(Settings {
        walking: Rules::default(),
        ..Settings::default()
    });
    let (visit, ear) = enter(&mut room, 1);
    room.apply(Command::AllowDiagonals(false));
    room.apply(Command::Walk(visit, at(1, 2)));
    tick(&mut room);
    let heard = ear.take().join("");
    assert!(
        heard.contains("mv 1,1") || heard.contains("mv 0,2"),
        "{heard}"
    );

    room.apply(Command::AllowDiagonals(true));
    settle(&mut room, visit, at(1, 1));
    settle(&mut room, visit, at(2, 1));
    ear.take();
    room.apply(Command::Walk(visit, at(3, 2)));
    tick(&mut room);
    let heard = ear.take().join("");
    assert!(heard.contains("mv 3,2"), "{heard}");
}

/// Whoever is dancing is not asleep, and nobody dances forever.
#[test]
fn whoever_dances_does_not_fall_asleep() {
    let mut room = room_with(Settings {
        idling: Some(polaris_game::IdleRules {
            sleep_after: 2,
            leave_after: 100,
        }),
        ..Settings::default()
    });
    let (visit, ear) = enter(&mut room, 1);
    heard_of(&mut room, visit, Order::Dance(1), &ear);
    for _ in 0..5 {
        tick(&mut room);
    }
    assert_eq!(ear.take(), [""; 0]);
    assert_eq!(
        heard_of(&mut room, visit, Order::Dance(0), &ear),
        ["0 dances 0", "0 sleeps"]
    );
}

/// An order for a visit that is over is for nobody.
#[test]
fn nobody_is_made_to_do_anything_once_they_are_gone() {
    let (mut room, visit, _) = with_somebody();
    let (_, ear) = enter(&mut room, 2);
    room.apply(Command::Leave(visit));
    ear.take();
    for order in [Order::Sit, Order::Dance(1), Order::GetOut] {
        room.apply(Command::Order(visit, order));
    }
    let line = Line {
        bubble: 3,
        ..line(Voice::Talk, "boo")
    };
    room.apply(Command::Order(visit, Order::Recite(Box::new(line))));
    assert_eq!(ear.take(), [""; 0]);
}

#[test]
fn a_button_has_somebody_stop_and_settle() {
    let (mut room, visit, ear) = with_somebody();
    let walks = |room: &mut Room<Ear>| {
        room.apply(Command::Walk(visit, at(0, 0)));
        tick(room);
        ear.take();
    };
    walks(&mut room);
    room.apply(Command::Gesture(visit, Gesture::Settle(true)));
    tick(&mut room);
    assert!(ear.take().join("; ").contains("/sit"));
    walks(&mut room);
    room.apply(Command::Gesture(visit, Gesture::Settle(false)));
    for _ in 0..4 {
        tick(&mut room);
    }
    let heard = ear.take().join("; ");
    assert!(!heard.contains("mv") && !heard.contains("sit"), "{heard}");
}
