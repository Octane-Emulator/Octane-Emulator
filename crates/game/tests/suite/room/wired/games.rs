//! Boxes that put people in teams, give them points, and have clocks do things.

use std::sync::Arc;

use polaris_game::furniture::wired::{
    Area, Aspects, Beat, Check, Choice, ClockOrder, ClockReading, ClockShift, Comparison, Contest,
    Deed, Enlisting, FurniSource, GameCheck, Looks, Picks, Play, Quantifier, Reward, Selector,
    Setup, Side, Snapshot, Sought, Sport, Standing, Trigger, UserSource, Watch,
};
use polaris_game::furniture::{FloorItem, Worth};
use polaris_game::{Command, Entry, ItemId, VisitId};
use polaris_runtime::{Room as _, Tick};

use super::super::games::{
    CLOCK, NOTHING, SET, START, clock, cycle, results, thing, use_clock, walk,
};
use super::super::stage::{Ear, at, enter};
use super::{LAMP, Stage, after, effect, news, picked, piece, says, tells, toggle, toggles, wants};

/// A clock that counts up, with this on it.
fn counter(state: &str) -> FloorItem {
    thing("game_upcounter", CLOCK, at(0, 2), state)
}

fn side(name: &str) -> Side {
    Side::named(name).unwrap()
}

fn plays(play: Play) -> Setup {
    effect(Deed::Play(play))
}

fn enlists(name: &str, choice: Choice) -> Setup {
    plays(Play::Enlist(Enlisting {
        side: side(name),
        choice,
        ..Enlisting::default()
    }))
}

fn rewards(points: i32, times: u8) -> Setup {
    plays(Play::Reward {
        reward: Reward {
            points,
            is_taken: false,
            times,
        },
        users: UserSource::Trigger,
        says_who: true,
    })
}

fn orders(order: ClockOrder) -> Setup {
    plays(Play::OrderClock {
        picks: picked(&[CLOCK.get()]),
        order,
    })
}

fn shifts(shift: ClockShift, halves: i32) -> Setup {
    plays(Play::ShiftClock {
        picks: picked(&[CLOCK.get()]),
        shift,
        by: ClockReading::new(0, halves),
    })
}

fn scores(points: i32) -> Setup {
    Setup::Trigger(Trigger::Scored {
        score: points,
        side: Side::NONE,
    })
}

/// What somebody hears in so many cycles, but for boxes that light up.
fn hears(stage: &mut Stage, ear: &Ear, cycles: usize) -> Vec<Vec<String>> {
    let cycles = (0..cycles).map(|_| {
        cycle(&mut stage.room);
        without_boxes(ear)
    });
    cycles.collect()
}

fn without_boxes(ear: &Ear) -> Vec<String> {
    let lines = news(ear).into_iter().filter_map(|line| {
        let is_box = |word: &&str| word.len() == 4 && word.as_bytes()[2] == b'=';
        let words: Vec<&str> = line.split(' ').filter(|word| !is_box(word)).collect();
        (!words.is_empty()).then(|| words.join(" "))
    });
    lines.collect()
}

/// What somebody hears when somebody says a word, but for the word.
fn on_word(stage: &mut Stage, visit: VisitId, ear: &Ear, word: &str) -> Vec<String> {
    ear.take();
    stage.say(visit, word);
    let mut heard = without_boxes(ear);
    heard.retain(|line| !line.contains(&format!(" says {word}")));
    heard
}

#[test]
fn a_box_puts_people_in_a_team_and_takes_them_out() {
    let leaves = plays(Play::Discharge {
        users: UserSource::Trigger,
        is_for_all: false,
    });
    let mut stage = Stage::around(
        vec![clock("30\t30")],
        &[
            &[says("red"), enlists("RED", Choice::Chosen)],
            &[says("blue"), enlists("BLUE", Choice::Chosen)],
            &[says("out"), leaves],
        ],
    );
    let (one, ear) = enter(&mut stage.room, 2);
    let mut on = |word| on_word(&mut stage, one, &ear, word);
    assert_eq!(on("red"), ["0 wears 223", "you play"]);
    assert_eq!(on("red"), NOTHING, "that is their team already");
    let changes = ["you play no more", "0 wears 0", "0 wears 224", "you play"];
    assert_eq!(on("blue"), changes);
    assert_eq!(on("out"), ["you play no more", "0 wears 0"]);
    assert_eq!(on("out"), ["you play no more"], "they are told anyway");
}

#[test]
fn people_go_to_the_first_team_with_the_fewest_in_it() {
    let mut stage = Stage::around(
        Vec::new(),
        &[&[says("join"), enlists("YELLOW", Choice::Smallest)]],
    );
    let effects = (2..7).map(|number| {
        let (one, ear) = enter(&mut stage.room, number);
        let heard = on_word(&mut stage, one, &ear, "join");
        let effect = heard.first().and_then(|line| line.rsplit(' ').next());
        effect.unwrap().to_owned()
    });
    let effects: Vec<_> = effects.collect();
    let (red, green, blue, yellow) = ("223", "226", "224", "225");
    assert_eq!(effects, [red, green, blue, yellow, red]);
}

#[test]
fn points_can_be_had_so_often_in_a_round_and_again_in_the_next() {
    let mut stage = Stage::around(
        vec![clock("30\t30")],
        &[
            &[says("red"), enlists("RED", Choice::Chosen)],
            &[says("give"), rewards(5, 1)],
            &[scores(5), effect(tells("five"))],
        ],
    );
    let (one, ear) = enter(&mut stage.room, 2);
    let (owner, _) = stage.enter_owner();
    on_word(&mut stage, one, &ear, "red");
    for _ in 0..2 {
        use_clock(&mut stage.room, owner, START);
        // Rounds are told apart by the second they began in.
        hears(&mut stage, &ear, 3);
        let heard = on_word(&mut stage, one, &ear, "give");
        assert_eq!(heard, ["0 whispers five"]);
        assert_eq!(on_word(&mut stage, one, &ear, "give"), NOTHING);

        // Standing still, it is set to another time, and that ends the round.
        use_clock(&mut stage.room, owner, START);
        use_clock(&mut stage.room, owner, SET);
        let [round] = &results(&stage.pages)[..] else {
            panic!("one round is written down");
        };
        let scores = round.scores.iter().map(|score| (score.user, score.score));
        assert_eq!(scores.collect::<Vec<_>>(), [(2, 5)]);
    }
}

#[test]
fn points_of_a_team_are_its_own_and_reach_no_score() {
    let gives = plays(Play::RewardTeam {
        reward: Reward {
            points: 5,
            is_taken: false,
            times: 0,
        },
        side: side("RED"),
    });
    let has_five = wants(
        false,
        Check::Game(GameCheck::Contest(Contest {
            side: side("RED"),
            is: Standing::Score {
                comparison: Comparison::Equal,
                points: 5,
            },
            users: UserSource::Trigger,
            quantifier: Quantifier::All,
        })),
    );
    let banzai = plays(Play::Enlist(Enlisting {
        sport: Sport::Banzai,
        ..Enlisting::default()
    }));
    let mut stage = Stage::around(
        vec![clock("30\t30")],
        &[
            &[says("red"), banzai],
            &[says("give"), gives],
            &[scores(5), effect(tells("five"))],
            &[says("ask"), has_five, effect(tells("it has"))],
        ],
    );
    let (one, ear) = enter(&mut stage.room, 2);
    let (owner, _) = stage.enter_owner();
    on_word(&mut stage, one, &ear, "red");
    use_clock(&mut stage.room, owner, START);
    let mut on = |word| on_word(&mut stage, one, &ear, word);
    assert_eq!(on("ask"), NOTHING);
    assert_eq!(on("give"), NOTHING);
    assert_eq!(on("ask"), ["0 whispers it has"]);
}

#[test]
fn a_clock_that_wired_starts_counts_its_first_second_with_the_second_cycle_after() {
    let mut stage = Stage::around(
        vec![counter("0\t5999")],
        &[&[says("go"), orders(ClockOrder::Start)]],
    );
    let (one, ear) = enter(&mut stage.room, 2);
    cycle(&mut stage.room);
    assert_eq!(on_word(&mut stage, one, &ear, "go"), ["1=0"]);
    let (first, second) = (["item 1: 1"], ["item 1: 2"]);
    let beats: [&[&str]; 5] = [&[], &first, &[], &second, &[]];
    assert_eq!(hears(&mut stage, &ear, 5), beats);

    // Started anew, it goes by the second that was planned.
    assert_eq!(on_word(&mut stage, one, &ear, "go"), ["1=0"]);
    let beats: [&[&str]; 3] = [&first, &[], &second];
    assert_eq!(hears(&mut stage, &ear, 3), beats);
}

#[test]
fn a_clock_starts_from_what_wired_has_put_on_it_unless_it_has_run_since_it_was_set_back() {
    let mut stage = Stage::around(
        vec![counter("0\t5999")],
        &[
            &[says("ten"), shifts(ClockShift::To, 21)],
            &[says("go"), orders(ClockOrder::Start)],
            &[says("stop"), orders(ClockOrder::Stop)],
            &[says("back"), orders(ClockOrder::Reset)],
        ],
    );
    let (one, ear) = enter(&mut stage.room, 2);
    cycle(&mut stage.room);
    let mut shows = |words: [&str; 3]| {
        let shown = words.map(|word| {
            let shown = on_word(&mut stage, one, &ear, word);
            // The first second is over by the second cycle.
            hears(&mut stage, &ear, 2);
            shown.join(" ")
        });
        shown.join(" ")
    };
    assert_eq!(shows(["ten", "go", "stop"]), "1=10 1=10 1=11");
    assert_eq!(shows(["ten", "go", "back"]), "1=10 1=0 1=0", "it has run");
    assert_eq!(shows(["ten", "go", "stop"]), "1=10 1=10 1=11");
}

#[test]
fn what_several_boxes_put_on_a_clock_is_shown_once() {
    let mut stage = Stage::around(
        vec![counter("0\t5999")],
        &[&[
            says("set"),
            shifts(ClockShift::More, 8),
            shifts(ClockShift::More, 3),
        ]],
    );
    let (one, ear) = enter(&mut stage.room, 2);
    // Eleven half seconds are on it in the end, and it shows whole seconds.
    assert_eq!(on_word(&mut stage, one, &ear, "set"), ["1=5"]);
}

#[test]
fn the_time_on_a_clock_is_not_a_state_that_wired_compares_or_puts_back() {
    let saved = Snapshot {
        source: FurniSource::Picked,
        aspects: Aspects {
            state: true,
            ..Aspects::default()
        },
        quantifier: Quantifier::All,
        looks: vec![Looks {
            id: ItemId::new(CLOCK.get()),
            state: "30\t30".to_owned(),
            rotation: 2,
            square: (0, 2),
            z: 0.0,
            wall: None,
        }],
    };
    let is_like = wants(false, Check::Matches(saved.clone()));
    let mut stage = Stage::around(
        vec![clock("30\t30")],
        &[
            &[says("ask"), is_like, effect(tells("as it was"))],
            &[says("restore"), effect(Deed::Restore(saved))],
        ],
    );
    let (one, ear) = enter(&mut stage.room, 2);
    let (owner, _) = stage.enter_owner();
    use_clock(&mut stage.room, owner, START);
    hears(&mut stage, &ear, 4);
    let answer = on_word(&mut stage, one, &ear, "ask");
    assert_eq!(answer, ["0 whispers as it was"]);
    assert_eq!(on_word(&mut stage, one, &ear, "restore"), NOTHING);
    let goes_on = hears(&mut stage, &ear, 2).concat();
    assert_eq!(goes_on, ["item 1: 27"]);
}

fn result(has_won: bool) -> Setup {
    Setup::Trigger(Trigger::Result { has_won })
}

fn banzai(name: &str) -> Setup {
    plays(Play::Enlist(Enlisting {
        side: side(name),
        sport: Sport::Banzai,
        ..Enlisting::default()
    }))
}

fn leaves() -> Setup {
    plays(Play::Discharge {
        users: UserSource::Trigger,
        is_for_all: false,
    })
}

/// A gate of Battle Banzai and a tile of its field, beside the door.
const GATE: i32 = 2;
const TILE: i32 = 3;

fn gate() -> FloorItem {
    let id = ItemId::new(GATE);
    thing("battlebanzai_gate_red", id, at(2, 1), "0")
}

fn tile() -> FloorItem {
    let id = ItemId::new(TILE);
    thing("battlebanzai_tile", id, at(2, 1), "0")
}

#[test]
fn whoever_wired_takes_out_of_the_team_that_has_won_has_played_all_the_same() {
    let mut stage = Stage::around(
        vec![clock("30\t30")],
        &[
            &[says("red"), banzai("RED")],
            &[says("give"), rewards(5, 0)],
            &[result(true), leaves()],
        ],
    );
    let (one, ear) = enter(&mut stage.room, 2);
    let (owner, _) = stage.enter_owner();
    on_word(&mut stage, one, &ear, "red");
    use_clock(&mut stage.room, owner, START);
    hears(&mut stage, &ear, 4);
    on_word(&mut stage, one, &ear, "give");
    use_clock(&mut stage.room, owner, START);
    use_clock(&mut stage.room, owner, SET);
    let feats = stage.pages.take_feats();
    assert!(feats.contains(&"2 GamePlayed +1".to_owned()), "{feats:?}");
}

#[test]
fn whoever_comes_through_a_gate_is_in_its_team_by_the_time_that_is_noticed() {
    let on = Setup::Trigger(Trigger::WalksOn(picked(&[GATE])));
    let is_in = wants(
        false,
        Check::Game(GameCheck::Plays {
            side: side("RED"),
            users: UserSource::Trigger,
            quantifier: Quantifier::All,
            says_who: true,
        }),
    );
    let take = |is_fast| {
        effect(Deed::Teleport {
            picks: picked(&[GATE]),
            users: UserSource::Trigger,
            is_fast,
        })
    };
    for word in ["walk", "slow", "fast"] {
        let mut stage = Stage::around(
            vec![gate()],
            &[
                &[on.clone(), is_in.clone(), effect(tells("in red"))],
                &[says("slow"), take(false)],
                &[says("fast"), take(true)],
            ],
        );
        let (one, ear) = enter(&mut stage.room, 2);
        if word == "walk" {
            stage.room.apply(Command::Walk(one, at(2, 1)));
        } else {
            stage.say(one, word);
        }
        let mut heard = hears(&mut stage, &ear, 9).concat();
        heard.retain(|line| !line.starts_with("0 wears") && !line.contains("says"));
        let passing = ["you play", "item 2: 1", "0 whispers in red"];
        assert_eq!(heard, passing, "{word}");
    }
}

#[test]
fn wired_gives_points_to_whoever_plays_tag() {
    let ice = thing("icetag_field", ItemId::new(TILE), at(2, 1), "0");
    let mut blob = thing("wf_blob", ItemId::new(GATE), at(3, 1), "0");
    blob.z = 0.1;
    let definition = Arc::make_mut(&mut blob.item.definition);
    definition.allows_walking = true;
    definition.service.worth = Some(Worth::read("5,true"));
    let mut stage = Stage::around(
        vec![
            ice,
            thing("icetag_field", ItemId::new(9), at(3, 1), "0"),
            blob,
        ],
        &[&[scores(5), effect(tells("five"))]],
    );
    let (one, ear) = enter(&mut stage.room, 2);
    stage.room.apply(Command::Walk(one, at(3, 1)));
    let heard = hears(&mut stage, &ear, 5).concat();
    let scored = ["0 wears 46", "0 whispers five", "item 2: 1"];
    assert_eq!(heard, [&["you play", "0 wears 39"][..], &scored].concat());
}

#[test]
fn a_tile_is_of_the_team_somebody_is_in_once_wired_has_heard_of_the_points() {
    let first = Setup::Trigger(Trigger::Scored {
        score: 1,
        side: side("RED"),
    });
    let mut stage = Stage::around(
        vec![clock("30\t30"), tile()],
        &[&[says("red"), banzai("RED")], &[first, banzai("BLUE")]],
    );
    let (one, ear) = enter(&mut stage.room, 2);
    let (owner, _) = stage.enter_owner();
    on_word(&mut stage, one, &ear, "red");
    use_clock(&mut stage.room, owner, START);
    for square in [(2, 1), (1, 1), (2, 1), (1, 1), (2, 1)] {
        walk(&mut stage.room, one, &[square]);
    }
    let heard = news(&ear);
    let tile: Vec<_> = heard
        .iter()
        .filter(|line| line.starts_with("item 3"))
        .collect();
    assert_eq!(tile, ["item 3 is 1", "item 3: 3", "item 3: 4", "item 3: 5"]);
    assert!(
        heard.contains(&"0 wears 35".to_owned()),
        "they are blue: {heard:?}"
    );
    assert_eq!(stage.pages.take_feats(), ["2 BattleBallTilesLocked +1"]);
}

#[test]
fn a_clock_that_is_picked_up_is_not_found_by_what_comes_of_the_end_of_the_round() {
    let found = Setup::Selector(Selector {
        narrows: false,
        inverts: false,
        seeks: Sought::FurniIn(Area {
            x: 0,
            y: 0,
            width: 9,
            height: 9,
        }),
    });
    let starts = plays(Play::OrderClock {
        picks: Picks {
            source: FurniSource::Selector,
            items: Vec::new(),
        },
        order: ClockOrder::Start,
    });
    let lamp = piece(LAMP, "default", 3, at(3, 1), 0.0);
    let mut clock = clock("30\t30");
    clock.item.id = ItemId::new(LAMP + 1);
    let mut stage = Stage::around(
        vec![clock, lamp],
        &[
            &[says("red"), enlists("RED", Choice::Chosen)],
            &[says("give"), rewards(5, 0)],
            &[result(true), found, starts],
            &[
                Setup::Trigger(Trigger::Round { is_over: false }),
                toggles(&[LAMP]),
            ],
        ],
    );
    let (one, ear) = enter(&mut stage.room, 2);
    let (owner, _) = stage.enter_owner();
    on_word(&mut stage, one, &ear, "red");
    let id = ItemId::new(LAMP + 1);
    stage.room.apply(Command::UseAt(owner, id, START));
    hears(&mut stage, &ear, 4);
    on_word(&mut stage, one, &ear, "give");
    stage.room.apply(Command::PickUp(owner, id));
    assert_eq!(hears(&mut stage, &ear, 5).concat(), ["picked up 2"]);
    let [round] = &results(&stage.pages)[..] else {
        panic!("one round is written down, and no other has begun");
    };
    assert_eq!(round.scores.len(), 1);
}

#[test]
fn what_a_clock_was_recorded_with_by_the_emulator_still_counts() {
    let toggled = |state: &str| {
        Setup::Trigger(Trigger::Toggled(Watch {
            only_saved: true,
            source: FurniSource::Picked,
            states: vec![(CLOCK, state.to_owned())],
        }))
    };
    let mut stage = Stage::around(
        vec![clock("30\t30")],
        &[
            &[toggled("30\t0"), effect(tells("the same"))],
            &[toggled("60\t0"), effect(tells("another"))],
        ],
    );
    let (owner, ear) = stage.enter_owner();
    use_clock(&mut stage.room, owner, START);
    let heard = hears(&mut stage, &ear, 1).concat();
    assert_eq!(heard, ["item 1: 30", "0 whispers the same"]);
}

#[test]
fn a_room_that_is_taken_away_sets_its_clocks_back_and_writes_down_what_was_scored() {
    let mut stage = Stage::around(
        vec![counter("0\t5999")],
        &[
            &[says("red"), enlists("RED", Choice::Chosen)],
            &[says("go"), orders(ClockOrder::Start)],
            &[says("give"), rewards(5, 0)],
            &[says("halt"), orders(ClockOrder::Pause)],
        ],
    );
    let (one, ear) = enter(&mut stage.room, 2);
    for word in ["red", "go", "give", "halt"] {
        on_word(&mut stage, one, &ear, word);
        hears(&mut stage, &ear, 4);
    }
    let Stage { room, pages } = stage;
    pages.take_all();
    drop(room);
    let [Entry::Scored(round), Entry::Changed(clock)] = &pages.take_all()[..] else {
        panic!("a round, and a clock");
    };
    let scores = round.scores.iter().map(|score| (score.user, score.score));
    assert_eq!(scores.collect::<Vec<_>>(), [(2, 5)]);
    assert_eq!(clock.state, "0\t5999");
}

#[test]
fn what_comes_of_somebody_going_out_by_the_door_waits_as_long_as_it_says() {
    let lamp = piece(LAMP, "default", 3, at(3, 1), 0.0);
    let mut stage = Stage::around(
        vec![lamp],
        &[&[
            Setup::Trigger(Trigger::Leaves(String::new())),
            after(2, toggle(&[LAMP])),
        ]],
    );
    let (other, ear) = enter(&mut stage.room, 3);
    walk(&mut stage.room, other, &[(1, 1), (2, 2)]);
    let (one, _) = enter(&mut stage.room, 2);
    walk(&mut stage.room, one, &[(1, 1)]);
    ear.take();
    stage.room.apply(Command::Walk(one, at(0, 1)));
    let beats: [&[&str]; 4] = [&[], &["removed 1"], &[], &["item 1 is 1"]];
    assert_eq!(hears(&mut stage, &ear, 4), beats);
}

#[test]
fn a_stack_that_goes_off_by_time_is_told_of_at_once_whatever_comes_of_it_meanwhile() {
    let every = Setup::Trigger(Trigger::Every(Beat::Normal, 1_000));
    let lamp = |id| piece(id, "default", 3, at(3, 1), 0.0);
    let began = Setup::Trigger(Trigger::Round { is_over: false });
    let mut stage = Stage::around(
        vec![counter("0\t5999"), lamp(2), lamp(3)],
        &[
            &[
                every,
                toggles(&[2]),
                orders(ClockOrder::Start),
                toggles(&[3]),
            ],
            &[began, toggles(&[2])],
        ],
    );
    let (_, ear) = enter(&mut stage.room, 2);
    let beats: [&[&str]; 4] = [&[], &["2=2 1=0 3=1"], &[], &["2=1 1=0 3=2", "item 1: 1"]];
    assert_eq!(hears(&mut stage, &ear, 4), beats);
}

#[test]
fn whoever_is_taken_to_two_places_goes_through_a_gate_once() {
    let take = |id| {
        effect(Deed::Teleport {
            picks: picked(&[id]),
            users: UserSource::Trigger,
            is_fast: false,
        })
    };
    let lamp = piece(LAMP, "default", 3, at(3, 1), 0.0);
    let stacks: [&[Setup]; 2] = [&[says("lamp"), take(LAMP)], &[says("gate"), take(GATE)]];
    let mut stage = Stage::around(vec![gate(), lamp], &stacks);
    let (one, ear) = enter(&mut stage.room, 2);
    stage.say(one, "lamp");
    stage.say(one, "gate");
    let mut heard = hears(&mut stage, &ear, 12).concat();
    heard.retain(|line| line.contains("play"));
    assert_eq!(heard, ["you play"]);
}

#[test]
fn whoever_is_taken_at_once_to_the_gate_they_are_on_goes_through_it_again() {
    let take = effect(Deed::Teleport {
        picks: picked(&[GATE]),
        users: UserSource::Trigger,
        is_fast: true,
    });
    let mut stage = Stage::around(vec![gate()], &[&[says("go"), take]]);
    let (one, ear) = enter(&mut stage.room, 2);
    walk(&mut stage.room, one, &[(1, 1), (2, 1)]);
    ear.take();
    stage.say(one, "go");
    let heard = hears(&mut stage, &ear, 6).concat();
    assert!(heard.contains(&"you play no more".to_owned()), "{heard:?}");
}

#[test]
fn what_comes_of_somebody_going_out_in_a_late_cycle_waits_as_long() {
    let lamp = piece(LAMP, "default", 3, at(3, 1), 0.0);
    let leaves = Setup::Trigger(Trigger::Leaves(String::new()));
    let mut stage = Stage::around(vec![lamp], &[&[leaves, after(2, toggle(&[LAMP]))]]);
    let (other, ear) = enter(&mut stage.room, 3);
    walk(&mut stage.room, other, &[(1, 1), (2, 2)]);
    let (one, _) = enter(&mut stage.room, 2);
    walk(&mut stage.room, one, &[(1, 1)]);
    stage.room.apply(Command::Walk(one, at(0, 1)));
    cycle(&mut stage.room);
    ear.take();
    let late = Tick {
        count: 0,
        skipped: 3,
    };
    stage.room.tick(late);
    assert_eq!(without_boxes(&ear), ["removed 1"]);
    let beats: [&[&str]; 2] = [&[], &["item 1 is 1"]];
    assert_eq!(hears(&mut stage, &ear, 2), beats);
}
