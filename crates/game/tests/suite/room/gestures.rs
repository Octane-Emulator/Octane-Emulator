//! What people do by the buttons of their clients, and who sees it.

use polaris_game::furniture::FloorItem;
use polaris_game::{
    Arrangement, Command, Direction, Entry, Gesture, Goal, ItemId, Keys, Order, Room, Settings,
    VisitId,
};
use polaris_runtime::Room as _;

use super::building::item;
use super::stage::{Ear, Pages, arrival, at, furnished, settle, tick};

const VOTE: ItemId = ItemId::new(5);

/// A room with a vote in it that is on, and somebody who is in the club or is not.
fn room(is_in_club: bool) -> (Room<Ear>, Pages, VisitId, Ear) {
    let vote = FloorItem {
        item: item("vote_counter", VOTE, "0,0"),
        position: at(4, 0),
        rotation: Direction::North,
        z: 0.0,
    };
    let (mut room, pages) = furnished(Settings::default(), Arrangement::new([vote], [], false));
    let ear = Ear::default();
    let mut newcomer = arrival(2, 2, &ear);
    newcomer.keys = Keys {
        is_in_club,
        ..Keys::default()
    };
    room.apply(Command::Enter(Box::new(newcomer)));
    let visit = VisitId::new(2);
    settle(&mut room, visit, at(2, 2));
    pages.take_goals();
    ear.take();
    (room, pages, visit, ear)
}

/// Does something, and gives back what is told of it at once.
fn act(room: &mut Room<Ear>, visit: VisitId, ear: &Ear, gesture: Gesture) -> Vec<String> {
    room.apply(Command::Gesture(visit, gesture));
    ear.take()
}

#[test]
fn a_wave_wakes_somebody_and_ends_their_dance() {
    let (mut room, pages, visit, ear) = room(false);
    assert_eq!(
        act(&mut room, visit, &ear, Gesture::Dance(1)),
        ["0 dances 1"]
    );
    assert_eq!(
        act(&mut room, visit, &ear, Gesture::Act(5)),
        ["0 dances 0", "0 sleeps", "0 does 5"]
    );
    act(&mut room, visit, &ear, Gesture::Dance(1));
    room.apply(Command::Order(visit, Order::Sleep));
    room.apply(Command::Order(visit, Order::Dance(1)));
    ear.take();
    assert_eq!(
        act(&mut room, visit, &ear, Gesture::Act(1)),
        ["0 wakes", "0 does 1", "0 dances 0"]
    );
    let goals = [(2, Goal::Dance), (2, Goal::Dance), (2, Goal::Wave)];
    assert_eq!(pages.take_goals(), goals);
}

#[test]
fn some_of_it_is_for_the_club() {
    for (gesture, seen) in [
        (Gesture::Act(2), "0 does 2"),
        (Gesture::Act(67), "0 does 67"),
        (Gesture::Dance(2), "0 dances 2"),
    ] {
        let (mut outside, _, visit, ear) = room(false);
        assert_eq!(
            act(&mut outside, visit, &ear, gesture),
            [""; 0],
            "{gesture:?}"
        );
        let (mut inside, _, visit, ear) = room(true);
        assert_eq!(act(&mut inside, visit, &ear, gesture), [seen]);
    }
}

#[test]
fn whoever_dances_that_already_is_not_told_of_again() {
    let (mut room, pages, visit, ear) = room(true);
    act(&mut room, visit, &ear, Gesture::Dance(3));
    assert_eq!(act(&mut room, visit, &ear, Gesture::Dance(3)), [""; 0]);
    assert_eq!(
        act(&mut room, visit, &ear, Gesture::Dance(4)),
        ["0 dances 4"]
    );
    assert_eq!(
        act(&mut room, visit, &ear, Gesture::Dance(0)),
        ["0 dances 0"]
    );
    assert_eq!(pages.take_goals(), [(2, Goal::Dance); 2]);
}

#[test]
fn a_sign_is_seen_once_at_the_next_cycle() {
    let (mut room, _, visit, ear) = room(false);
    let told = act(&mut room, visit, &ear, Gesture::Sign(12));
    assert!(!told.iter().any(|line| line.contains("sign")), "{told:?}");
    tick(&mut room);
    let told = ear.take();
    assert!(
        told.iter().any(|line| line.contains("/sign 12/")),
        "{told:?}"
    );
    tick(&mut room);
    assert_eq!(ear.take(), [""; 0]);
}

#[test]
fn a_sign_with_a_number_is_one_vote_for_each_person_in_a_round() {
    let (mut room, pages, visit, _) = room(false);
    let mut show = |sign| {
        pages.take_all();
        room.apply(Command::Gesture(visit, Gesture::Sign(sign)));
        let entered = pages.take_all();
        entered.iter().find_map(|entry| match entry {
            Entry::Changed(record) => Some(record.state.clone()),
            _ => None,
        })
    };
    assert_eq!(show(11), None, "that is no number");
    assert_eq!(show(7), Some("0,7".to_owned()));
    assert_eq!(show(9), None);
}

#[test]
fn a_new_round_has_everybody_vote_again() {
    let (mut room, pages) = {
        let (room, pages, ..) = room(false);
        (room, pages)
    };
    let ear = Ear::default();
    let mut owner = arrival(1, 1, &ear);
    owner.rights = polaris_game::Rights::Owner;
    room.apply(Command::Enter(Box::new(owner)));
    let (voter, owner) = (VisitId::new(2), VisitId::new(1));
    let mut state_after = |command| {
        pages.take_all();
        room.apply(command);
        let entered = pages.take_all();
        entered.iter().find_map(|entry| match entry {
            Entry::Changed(record) => Some(record.state.clone()),
            _ => None,
        })
    };
    let sign = || Command::Gesture(voter, Gesture::Sign(3));
    assert_eq!(state_after(sign()), Some("0,3".to_owned()));
    assert_eq!(
        state_after(Command::Use(owner, VOTE)),
        Some("1,3".to_owned())
    );
    assert_eq!(state_after(sign()), None, "it is over");
    assert_eq!(
        state_after(Command::Use(owner, VOTE)),
        Some("0,0".to_owned())
    );
    assert_eq!(state_after(sign()), Some("0,3".to_owned()));
}

#[test]
fn sitting_down_is_what_a_command_does_too() {
    let (mut room, _, visit, ear) = room(false);
    room.apply(Command::Order(visit, Order::Sleep));
    ear.take();
    let told = act(&mut room, visit, &ear, Gesture::Rest { sits: true });
    assert_eq!(told, ["0 wakes"]);
    tick(&mut room);
    assert!(ear.take()[0].contains("sit"));
    act(&mut room, visit, &ear, Gesture::Rest { sits: false });
    tick(&mut room);
    assert!(!ear.take()[0].contains("sit"));
}

#[test]
fn anybody_can_ask_for_the_tags_of_somebody_who_is_there() {
    let (mut room, _, visit, ear) = room(false);
    let other = Ear::default();
    let mut tagged = arrival(3, 3, &other);
    tagged.profile.tags = vec!["one".to_owned(), "two".to_owned()];
    room.apply(Command::Enter(Box::new(tagged)));
    ear.take();
    room.apply(Command::ShowTags(visit, 1));
    assert_eq!(ear.take(), ["1 has the tags one;two"]);
    room.apply(Command::ShowTags(visit, 9));
    assert_eq!(ear.take(), [""; 0]);
}
