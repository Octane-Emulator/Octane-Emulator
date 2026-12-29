//! Football: balls, goals, boards and the gate of a team.

use polaris_game::furniture::FloorItem;
use polaris_game::{
    Adorning, Arrangement, Command, Entry, ItemId, Objection, Rights, Room, Settings, VisitId,
    Voice,
};

use polaris_runtime::Room as _;

use super::building::enter;
use super::games::{cycle, hear, room_with, thing, walk};
use super::pets::{pet, standing};
use super::stage::{Ear, at, furnished, line};

const BALL: ItemId = ItemId::new(6);
const GOAL: ItemId = ItemId::new(7);
const BOARD: ItemId = ItemId::new(8);
const GATE: ItemId = ItemId::new(9);

fn ball(at: (u16, u16)) -> FloorItem {
    thing("football", BALL, super::stage::at(at.0, at.1), "0")
}

/// What is told of the ball: its state, and where it rolls.
fn told(heard: Vec<String>) -> Vec<String> {
    let of_ball = |heard: &String| heard.starts_with("6 rolls") || heard.starts_with("item 6 ");
    let short = |heard: String| heard.replace(" at 0.0", "").replace("rolls from ", "");
    heard.into_iter().filter(of_ball).map(short).collect()
}

/// Somebody at (1, 1), with a ball ahead of them.
fn with_ball(more: Vec<FloorItem>) -> (Room<Ear>, VisitId, Ear) {
    let mut things = vec![ball((2, 1))];
    things.extend(more);
    let (mut room, _) = room_with(things);
    let (one, ear) = enter(&mut room, 1, Rights::Given);
    walk(&mut room, one, &[(1, 1)]);
    ear.take();
    (room, one, ear)
}

#[test]
fn whoever_walks_up_to_a_ball_kicks_it_far() {
    let (mut room, one, ear) = with_ball(vec![]);
    room.apply(Command::Walk(one, at(2, 1)));
    // It bounces off the wall, and may be stopped by whoever kicked it.
    let heard = told(hear(&mut room, &ear, 11));
    assert_eq!(
        heard.get(..4).unwrap(),
        ["item 6 is 6", "6 2,1 to 3,1", "item 6 is 5", "6 3,1 to 4,1"]
    );
    assert_eq!(heard.last().unwrap(), "item 6 is 0");
}

#[test]
fn whoever_walks_through_a_ball_pushes_it_along() {
    let (mut room, one, ear) = with_ball(vec![]);
    room.apply(Command::Walk(one, at(4, 1)));
    let mut heard = told(hear(&mut room, &ear, 4));
    heard.retain(|heard| heard.starts_with("6 "));
    // Where they stop they kick it, and it comes back off the wall.
    assert_eq!(heard, ["6 2,1 to 3,1", "6 3,1 to 4,1", "6 4,1 to 3,1"]);
}

#[test]
fn only_whoever_is_beside_a_ball_tackles_it() {
    let (mut room, one, ear) = with_ball(vec![]);
    let (two, _) = enter(&mut room, 2, Rights::None);
    ear.take();
    room.apply(Command::Use(two, BALL));
    assert_eq!(told(hear(&mut room, &ear, 1)), [""; 0]);
    room.apply(Command::Use(one, BALL));
    let heard = told(hear(&mut room, &ear, 1));
    // They have rights, and so it is switched as anything is.
    assert_eq!(heard.get(..2).unwrap(), ["item 6 is 0", "item 6 is 4"]);
}

#[test]
fn a_ball_in_a_goal_counts_for_the_team_and_its_kicker_waves() {
    let mut goal = thing("football_goal_red", GOAL, at(3, 1), "");
    // It opens to where the ball comes from.
    goal.rotation = polaris_game::Direction::West;
    let board = thing("football_counter_red", BOARD, at(4, 2), "0");
    let other = thing("football_counter_blue", ItemId::new(10), at(4, 0), "");
    let (mut room, one, ear) = with_ball(vec![goal, board, other]);
    room.apply(Command::Walk(one, at(2, 1)));
    cycle(&mut room);
    let heard = hear(&mut room, &ear, 1);
    assert!(heard.contains(&"item 8: 1".to_owned()), "{heard:?}");
    assert!(heard.contains(&"0 does 1".to_owned()), "{heard:?}");
    assert!(!heard.iter().any(|heard| heard.starts_with("item 10")));
}

#[test]
fn a_ball_does_not_go_into_a_goal_from_behind() {
    let goal = thing("football_goal_red", GOAL, at(3, 1), "");
    let board = thing("football_counter_red", BOARD, at(4, 2), "");
    let (mut room, one, ear) = with_ball(vec![goal, board]);
    room.apply(Command::Walk(one, at(2, 1)));
    let heard = hear(&mut room, &ear, 10);
    assert!(!heard.iter().any(|heard| heard.starts_with("item 8")));
}

#[test]
fn a_board_counts_up_and_down_for_those_with_rights() {
    let board = thing("football_counter_red", BOARD, at(4, 2), "0");
    let (mut room, _) = room_with(vec![board]);
    let (one, ear) = enter(&mut room, 1, Rights::Given);
    let (two, _) = enter(&mut room, 2, Rights::None);
    ear.take();
    let mut click = |visit, what| {
        room.apply(Command::UseAt(visit, BOARD, what));
        ear.take()
            .into_iter()
            .filter(|h| h.starts_with("item") || h.starts_with("moved"))
            .collect::<Vec<_>>()
    };
    assert_eq!(click(one, 2), ["item 8: 99"]);
    assert_eq!(click(one, 1), ["moved 8"]);
    assert_eq!(click(one, 1), ["item 8: 1"]);
    assert_eq!(click(two, 1), [""; 0]);
    assert_eq!(click(one, 0), ["moved 8"]);
}

#[test]
fn whoever_goes_through_the_gate_wears_a_kit_until_they_leave() {
    let kits = "ch-1-1.hr-9;ch-2-2.lg-3-3";
    let gate = thing("football_gate", GATE, at(1, 1), kits);
    let (mut room, pages) = furnished(Settings::default(), Arrangement::new(vec![gate], [], false));
    let (one, ear) = enter(&mut room, 1, Rights::Given);
    let worn = |pages: &super::stage::Pages| {
        let entries = pages.take_all().into_iter();
        let worn = entries.filter_map(|entry| match entry {
            Entry::Kitted(_, outfit) => Some((outfit.figure, outfit.is_own)),
            _ => None,
        });
        worn.collect::<Vec<_>>()
    };
    walk(&mut room, one, &[(1, 1)]);
    let kit = "hd-180-1.ch-2-2.lg-3-3".to_owned();
    assert_eq!(worn(&pages), [(kit.clone(), false)]);
    let heard = ear.take();
    assert!(heard.iter().any(|heard| heard.contains(&kit)), "{heard:?}");
    // Going through once more they change back.
    walk(&mut room, one, &[(2, 1), (1, 1)]);
    let own = "hd-180-1".to_owned();
    assert_eq!(worn(&pages), [(own.clone(), true)]);
    walk(&mut room, one, &[(2, 1), (1, 1)]);
    room.apply(Command::Leave(one));
    assert_eq!(worn(&pages), [(kit, false), (own, true)]);
}

#[test]
fn only_those_with_rights_pick_a_kit() {
    let gate = thing("football_gate", GATE, at(1, 1), "ch-1-1;ch-2-2");
    let (mut room, _) = room_with(vec![gate]);
    let (one, _) = enter(&mut room, 1, Rights::Given);
    let (two, ear) = enter(&mut room, 2, Rights::None);
    let pick = |visit, for_women, figure: &str| {
        let figure = figure.to_owned();
        Command::Adorn(visit, GATE, Adorning::Kit { for_women, figure })
    };
    room.apply(pick(two, true, "ch-5-5"));
    assert_eq!(ear.take(), [""; 0]);
    room.apply(pick(one, true, "ch-3-3"));
    room.apply(pick(one, false, "ch-4-4"));
    let mut heard = ear.take();
    heard.retain(|heard| heard.starts_with("item"));
    assert_eq!(heard, ["item 9: ch-1-1,ch-3-3", "item 9: ch-4-4,ch-3-3"]);
}

/// The same with the ball that is dribbled.
fn with_dribbled() -> (Room<Ear>, VisitId, Ear) {
    let (mut room, _) = room_with(vec![thing("rebug_football", BALL, at(2, 1), "")]);
    let (one, ear) = enter(&mut room, 1, Rights::None);
    walk(&mut room, one, &[(1, 1)]);
    ear.take();
    (room, one, ear)
}

#[test]
fn a_dribbled_ball_goes_along_and_is_shot_by_whoever_stops_on_it() {
    let (mut room, one, ear) = with_dribbled();
    room.apply(Command::Walk(one, at(3, 1)));
    let heard = told(hear(&mut room, &ear, 2));
    assert_eq!(heard.get(..2).unwrap(), ["item 6 is 2", "6 2,1 to 3,1"]);
    // It is where they were going. Once shot it goes five squares, back from the wall as well.
    let heard = told(hear(&mut room, &ear, 6));
    let rolled = heard.iter().filter(|heard| heard.starts_with("6 "));
    let right = [
        "6 3,1 to 4,1",
        "6 4,1 to 3,1",
        "6 3,1 to 2,1",
        "6 2,1 to 1,1",
        "6 1,1 to 2,1",
    ];
    assert_eq!(rolled.collect::<Vec<_>>(), right);
    assert_eq!(heard.last().unwrap(), "6 1,1 to 2,1");
    assert!(heard.contains(&"item 6 is 0".to_owned()));
}

#[test]
fn a_pet_runs_after_the_ball_and_kicks_it() {
    let (room, _) = room_with(vec![ball((3, 1))]);
    let mut room = room.with_pets([standing(pet(50, 1), at(1, 1))]);
    let (one, ear) = enter(&mut room, 1, Rights::Given);
    let mut heard = Vec::new();
    for _ in 0..10 {
        let asks = line(Voice::Talk, "Rex football");
        room.apply(Command::Say(one, Box::new(asks)));
        heard.extend(ear.take());
        if heard.iter().any(|heard| heard.contains("generic_neutral")) {
            break;
        }
    }
    let heard = told(hear(&mut room, &ear, 6));
    // From beside it, it pushes it on.
    assert_eq!(heard.get(..2).unwrap(), ["item 6 is 1", "6 3,1 to 4,1"]);
    // It stops once there is no ball.
    room.apply(Command::PickUp(one, BALL));
    assert_eq!(told(hear(&mut room, &ear, 6)), [""; 0]);
}

#[test]
fn no_more_than_five_pets_play_at_once() {
    let (room, pages) = room_with(vec![ball((3, 1))]);
    let pets = (50..56).map(|id| {
        let mut pet = pet(id, 1);
        pet.name = format!("pet{id}");
        standing(pet, at(1, 0))
    });
    let mut room = room.with_pets(pets);
    let (one, ear) = enter(&mut room, 1, Rights::Given);
    let mut refused = Vec::new();
    for name in 50..56 {
        // They do not always listen.
        for _ in 0..20 {
            let asks = line(Voice::Talk, &format!("pet{name} football"));
            room.apply(Command::Say(one, Box::new(asks)));
            let is_refused =
                |entry| matches!(entry, Entry::Objected(_, Objection::PetsPlayAlready));
            let is_too_many = pages.take_all().into_iter().any(is_refused);
            refused.extend(is_too_many.then_some(name));
            let heard = ear.take();
            if is_too_many || heard.iter().any(|heard| heard.contains("generic_neutral")) {
                break;
            }
            cycle(&mut room);
        }
        cycle(&mut room);
    }
    assert_eq!(refused, [55]);
}
