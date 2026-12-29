//! Boards for the best scores: what rounds and boxes write on them, and when they are turned over.

use std::sync::Arc;

use jiff::tz::TimeZone;
use polaris_game::furniture::FloorItem;
use polaris_game::furniture::highscore::{HighScores, Mark, Marking, Marks, Sort};
use polaris_game::furniture::wired::{
    Check, Choice, ClockOrder, Deed, Enlisting, FurniSource, GameCheck, HighScoreCheck, Order,
    Picks, Play, Quantifier, Reward, Setup, Trigger, UserSource, Watch,
};
use polaris_game::{Command, Entry, ItemId, Settings};
use polaris_runtime::Room as _;

use super::super::games::{NOTHING, SET, START, clock, cycle, thing, use_clock, walk};
use super::super::stage::{Ear, Pages, at, enter};
use super::{Stage, after, effect, news, says, tells, wants};

const BOARD: ItemId = ItemId::new(5);
const OTHER: ItemId = ItemId::new(6);

/// The 14th of January 2026, five seconds before midnight in Rome, in seconds since 1970.
const EVENING: i64 = 1_768_431_595;

fn board(id: ItemId, name: &str, all: Vec<Mark>) -> FloorItem {
    let mut board = thing("wf_highscore", id, at(3, 1), "0");
    let marks = Marks {
        all,
        ..Marks::default()
    };
    board.item.scores = Some(Arc::new(HighScores::new(Sort::named(name), marks)));
    let definition = Arc::make_mut(&mut board.item.definition);
    (definition.states, definition.allows_walking) = (2, true);
    board
}

/// A room with these boxes where it is evening.
fn stage(floor: Vec<FloorItem>, stacks: &[&[Setup]]) -> Stage {
    stage_at(EVENING * 1_000, floor, stacks)
}

/// The same where it is this many thousandths of a second since 1970.
fn stage_at(now: i64, floor: Vec<FloorItem>, stacks: &[&[Setup]]) -> Stage {
    let settings = Settings {
        owner: super::owner(),
        zone: TimeZone::get("Europe/Rome").unwrap(),
        ..Settings::default()
    };
    let mut stage = Stage::opened(settings, floor, stacks);
    stage.room = stage.room.with_variables([], now);
    stage
}

fn plays(play: Play) -> Setup {
    effect(Deed::Play(play))
}

fn joins() -> Setup {
    plays(Play::Enlist(Enlisting {
        choice: Choice::Smallest,
        ..Enlisting::default()
    }))
}

fn raises(points: i32) -> Setup {
    plays(Play::RaiseHighScores {
        points,
        users: UserSource::Trigger,
    })
}

fn mark(user: i32, score: i32, has_won: bool, after: i64) -> Mark {
    Mark {
        users: vec![user],
        score,
        has_won,
        at: i32::try_from(EVENING + after).unwrap(),
    }
}

/// What has been written on boards.
fn markings(pages: &Pages) -> Vec<(ItemId, Marking)> {
    let entries = pages.take_all().into_iter();
    let markings = entries.filter_map(|entry| match entry {
        Entry::HighScores(board, marking) => Some((board, marking)),
        _ => None,
    });
    markings.collect()
}

/// What somebody is told of a board.
fn shown(ear: &Ear) -> usize {
    let heard = news(ear).into_iter();
    heard.filter(|line| line.starts_with("item 5,")).count()
}

#[test]
fn a_round_is_written_on_every_board_by_what_it_goes_by() {
    let gives = plays(Play::Reward {
        reward: Reward {
            points: 5,
            is_taken: false,
            times: 0,
        },
        users: UserSource::Trigger,
        says_who: true,
    });
    let mut stage = stage(
        vec![
            clock("30\t30"),
            board(BOARD, "highscore_classic*1", Vec::new()),
            board(OTHER, "highscore_longesttime*1", Vec::new()),
        ],
        &[&[says("join"), joins()], &[says("give"), gives]],
    );
    let (one, ear) = enter(&mut stage.room, 2);
    let (two, _) = enter(&mut stage.room, 3);
    let (owner, _) = stage.enter_owner();
    stage.say(one, "join");
    stage.say(two, "join");
    use_clock(&mut stage.room, owner, START);
    for _ in 0..4 {
        cycle(&mut stage.room);
    }
    stage.say(one, "give");
    use_clock(&mut stage.room, owner, START);
    stage.pages.take_all();
    ear.take();
    use_clock(&mut stage.room, owner, SET);
    let written = [
        (BOARD, Marking::Added(mark(2, 5, true, 2))),
        (OTHER, Marking::Added(mark(2, 2, true, 2))),
        (OTHER, Marking::Added(mark(3, 2, false, 2))),
    ];
    // Whoever has scored nothing is only on the one that goes by time.
    assert_eq!(markings(&stage.pages), written);
    assert!(shown(&ear) > 0, "and everybody sees it");
}

#[test]
fn a_round_is_as_long_as_its_clock_says_whatever_starts_it_and_when() {
    let turns = (0..3).flat_map(|delay| (0..10).map(move |tenth| (delay, tenth * 100)));
    for (delay, late) in turns {
        let starts = Deed::Play(Play::OrderClock {
            picks: Picks {
                source: FurniSource::Picked,
                items: vec![ItemId::new(1)],
            },
            order: ClockOrder::Start,
        });
        let time = board(BOARD, "highscore_longesttime*1", Vec::new());
        let mut stage = stage_at(
            EVENING * 1_000 + late,
            vec![clock("5\t5"), time],
            &[
                &[says("join"), joins()],
                &[says("start"), after(delay, starts)],
            ],
        );
        let (one, _) = enter(&mut stage.room, 2);
        stage.say(one, "join");
        stage.say(one, "start");
        for _ in 0..16 {
            cycle(&mut stage.room);
        }
        let written = markings(&stage.pages);
        let [(board, Marking::Added(mark))] = &written[..] else {
            panic!("one round is over: {written:?}");
        };
        assert_eq!(*board, BOARD);
        assert_eq!(mark.score, 5, "after {delay} from {late}");
    }
}

#[test]
fn a_board_that_is_picked_up_shows_nothing_and_forgets_nothing() {
    let marks = vec![mark(3, 9, true, 0)];
    let mut stage = stage(
        vec![board(BOARD, "highscore_classic*1", marks.clone())],
        &[],
    );
    let (owner, _) = stage.enter_owner();
    stage.pages.take_all();
    stage.room.apply(Command::PickUp(owner, BOARD));
    let entries = stage.pages.take_all();
    let [Entry::PickedUp(_, item)] = &entries[..] else {
        panic!("it is picked up: {entries:?}");
    };
    let board = item.scores.as_ref().unwrap();
    assert_eq!((board.lines(), board.marks()), (&[][..], &marks[..]));
}

#[test]
fn a_room_that_is_taken_away_writes_down_the_round_that_goes_on() {
    let up = thing("game_upcounter", ItemId::new(1), at(0, 2), "0\t5999");
    let time = board(BOARD, "highscore_fastesttime*1", Vec::new());
    let mut stage = stage(vec![up, time], &[&[says("join"), joins()]]);
    let (one, _) = enter(&mut stage.room, 2);
    let (owner, _) = stage.enter_owner();
    stage.say(one, "join");
    use_clock(&mut stage.room, owner, START);
    for _ in 0..6 {
        cycle(&mut stage.room);
    }
    let Stage { room, pages } = stage;
    markings(&pages);
    drop(room);
    let written = [(BOARD, Marking::Added(mark(2, 3, false, 3)))];
    assert_eq!(markings(&pages), written);
}

#[test]
fn boxes_give_points_that_add_up_and_wipe_them() {
    let has_ten = |is_negated| {
        let check = HighScoreCheck {
            boards: vec![BOARD, ItemId::new(77)],
            order: Order::AtLeast,
            points: 10,
            users: UserSource::Trigger,
            quantifier: Quantifier::All,
        };
        wants(is_negated, Check::Game(GameCheck::HighScore(check)))
    };
    let mut stage = stage(
        vec![board(BOARD, "highscore_classic*1", Vec::new())],
        &[
            &[says("give"), raises(6)],
            &[says("wipe"), plays(Play::WipeHighScores)],
            &[says("ask"), has_ten(false), effect(tells("ten"))],
            &[says("ask"), has_ten(true), effect(tells("less"))],
        ],
    );
    let (one, ear) = enter(&mut stage.room, 2);
    stage.pages.take_all();
    let asked = |stage: &mut Stage| {
        ear.take();
        stage.say(one, "ask");
        let mut heard = news(&ear);
        heard.retain(|line| line.contains("whispers"));
        heard
    };
    assert_eq!(asked(&mut stage), ["0 whispers less"]);
    stage.say(one, "give");
    let first = mark(2, 6, true, 0);
    let added = (BOARD, Marking::Added(first));
    assert_eq!(markings(&stage.pages), [added]);
    stage.say(one, "give");
    let raised = Marking::Raised {
        users: vec![2],
        from: 6,
        to: mark(2, 12, true, 0),
    };
    assert_eq!(markings(&stage.pages), [(BOARD, raised)]);
    assert_eq!(asked(&mut stage), ["0 whispers ten"]);
    // Nobody sets anything off as often as they like.
    for _ in 0..4 {
        cycle(&mut stage.room);
    }
    stage.say(one, "wipe");
    let wiped = [(BOARD, Marking::Wiped)];
    assert_eq!(markings(&stage.pages), wiped);
    assert_eq!(asked(&mut stage), ["0 whispers less"]);
}

#[test]
fn a_board_is_turned_over_at_midnight_where_the_hotel_is() {
    let marks = [3, 9, 5].map(|score| mark(2, score, true, -60)).to_vec();
    let daily = board(BOARD, "highscore_perteam*2", marks);
    let mut stage = stage(vec![daily], &[]);
    let (_, ear) = enter(&mut stage.room, 2);
    let mut seen_after = None;
    for second in 0..8 {
        cycle(&mut stage.room);
        cycle(&mut stage.room);
        if shown(&ear) > 0 {
            assert_eq!(seen_after.replace(second), None, "only once");
        }
    }
    assert_eq!(seen_after, Some(4));
    // Of what counts no more the best and the worst is all that anybody can ask for.
    let gone = vec![mark(2, 5, true, -60)];
    let written = [(BOARD, Marking::Dropped(gone))];
    assert_eq!(markings(&stage.pages), written);
}

#[test]
fn whoever_has_rights_has_a_board_show_what_is_on_it() {
    let watch = || Watch {
        states: vec![(BOARD, "0".to_owned())],
        source: FurniSource::Picked,
        ..Watch::default()
    };
    let mut stage = stage(
        vec![board(BOARD, "highscore_classic*1", Vec::new())],
        &[
            &[
                Setup::Trigger(Trigger::Toggled(watch())),
                effect(tells("toggled")),
            ],
            &[
                Setup::Trigger(Trigger::Changed(watch())),
                effect(tells("changed")),
            ],
        ],
    );
    let (one, _) = enter(&mut stage.room, 2);
    let (owner, ear) = stage.enter_owner();
    walk(&mut stage.room, owner, &[(1, 1)]);
    ear.take();
    stage.room.apply(Command::UseAt(one, BOARD, 0));
    assert_eq!(news(&ear), NOTHING, "they have none");
    stage.room.apply(Command::UseAt(owner, BOARD, 0));
    let mut heard = news(&ear);
    heard.retain(|line| !line.contains('='));
    assert_eq!(heard, ["item 5, to 1: 1", "1 whispers toggled"]);
    stage.room.apply(Command::UseAt(owner, BOARD, 0));
    assert!(news(&ear).contains(&"item 5, to 1: 0".to_owned()));
}
