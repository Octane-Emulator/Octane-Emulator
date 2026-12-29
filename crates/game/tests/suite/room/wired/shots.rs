//! What variables say of furniture that has been thrown and is on its way.

use polaris_game::furniture::wired::{
    Area, Deed, Extra, FurniSource, Holder, Insert, Lift, LiftWay, Message, Moments, Origins,
    Picks, Selector, Setup, Sorts, Sought, Source, Surroundings, Throw, Trigger, UserSource,
    Variable, VariableWatch, Written,
};
use polaris_game::{Command, Direction, ItemId, Placement, VisitId};
use polaris_runtime::Room as _;

use super::super::stage::{Ear, at, enter, settle};
use super::facts::fact;
use super::{CARPET, LAMP, Stage, effect, news, picked, piece, says, tells};

/// The sort of whoever is a person, as selectors have it.
const PEOPLE: i32 = 1;

/// All that is told of a throw.
const ALL: i32 = 0b111_1111;

/// Where the lamp is thrown from: the farthest square of the last row, along which there is nothing else.
const FROM: (u16, u16) = (0, 2);

/// Whatever moves takes a second for each square, and variables say of it what the bits stand for.
fn throws(told: i32) -> Setup {
    const TAKES: i32 = 1_000;
    let numbers = [0, 0, 1, 0, TAKES, 0, 0, 0, 0, 0, 0, told];
    Setup::Extra(Extra::Throw(Throw::new(&numbers)))
}

/// Sends the lamp so many columns on.
fn shifts(columns: i8) -> Setup {
    effect(Deed::Shift {
        picks: picked(&[LAMP]),
        columns,
        rows: 0,
    })
}

fn built_in(name: &str) -> Variable {
    Variable::BuiltIn(format!("@projectile.animation.{name}"))
}

/// Has a number of the lamp stand for its name in messages.
fn writes(name: &str) -> Setup {
    let mut what = fact(Holder::Furni, "");
    what.variable = Some(built_in(name));
    Setup::Extra(Extra::Insert(Insert {
        name: name.to_owned(),
        what: Written::Number {
            what,
            in_words: false,
        },
        is_every: true,
        between: "+".to_owned(),
    }))
}

fn watches(name: &str, moments: &[Moments]) -> Setup {
    let moments: Vec<_> = moments.iter().map(|&moment| (moment, true)).collect();
    Setup::Trigger(Trigger::Varied(VariableWatch {
        variable: Some(built_in(name)),
        holder: Holder::Furni,
        moments: Moments::of(&moments),
        origins: Origins::ANY,
        ..VariableWatch::default()
    }))
}

/// Tells everybody. Nobody has had something thrown come past a square, and so a selector has to find them.
fn announces(text: &str) -> [Setup; 2] {
    let everybody = Setup::Selector(Selector {
        narrows: false,
        inverts: false,
        seeks: Sought::Sorts(Sorts::of(PEOPLE)),
    });
    let tells = effect(Deed::Say {
        message: Message {
            text: text.to_owned(),
            users: UserSource::Selector,
            ..Message::default()
        },
        is_negative: false,
    });
    [everybody, tells]
}

/// A room where the lamp is thrown two squares when somebody says `go`, over a carpet, and these stacks besides.
fn range(told: i32, others: &[&[Setup]]) -> (Stage, VisitId, Ear) {
    let throw = [says("go"), throws(told), shifts(2)];
    let stacks: Vec<&[Setup]> = [&throw[..]]
        .into_iter()
        .chain(others.iter().copied())
        .collect();
    let lamp = piece(LAMP, "default", 3, at(FROM.0, FROM.1), 0.0);
    let carpet = piece(CARPET, "default", 1, at(1, 2), 0.0);
    let mut stage = Stage::around(vec![lamp, carpet], &stacks);
    let (visit, ear) = enter(&mut stage.room, 2);
    (stage, visit, ear)
}

/// What is said since this was last asked.
fn said(heard: &[String]) -> Vec<String> {
    let said = heard
        .iter()
        .filter_map(|line| line.split_once(" whispers "));
    said.map(|(_, text)| text.to_owned()).collect()
}

/// What the lamp has of some variables, half a second after half a second, beginning as soon as it is thrown.
fn followed(stage: &mut Stage, visit: VisitId, ear: &Ear, cycles: usize) -> Vec<String> {
    stage.say(visit, "go");
    news(ear);
    let mut heard = Vec::new();
    for _ in 0..cycles {
        stage.say(visit, "where");
        heard.extend(said(&news(ear)));
        stage.ticks(1, ear);
    }
    heard
}

#[test]
fn a_piece_is_said_to_be_where_it_is_seen_to_be() {
    let asks = [
        says("where"),
        writes("position.x"),
        writes("tiles_travelled"),
        effect(tells("$(position.x) after $(tiles_travelled)")),
    ];
    let (mut stage, visit, ear) = range(ALL, &[&asks]);
    // What somebody does before the next cycle counts as done when that begins, throwing it as well as asking.
    let seen = followed(&mut stage, visit, &ear, 6);
    let told = [
        "0 after 0",
        "1 after 0",
        "1 after 1",
        "2 after 1",
        "2 after 2",
        "2 after 2",
    ];
    assert_eq!(seen, told);
}

#[test]
fn a_trigger_hears_of_each_square_and_of_the_end_and_nothing_as_it_is_thrown() {
    let raised = [Moments::GOT, Moments::SET, Moments::RAISED];
    let [all, count] = announces("$(tiles_travelled) behind it");
    let counts = [
        watches("tiles_travelled", &raised),
        writes("tiles_travelled"),
        all,
        count,
    ];
    let [all, end] = announces("it is there");
    let lost = [Moments::GOT, Moments::LOST];
    let ends = [watches("is_travelling", &lost), all, end];
    let (mut stage, visit, ear) = range(ALL, &[&counts, &ends]);
    stage.say(visit, "go");
    assert_eq!(said(&news(&ear)), [""; 0]);
    let told: Vec<_> = stage.ticks(6, &ear).iter().map(|told| said(told)).collect();
    let none: &[&str] = &[];
    let expected = [
        none,
        none,
        &["1 behind it"],
        none,
        &["2 behind it", "it is there"],
        none,
    ];
    assert_eq!(told, expected);

    // It is watched again when it is thrown once more, and not before it is.
    stage.say(visit, "go");
    news(&ear);
    let told = said(&stage.ticks(6, &ear).concat());
    assert_eq!(told, ["1 behind it", "2 behind it", "it is there"]);
}

#[test]
fn only_what_stood_on_the_way_as_it_was_thrown_is_met() {
    let asks = [
        says("where"),
        writes("user_collisions"),
        writes("furni_collisions"),
        effect(tells("$(user_collisions) and $(furni_collisions)")),
    ];
    let (mut stage, visit, ear) = range(ALL, &[&asks]);
    settle(&mut stage.room, visit, at(1, 2));
    // They are in the way of it, and so somebody else is as well who leaves before it has come by.
    let seen = followed(&mut stage, visit, &ear, 1);
    assert_eq!(seen, ["0 and 0"]);
    stage.room.apply(Command::Walk(visit, at(1, 1)));
    stage.ticks(2, &ear);
    stage.say(visit, "where");
    assert_eq!(said(&news(&ear)), ["1 and 1"]);
}

#[test]
fn an_extra_says_what_is_told_of_what_it_throws() {
    let square = 0b1_1000;
    let asks = [
        says("where"),
        writes("position"),
        writes("position.altitude"),
        effect(tells("$(position), $(position.altitude)")),
    ];
    let seen = |told| {
        let (mut stage, visit, ear) = range(told, &[&asks]);
        followed(&mut stage, visit, &ear, 5).pop().unwrap()
    };
    let there = (2 << 8) | 2;
    assert_eq!(seen(ALL), format!("{there}, 0"));
    assert_eq!(seen(square), format!("{there}, null"));
    assert_eq!(seen(0b1000), "null, null", "it takes both of a square");
}

#[test]
fn the_last_throw_is_known_until_the_piece_is_gone() {
    // Boxes forget what they have picked once that is gone, but they can still come upon it.
    let around = Setup::Selector(Selector {
        narrows: false,
        inverts: false,
        seeks: Sought::FurniIn(Area::new([0, 0, 3, 2])),
    });
    let mut column = fact(Holder::Furni, "");
    column.variable = Some(built_in("position.x"));
    column.furni = Picks {
        source: FurniSource::Selector,
        items: Vec::new(),
    };
    let shows = Setup::Extra(Extra::Insert(Insert {
        name: "x".to_owned(),
        what: Written::Number {
            what: column,
            in_words: false,
        },
        is_every: true,
        between: "+".to_owned(),
    }));
    let asks = [says("where"), around, shows, effect(tells("$(x)"))];
    let (mut stage, visit, ear) = range(ALL, &[&asks]);
    let asked = |stage: &mut Stage| {
        stage.ticks(10, &ear);
        stage.say(visit, "where");
        said(&news(&ear))
    };
    stage.say(visit, "go");
    let owner = stage.enter_owner().0;
    let lamp = ItemId::new(LAMP);
    let (square, way) = (at(1, 0), Direction::North);
    stage.room.apply(Command::Move(owner, lamp, square, way));
    assert_eq!(asked(&mut stage), ["2"], "whoever moves it throws nothing");
    stage.room.apply(Command::PickUp(owner, lamp));
    let again = Box::new(piece(LAMP, "default", 3, square, 0.0).item);
    let place = Placement::Floor(square, way);
    stage.room.apply(Command::Place(owner, again, place));
    assert_eq!(asked(&mut stage), ["null"]);
}

/// A square takes as long as the number of a variable is that whatever was clicked has.
fn takes_by(name: &str, others: &[i32]) -> Setup {
    let mut numbers = vec![0, 0, 1, 1, 100, 1];
    numbers.extend(others);
    let mut throw = Throw::new(&numbers);
    throw.time = Some(Variable::BuiltIn(name.to_owned()));
    Setup::Extra(Extra::Throw(throw))
}

/// How the lamp slides that a stack throws when somebody clicks a piece, with what stands on it.
fn slides(stage: &mut Stage, visit: VisitId, ear: &Ear, clicked: i32) -> Vec<String> {
    let click = Command::Click(visit, ItemId::new(clicked));
    stage.room.apply(click);
    let mut told = news(ear);
    told.retain(|line| line.starts_with("1 slides"));
    told
}

#[test]
fn all_that_a_stack_throws_takes_as_long_as_a_variable_says_once_the_first_has_landed() {
    // The number says where the lamp is: where it has come to by the first throw, though another takes it on from there.
    let click = Setup::Trigger(Trigger::Clicks(picked(&[LAMP])));
    let stack = [click, takes_by("@position", &[]), shifts(1), shifts(1)];
    let lamp = piece(LAMP, "default", 3, at(1, 2), 0.0);
    let mut stage = Stage::around(vec![lamp], &[&stack]);
    let (visit, ear) = enter(&mut stage.room, 2);
    let number = |column: i32| (column << 8) | 2;
    let first = format!("1 slides to 3,2 at 0.0 in {}", number(2));
    assert_eq!(slides(&mut stage, visit, &ear, LAMP), [first]);
    stage.ticks(1, &ear);
    let again = format!("1 slides to 4,2 at 0.0 in {}", number(4));
    assert_eq!(slides(&mut stage, visit, &ear, LAMP), [again]);
}

#[test]
fn what_stands_on_a_piece_has_gone_up_with_it_before_its_height_says_how_long_that_takes() {
    let click = Setup::Trigger(Trigger::Clicks(picked(&[CARPET])));
    let by_height = [0, 0, 1];
    let raises = effect(Deed::Raise {
        picks: picked(&[LAMP]),
        lift: Lift::new(LiftWay::Up, 200),
    });
    let stack = [click, takes_by("@altitude", &by_height), raises];
    let lamp = piece(LAMP, "default", 3, at(1, 2), 0.0);
    let carpet = piece(CARPET, "default", 1, at(1, 2), 0.1);
    let mut stage = Stage::around(vec![lamp, carpet], &[&stack]);
    let (visit, ear) = enter(&mut stage.room, 2);
    // It goes up two squares, at 210 thousandths of a second each, for the carpet is at 2.1 by then.
    let told = slides(&mut stage, visit, &ear, CARPET);
    let both = "1 slides to 1,2 at 2.0 in 420, 2 slides to 1,2 at 2.1 in 500";
    assert_eq!(told, [both]);
}

#[test]
fn nobody_has_thrown_anything_for_a_selector_to_look_around() {
    // It would find nothing around the lamp, and the stack would not go off.
    let around = Setup::Selector(Selector {
        narrows: false,
        inverts: false,
        seeks: Sought::FurniNear(Surroundings {
            around: Source::People(UserSource::Trigger),
            items: Vec::new(),
            root: (0, 0),
            squares: vec![(0, -1)],
        }),
    });
    let [all, end] = announces("it is there");
    let lost = watches("is_travelling", &[Moments::LOST]);
    let (mut stage, visit, ear) = range(ALL, &[&[lost, around, all, end]]);
    stage.say(visit, "go");
    news(&ear);
    let told = said(&stage.ticks(6, &ear).concat());
    assert_eq!(told, ["it is there"]);
}
