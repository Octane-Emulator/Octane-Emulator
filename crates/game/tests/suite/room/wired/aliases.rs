//! Variables that go by another name.

use polaris_game::furniture::wired::{
    Captions, Catcher, Deed, Echo, Extra, Family, Form, FurniSource, Having, Holder, Keyword,
    Ladder, Lasting, Levels, Maker, Matching, Moments, Operand, Operation, Order, Picks, Pointer,
    Rank, Ranking, Selector, Setup, Sought, Subject, Trigger, UserSource, Variable, VariableWatch,
};
use polaris_game::{Command, Entry, ItemId, Keeper, VariableEntry, VisitId, WiredCommand};
use polaris_runtime::Room as _;

use super::super::stage::{Ear, at, enter, settle};
use super::{CARPET, LAMP, Stage, after, effect, news, picked, says, tells};

/// The box that makes a variable of people, and what stands for it: the first boxes of the first stack.
const POINTS: i32 = 10;
const OTHER: i32 = 11;

/// The number of an occasion that says what a pointer stands for.
const CHOICE: i32 = 12;

const GUEST: Keeper = Keeper::Somebody(2);

const fn made(id: i32) -> Variable {
    Variable::Made(ItemId::new(id))
}

fn makes(of: Holder, name: &str) -> Setup {
    let lasts = match of {
        Holder::Context => Lasting::Visit,
        _ => Lasting::Always,
    };
    Setup::Maker(Maker {
        table: None,
        of,
        name: name.to_owned(),
        has_value: true,
        lasts,
    })
}

fn echoes(of: Holder, variable: Variable) -> Setup {
    Setup::Echo(Echo::new(of, "echo".to_owned(), Some(variable)))
}

/// One for a variable of people.
fn points() -> Setup {
    let by = Some(ItemId::new(CHOICE));
    Setup::Pointer(Pointer::new(Holder::User, "pointer".to_owned(), by))
}

fn of(holder: Holder, id: i32) -> Subject {
    Subject {
        cell: None,
        variable: Some(made(id)),
        holder,
        furni: picked(&[LAMP]),
        users: UserSource::Trigger,
    }
}

fn number(number: i32) -> Operand {
    Operand {
        number,
        ..Operand::default()
    }
}

fn gives(what: Subject, with: i32) -> Setup {
    effect(Deed::Give {
        what,
        number: number(with),
        replaces: true,
    })
}

fn adds(id: i32, by: i32) -> Deed {
    Deed::Change {
        what: of(Holder::User, id),
        operation: Operation::Add,
        by: number(by),
    }
}

fn watches(id: i32) -> Setup {
    Setup::Trigger(Trigger::Varied(VariableWatch {
        variable: Some(made(id)),
        holder: Holder::User,
        moments: Moments::ALL,
        ..VariableWatch::default()
    }))
}

/// What was written down of what the guest has, by the box that makes it.
fn noted(stage: &Stage) -> Vec<(i32, Option<i32>)> {
    let entries = stage.pages.take_all().into_iter();
    let noted = entries.filter_map(|entry| match entry {
        Entry::Variable(VariableEntry::Kept(GUEST, id, held)) => Some((id.get(), held.number)),
        Entry::Variable(VariableEntry::Lost(GUEST, id)) => Some((id.get(), None)),
        _ => None,
    });
    noted.collect()
}

/// What is read when somebody says something.
fn read(stage: &mut Stage, visit: VisitId, text: &str, ear: &Ear) -> Vec<String> {
    stage.say(visit, text);
    let whispers = news(ear)
        .into_iter()
        .filter(|line| line.contains("whispers"));
    whispers
        .map(|line| line.replace("0 whispers ", ""))
        .collect()
}

#[test]
fn what_is_done_to_an_echo_is_done_to_what_it_stands_for() {
    let mut stage = Stage::with(&[
        &[
            makes(Holder::User, "points"),
            echoes(Holder::User, made(POINTS)),
        ],
        &[says("get"), gives(of(Holder::User, OTHER), 5)],
        &[says("more"), effect(adds(OTHER, 2))],
        &[says("lose"), effect(Deed::Take(of(Holder::User, OTHER)))],
    ]);
    let (visit, _) = enter(&mut stage.room, 2);
    for (said, now) in [("get", Some(5)), ("more", Some(7)), ("lose", None)] {
        stage.say(visit, said);
        assert_eq!(noted(&stage), [(POINTS, now)], "{said}");
    }
}

#[test]
fn whoever_waits_for_an_echo_or_what_it_stands_for_hears_of_both() {
    for id in [OTHER, POINTS] {
        let mut stage = Stage::with(&[
            &[
                makes(Holder::User, "points"),
                echoes(Holder::User, made(POINTS)),
            ],
            &[says("echo"), gives(of(Holder::User, OTHER), 5)],
            &[says("points"), gives(of(Holder::User, POINTS), 6)],
            &[watches(id), effect(tells("changed"))],
        ]);
        let (visit, ear) = enter(&mut stage.room, 2);
        for said in ["echo", "points"] {
            let read = read(&mut stage, visit, said, &ear);
            assert_eq!(read, ["changed"], "{said} for {id}");
        }
    }
}

#[test]
fn an_echo_of_where_somebody_is_moves_them() {
    let column = Variable::BuiltIn("@position_x".to_owned());
    let mut stage = Stage::with(&[
        &[makes(Holder::User, "points"), echoes(Holder::User, column)],
        &[says("go"), effect(adds(OTHER, 2))],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    let news = news(&ear);
    assert!(news.iter().any(|line| line.contains(" to 2,")), "{news:?}");
}

#[test]
fn an_echo_puts_furniture_where_nobody_is() {
    let row = Variable::BuiltIn("@position_y".to_owned());
    let moves = |by| {
        effect(Deed::Change {
            what: of(Holder::Furni, OTHER),
            operation: Operation::Add,
            by: number(by),
        })
    };
    let mut stage = Stage::with(&[
        &[makes(Holder::User, "points"), echoes(Holder::Furni, row)],
        &[says("down"), moves(1)],
        &[says("up"), moves(-1)],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    let mut has_moved = |said| {
        stage.say(visit, said);
        news(&ear).contains(&"moved 1".to_owned())
    };
    assert!(has_moved("down"));
    assert!(has_moved("up"));

    settle(&mut stage.room, visit, at(2, 2));
    news(&ear);
    stage.say(visit, "down");
    assert!(!news(&ear).contains(&"moved 1".to_owned()));
}

#[test]
fn echoes_that_go_round_in_a_circle_are_nothing() {
    let mut stage = Stage::with(&[
        &[
            echoes(Holder::User, made(OTHER)),
            echoes(Holder::User, made(POINTS)),
        ],
        &[says("get"), gives(of(Holder::User, OTHER), 5)],
        &[says("more"), effect(adds(POINTS, 2))],
    ]);
    let (visit, _) = enter(&mut stage.room, 2);
    stage.say(visit, "get");
    stage.say(visit, "more");
    assert_eq!(noted(&stage), []);
}

/// The variable, a pointer to one of people, the number that says which that is, and a stack that goes by it.
fn pointing(choice: i32, does: Setup) -> Stage {
    Stage::with(&[
        &[
            makes(Holder::User, "points"),
            points(),
            makes(Holder::Context, "choice"),
        ],
        &[
            says("go"),
            gives(of(Holder::User, POINTS), 1),
            gives_choice(choice),
            does,
        ],
    ])
}

#[test]
fn a_pointer_stands_for_what_the_occasion_says() {
    let mut stage = pointing(POINTS, after(1, adds(OTHER, 4)));
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    assert_eq!(noted(&stage), [(POINTS, Some(1))]);
    stage.ticks(3, &ear);
    assert_eq!(noted(&stage), [(POINTS, Some(5))]);
}

#[test]
fn an_effect_that_does_not_wait_does_nothing_by_a_pointer() {
    let mut stage = pointing(POINTS, effect(adds(OTHER, 4)));
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    stage.ticks(3, &ear);
    assert_eq!(noted(&stage), [(POINTS, Some(1))]);
}

#[test]
fn a_pointer_to_nothing_or_to_itself_stands_for_nothing() {
    for choice in [OTHER, CHOICE, 999, 0, -POINTS] {
        let mut stage = pointing(choice, after(1, adds(OTHER, 4)));
        let (visit, ear) = enter(&mut stage.room, 2);
        stage.say(visit, "go");
        stage.ticks(3, &ear);
        assert_eq!(noted(&stage), [(POINTS, Some(1))], "{choice}");
    }
}

/// Whether the lamp is toggled by a stack that is called with the number of an occasion saying what a pointer for furniture
/// stands for. The lamp has five points, and the carpet nine.
fn is_toggled(choice: i32, by: Setup) -> bool {
    let gives = |id: i32, points: i32| {
        effect(Deed::Give {
            what: Subject {
                furni: picked(&[id]),
                ..of(Holder::Furni, POINTS)
            },
            number: number(points),
            replaces: true,
        })
    };
    let pointer = Pointer::new(
        Holder::Furni,
        "pointer".to_owned(),
        Some(ItemId::new(CHOICE)),
    );
    let all = Setup::Selector(Selector {
        narrows: false,
        inverts: false,
        seeks: Sought::These(vec![ItemId::new(LAMP), ItemId::new(CARPET)]),
    });
    let found = Deed::Toggle {
        picks: Picks {
            source: FurniSource::Selector,
            items: Vec::new(),
        },
        backwards: false,
    };
    let is_choosing = matches!(by, Setup::Selector(_));
    let called = if is_choosing {
        vec![says("called"), by, effect(found)]
    } else {
        vec![says("called"), all, by, effect(found)]
    };
    let mut stage = Stage::with(&[
        &[
            makes(Holder::Furni, "points"),
            Setup::Pointer(pointer),
            makes(Holder::Context, "choice"),
        ],
        &[says("get"), gives(LAMP, 5), gives(CARPET, 9)],
        &[
            says("go"),
            gives_choice(choice),
            after(
                1,
                Deed::Call {
                    picks: picked(&[40]),
                    is_negative: false,
                },
            ),
        ],
        &called,
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "get");
    stage.say(visit, "go");
    news(&ear);
    let told = stage.ticks(3, &ear).concat();
    told.contains(&"item 1 is 1".to_owned())
}

fn gives_choice(choice: i32) -> Setup {
    gives(of(Holder::Context, CHOICE), choice)
}

#[test]
fn boxes_choose_by_what_a_pointer_stands_for() {
    let having = |by_number| {
        Setup::Selector(Selector {
            narrows: false,
            inverts: false,
            seeks: Sought::Having(Having {
                of: Holder::Furni,
                variable: Some(made(OTHER)),
                by_number,
                order: Order::Below,
                with: number(6),
            }),
        })
    };
    let first = |rank| {
        Setup::Extra(Extra::Rank(Ranking {
            of: Holder::Furni,
            variable: Some(made(OTHER)),
            rank,
            amount: number(1),
        }))
    };
    assert!(is_toggled(POINTS, having(false)));
    assert!(is_toggled(POINTS, having(true)));
    assert!(is_toggled(POINTS, first(Rank::Lowest)));
    assert!(!is_toggled(POINTS, first(Rank::Highest)));
    // It stands for nothing, and so nothing has it.
    assert!(!is_toggled(999, having(false)));
}

#[test]
fn a_part_of_what_a_room_has_is_raised_and_never_got() {
    /// The points of the variable of the first box, by its levels.
    const PART: i32 = 900_000_000 + POINTS * 16 + 2;
    let hears = |moments: &[Moments]| {
        let moments: Vec<_> = moments.iter().map(|&moment| (moment, true)).collect();
        let watches = Setup::Trigger(Trigger::Varied(VariableWatch {
            holder: Holder::Room,
            moments: Moments::of(&moments),
            is_by_picks: true,
            items: vec![ItemId::new(OTHER)],
            ..VariableWatch::default()
        }));
        let ladder = Ladder {
            step: 10,
            most: 3,
            ..Ladder::default()
        };
        let adds = Deed::Change {
            what: of(Holder::Room, OTHER),
            operation: Operation::Add,
            by: number(5),
        };
        let mut stage = Stage::with(&[
            &[
                makes(Holder::Room, "points"),
                echoes(Holder::Room, made(PART)),
                Setup::Extra(Extra::Levels(Levels::new(ladder, u8::MAX))),
            ],
            &[says("go"), effect(adds)],
            &[watches, effect(tells("heard"))],
        ]);
        let (visit, ear) = enter(&mut stage.room, 2);
        stage.say(visit, "go");
        news(&ear)[0].contains("30=1")
    };
    assert!(hears(&[Moments::SET, Moments::RAISED]));
    assert!(!hears(&[Moments::GOT]));
}

#[test]
fn nothing_is_an_echo_of_what_goes_with_an_occasion() {
    let mut stage = Stage::with(&[
        &[
            makes(Holder::Context, "a.b"),
            echoes(Holder::Context, made(POINTS)),
        ],
        &[
            says("go"),
            gives(of(Holder::Context, OTHER), 5),
            effect(Deed::Take(of(Holder::Context, OTHER))),
        ],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    let told = news(&ear);
    assert!(
        !told[0].contains("10=") && !told[0].contains("11="),
        "{told:?}"
    );
}

#[test]
fn words_are_not_caught_for_a_pointer() {
    let catches = |variable: i32| {
        let mut stage = Stage::with(&[
            &[
                makes(Holder::Context, "choice"),
                Setup::Pointer(Pointer::new(
                    Holder::Context,
                    "pointer".to_owned(),
                    Some(ItemId::new(POINTS)),
                )),
                Setup::Extra(Extra::Captions(Captions::new("5=five", 0))),
            ],
            &[
                Setup::Trigger(Trigger::Says(Keyword {
                    key: "#(it)".to_owned(),
                    matching: Matching::Whole,
                    ..Keyword::default()
                })),
                Setup::Extra(Extra::Catch(Catcher {
                    name: "it".to_owned(),
                    variable: Some(ItemId::new(variable)),
                    in_words: true,
                })),
                effect(tells("caught")),
            ],
        ]);
        let (visit, ear) = enter(&mut stage.room, 2);
        read(&mut stage, visit, "five", &ear)
    };
    assert_eq!(catches(POINTS), ["caught"]);
    // It has no words for its numbers, whatever is beside it.
    assert_eq!(catches(OTHER), Vec::<String>::new());
}

/// What the owner is told who has a box be an echo of something.
fn set(boxes: &[Setup], variable: &str) -> String {
    let mut stage = Stage::with(&[boxes]);
    let (owner, ear) = stage.enter_owner();
    let form = Form {
        text: "tired".to_owned(),
        variables: vec![variable.to_owned()],
        ..Form::default()
    };
    let form = Some(Box::new(form));
    let set = WiredCommand::SetBox(owner, ItemId::new(OTHER), Family::Maker, form);
    stage.room.apply(Command::from(set));
    ear.take().remove(0)
}

#[test]
fn an_echo_needs_something_that_says_what_its_numbers_are_called() {
    let captions = || Setup::Extra(Extra::Captions(Captions::new("1=one", 0)));
    let unset = || Setup::Echo(Echo::unset());
    let invalid = "not set: wiredfurni.params.variables.validation.invalid_variable";
    let points = || makes(Holder::User, "points");
    assert_eq!(
        set(&[points(), unset(), captions()], "user:@position_x"),
        "set"
    );
    assert_eq!(set(&[points(), unset()], "user:@position_x"), invalid);
    // One that a box makes has a name of its own already.
    assert_eq!(set(&[points(), unset(), captions()], "user:10"), invalid);
}
