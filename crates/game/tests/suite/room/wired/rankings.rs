//! Boards beside variables, which say who has the most of them.

use polaris_game::furniture::wired::{
    Captions, Deed, Extra, Holder, Lasting, Leaderboard, Maker, Operand, Setup, Subject,
    UserSource, Variable,
};
use polaris_game::{BoardWish, Command, Entry, Face, Held, ItemId, Keeper, VisitId, WiredCommand};
use polaris_runtime::Room as _;

use super::super::stage::{Ear, at, enter, settle};
use super::{LAMP, Stage, effect, news, picked, says};

/// The box that makes the variable of the first stack, and that of the second.
const POINTS: i32 = 10;
const MEMBERS: i32 = 20;

const OPENED: i64 = 1_800_000_000_000;

fn makes(name: &str, has_value: bool, lasts: Lasting) -> Setup {
    Setup::Maker(Maker {
        table: None,
        of: Holder::User,
        name: name.to_owned(),
        has_value,
        lasts,
    })
}

/// A board with who it is and how many they have, the most first, that has these numbers and variables otherwise.
fn board(change: impl Fn(&mut Vec<i32>, &mut Vec<String>, &mut Vec<String>)) -> Setup {
    let mut numbers = vec![0, 2, 0, 1, -1, -1, 0, 0, 0, 0, 4, 1, 0, 0, 3, 0, 0, 0, 0];
    let mut texts = vec![String::new(); 17];
    for (index, text) in [(0, "The best"), (2, "Name"), (3, "Points")] {
        text.clone_into(&mut texts[index]);
    }
    let mut variables = vec!["0".to_owned(); 12];
    change(&mut numbers, &mut texts, &mut variables);
    let board = Leaderboard::read(&numbers, &texts.join("\t"), &variables).unwrap();
    Setup::Extra(Extra::Leaderboard(Some(Box::new(board))))
}

fn plain() -> Setup {
    board(|_, _, _| {})
}

fn gives(number: i32) -> Setup {
    effect(Deed::Give {
        what: Subject {
            cell: None,
            variable: Some(Variable::Made(ItemId::new(POINTS))),
            holder: Holder::User,
            furni: picked(&[LAMP]),
            users: UserSource::Trigger,
        },
        number: Operand {
            number,
            ..Operand::default()
        },
        replaces: true,
    })
}

/// Rooms with these stacks, in which some people have points from before: the number of each and how many.
fn stage(stacks: &[&[Setup]], points: &[(i32, i32)]) -> Stage {
    let mut stage = Stage::with(stacks);
    let held = |number| Held {
        number: Some(number),
        since: 1_799_999_000,
        changed: 1_799_999_500,
    };
    let kept = points
        .iter()
        .map(|&(user, number)| (Keeper::Somebody(user), ItemId::new(POINTS), held(number)));
    stage.room = stage.room.with_variables(kept, OPENED);
    stage
}

fn hello(stage: &mut Stage, visit: VisitId) {
    stage
        .room
        .apply(WiredCommand::Board(visit, BoardWish::Hello).into());
}

fn follow(stage: &mut Stage, visit: VisitId, (board, revision): (i32, i32), parts: &[i32]) {
    let wish = BoardWish::Follow {
        board,
        revision,
        variable: "user:10".to_owned(),
        parts: parts.to_vec(),
    };
    stage.room.apply(WiredCommand::Board(visit, wish).into());
}

/// Tells the room who those are whom it has asked for.
fn introduce(stage: &mut Stage) -> Vec<i32> {
    let entries = stage.pages.take_all().into_iter();
    let asked = entries.filter_map(|entry| match entry {
        Entry::FacesAsked(users) => Some(users),
        _ => None,
    });
    let asked: Vec<i32> = asked.flatten().collect();
    let faces = asked.iter().map(|&user| Face {
        user,
        name: format!("away {user}"),
        figure: "hd".to_owned(),
    });
    stage
        .room
        .apply(WiredCommand::HearFaces(faces.collect()).into());
    asked
}

/// What a client was told of boards.
fn told(ear: &Ear) -> Vec<String> {
    let is_of_boards = |line: &String| line.starts_with("rows") || line.starts_with("boards");
    news(ear).into_iter().filter(is_of_boards).collect()
}

#[test]
fn a_room_without_boards_says_so_to_whoever_asks() {
    let mut stage = stage(&[&[says("go")]], &[]);
    let (visit, ear) = enter(&mut stage.room, 2);
    hello(&mut stage, visit);
    assert_eq!(told(&ear), ["boards:"]);
    follow(&mut stage, visit, (1, 2), &[0]);
    assert_eq!(told(&ear), [""; 0]);
}

#[test]
fn a_board_ranks_whoever_has_the_variable_be_they_there_or_not() {
    let makes = makes("points", true, Lasting::Always);
    let mut stage = stage(
        &[&[makes, plain()], &[says("win"), gives(9)]],
        &[(70, 5), (71, 8), (2, 6)],
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    hello(&mut stage, visit);
    let board = " 1/2 'The best' at 4,1 by 0 [\"Name\", \"Points\"] [\"user:10=Points\"] user:10;";
    assert_eq!(told(&ear), [format!("boards:{board}")]);

    follow(&mut stage, visit, (1, 2), &[0]);
    assert_eq!(told(&ear), [""; 0], "nobody knows yet who the others are");
    assert_eq!(introduce(&mut stage), [70, 71]);
    assert_eq!(
        told(&ear),
        [
            "rows of 1/2 user:10, part 0 of 3: 1. 71 away 71 'hd' 8; 2. 2 user 2 'hd-180-1' 6; \
          3. 70 away 70 'hd' 5;"
        ]
    );
    stage.ticks(3, &Ear::default());
    told(&ear);

    stage.say(visit, "win");
    assert_eq!(told(&ear), [""; 0], "it waits for the next cycle");
    let later = stage.ticks(2, &ear).concat();
    assert_eq!(
        later,
        [
            "rows of 1/2 user:10, part 0 of 3: 1. 2 user 2 'hd-180-1' 9; 2. 71 away 71 'hd' 8; \
          3. 70 away 70 'hd' 5;"
        ]
    );
    // The very same again is no news.
    follow(&mut stage, visit, (1, 2), &[0]);
    assert_eq!(told(&ear), [""; 0]);
}

#[test]
fn whoever_asks_for_what_is_not_there_is_told_nothing() {
    let makes = makes("points", true, Lasting::Visit);
    let mut stage = stage(&[&[makes, plain()]], &[]);
    let (visit, ear) = enter(&mut stage.room, 2);
    hello(&mut stage, visit);
    told(&ear);
    for (board, parts) in [
        ((2, 2), &[0][..]),
        ((0, 2), &[0]),
        ((1, 1), &[0]),
        ((1, 2), &[]),
        ((1, 2), &[0, 0]),
        ((1, 2), &[0, 1, 2]),
    ] {
        follow(&mut stage, visit, board, parts);
        assert_eq!(told(&ear), [""; 0], "{board:?} {parts:?}");
    }
    follow(&mut stage, visit, (1, 2), &[0, 1]);
    assert_eq!(
        told(&ear),
        [
            "rows of 1/2 user:10, part 0 of 0:",
            "rows of 1/2 user:10, part 1 of 0:"
        ]
    );
}

#[test]
fn a_board_can_be_only_for_those_who_have_something_else() {
    let filtered = board(|numbers, texts, variables| {
        numbers[6] = 1;
        numbers[7] = 1;
        texts[6] = "3".to_owned();
        variables[0] = "user:20".to_owned();
    });
    let has = |user, number| {
        let held = Held {
            number: Some(number),
            since: 1,
            changed: 1,
        };
        (Keeper::Somebody(user), ItemId::new(MEMBERS), held)
    };
    let mut stage = Stage::with(&[
        &[makes("points", true, Lasting::Always), filtered],
        &[makes("rank", true, Lasting::Always)],
    ]);
    let points = [70, 71, 72].map(|user| {
        let held = Held {
            number: Some(user),
            since: 1,
            changed: 1,
        };
        (Keeper::Somebody(user), ItemId::new(POINTS), held)
    });
    let kept = points
        .into_iter()
        .chain([has(70, 3), has(71, 4), has(73, 3)]);
    stage.room = stage.room.with_variables(kept, OPENED);
    let (visit, ear) = enter(&mut stage.room, 2);
    hello(&mut stage, visit);
    follow(&mut stage, visit, (1, 2), &[0]);
    introduce(&mut stage);
    assert_eq!(
        told(&ear).last().map(String::as_str),
        Some("rows of 1/2 user:10, part 0 of 1: 1. 70 away 70 'hd' 70;")
    );
}

#[test]
fn everybody_is_told_when_a_board_is_another_one_or_gone() {
    let makes = makes("points", true, Lasting::Always);
    let mut stage = stage(&[&[makes, plain()]], &[]);
    let (owner, own) = stage.enter_owner();
    settle(&mut stage.room, owner, at(1, 0));
    assert_eq!(told(&own).len(), 1, "the first time there is any");
    let (_, other) = enter(&mut stage.room, 2);
    stage.ticks(1, &Ear::default());
    assert_eq!(told(&other), [""; 0], "whoever comes in asks");
    hello(&mut stage, owner);
    follow(&mut stage, owner, (1, 2), &[0]);
    told(&own);

    stage
        .room
        .apply(Command::PickUp(owner, ItemId::new(POINTS)));
    stage.ticks(1, &Ear::default());
    let board = "boards: 1/3 'The best' at 4,1 by 0 [\"Name\", \"Points\"] [] 0;";
    assert_eq!(told(&own), [board]);
    assert_eq!(told(&other), [board]);
    stage.room.apply(Command::PickUp(owner, ItemId::new(11)));
    stage.ticks(2, &Ear::default());
    assert_eq!(told(&own), ["boards:"]);
}

#[test]
fn numbers_go_by_what_they_are_called_where_there_is_a_column_for_that() {
    let named = board(|numbers, texts, _| {
        numbers[3] = 5;
        texts[3] = "Rank".to_owned();
    });
    let captions = Setup::Extra(Extra::Captions(Captions::new("1=novice\n_=nobody", 0)));
    let makes = makes("points", true, Lasting::Always);
    let mut stage = stage(&[&[makes, named, captions]], &[(70, 1), (71, 8)]);
    let (visit, ear) = enter(&mut stage.room, 2);
    hello(&mut stage, visit);
    follow(&mut stage, visit, (1, 2), &[0]);
    introduce(&mut stage);
    assert_eq!(
        told(&ear).last().map(String::as_str),
        Some(
            "rows of 1/2 user:10, part 0 of 2: 1. 71 away 71 'hd' 8/nobody; 2. 70 away 70 'hd' 1/novice;"
        )
    );
}

#[test]
fn everybody_who_looks_at_the_same_part_is_told_the_same() {
    let makes = makes("points", true, Lasting::Always);
    let away: Vec<(i32, i32)> = (0..60).map(|index| (1_000 + index, 100 - index)).collect();
    let mut stage = stage(&[&[makes, plain()], &[says("win"), gives(500)]], &away);
    let (visit, ear) = enter(&mut stage.room, 2);
    let (other, others) = enter(&mut stage.room, 3);
    for (visit, parts) in [(visit, &[0, 1][..]), (other, &[1])] {
        hello(&mut stage, visit);
        follow(&mut stage, visit, (1, 2), parts);
    }
    // It is asked at once who all of them are that somebody wants to see.
    assert_eq!(introduce(&mut stage).len(), 60);
    stage.ticks(1, &Ear::default());
    let first = told(&ear);
    let second = told(&others);
    assert!(
        first
            .iter()
            .any(|line| line.contains("part 0 of 60: 1. 1000 "))
    );
    let is_last = |line: &&String| line.contains("part 1 of 60: 51. 1050 ");
    assert_eq!(first.iter().rfind(is_last), second.iter().rfind(is_last));
    assert!(second.iter().any(|line| is_last(&line)), "{second:?}");

    stage.say(visit, "win");
    stage.ticks(2, &Ear::default());
    let (first, second) = (told(&ear), told(&others));
    assert_eq!(first.len(), 2, "{first:?}");
    assert!(first[0].contains("part 0 of 61: 1. 2 user 2 'hd-180-1' 500; 2. 1000 "));
    assert_eq!(first[1..], second[..]);
}
