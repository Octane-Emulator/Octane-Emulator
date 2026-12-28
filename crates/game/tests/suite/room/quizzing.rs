//! What a whole room says yes or no to.

use polaris_game::{Command, Settings};
use polaris_runtime::Room as _;

use super::stage::{Ear, arrival, enter, room_with, tick};

const ABOUT: [&str; 2] = ["asked", "vote"];

/// What somebody is told of it from now on.
fn told(ear: &Ear) -> Vec<String> {
    let heard = ear.take().into_iter();
    heard
        .filter(|line| ABOUT.iter().any(|about| line.starts_with(about)))
        .collect()
}

#[test]
fn a_question_that_says_nothing_takes_no_votes_and_ends_in_silence() {
    let mut room = room_with(Settings::default());
    let (visit, ear) = enter(&mut room, 1);
    room.apply(Command::Quiz(String::new(), 5));
    assert_eq!(told(&ear), ["asked"]);
    room.apply(Command::Vote(visit, true));
    // Nothing else is asked while it lasts.
    room.apply(Command::Quiz(" Really?".to_owned(), 5));
    for _ in 0..11 {
        tick(&mut room);
    }
    assert_eq!(told(&ear), Vec::<String>::new());
    room.apply(Command::Quiz(" Really?".to_owned(), 5));
    room.apply(Command::Vote(visit, true));
    room.apply(Command::Vote(visit, false));
    assert_eq!(told(&ear), ["asked Really?", "vote of 1"]);
    for _ in 0..11 {
        tick(&mut room);
    }
    assert_eq!(told(&ear), ["votes are counted"]);
}

#[test]
fn whoever_comes_in_later_is_asked_until_it_is_over() {
    let mut room = room_with(Settings::default());
    enter(&mut room, 1);
    room.apply(Command::Quiz(" Really?".to_owned(), 5));
    let ear = Ear::default();
    room.apply(Command::Enter(Box::new(arrival(2, 2, &ear))));
    assert_eq!(told(&ear), ["asked Really?"]);
    for _ in 0..11 {
        tick(&mut room);
    }
    let late = Ear::default();
    room.apply(Command::Enter(Box::new(arrival(3, 3, &late))));
    assert_eq!(told(&late), Vec::<String>::new());
}
