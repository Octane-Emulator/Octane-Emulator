//! What messages have written into them, what is caught of what people say, and what is worked out of
//! variables.

use polaris_game::furniture::wired::{
    Beat, Calendar, Captions, Catcher, Deed, Extra, Holder, Insert, Keyword, Ladder, Lasting,
    Levels, Maker, Matching, Message, Moments, Occasion, Operand, Operation, Origins, Selector,
    Setup, Sought, Subject, Trigger, UserSource, Variable, VariableWatch, Written,
};
use polaris_game::{Command, Held, ItemId, Keeper, VisitId};
use polaris_runtime::Room as _;

use super::super::stage::{Ear, arrival, enter};
use super::{CARPET, LAMP, Stage, calls, effect, news, picked, says, tells, toggles};

/// The box that makes the variable: the first of the first stack.
const POINTS: i32 = 10;

/// The level somebody gets to with those points, and the points themselves, as something worked out of them.
const LEVEL: i32 = 700_000_161;
const COUNTED: i32 = 700_000_162;

/// When the rooms opened, in thousandths of a second since 1970: on a Friday.
const OPENED: i64 = 1_800_000_000_000;

fn makes(of: Holder) -> Setup {
    Setup::Maker(Maker {
        table: None,
        of,
        name: "points".to_owned(),
        has_value: true,
        lasts: if of == Holder::Context {
            Lasting::Visit
        } else {
            Lasting::Always
        },
    })
}

fn of(holder: Holder, id: i32) -> Subject {
    Subject {
        cell: None,
        variable: Some(Variable::Made(ItemId::new(id))),
        holder,
        furni: picked(&[LAMP]),
        users: UserSource::Trigger,
    }
}

fn changes(what: Subject, operation: Operation, number: i32) -> Setup {
    effect(Deed::Change {
        what,
        operation,
        by: Operand {
            number,
            ..Operand::default()
        },
    })
}

fn gives(what: Subject, number: i32) -> Setup {
    effect(Deed::Give {
        what,
        number: Operand {
            number,
            ..Operand::default()
        },
        replaces: false,
    })
}

/// Has something stand for a name in messages.
fn writes(name: &str, what: Written) -> Setup {
    Setup::Extra(Extra::Insert(Insert {
        name: name.to_owned(),
        what,
        is_every: true,
        between: "+".to_owned(),
    }))
}

fn writes_number(name: &str, what: Subject) -> Setup {
    let in_words = true;
    writes(name, Written::Number { what, in_words })
}

fn calls_numbers(text: &str) -> Setup {
    Setup::Extra(Extra::Captions(Captions::new(text, 0)))
}

/// Three levels, each of which takes ten points more.
fn has_levels() -> Setup {
    let ladder = Ladder {
        step: 10,
        most: 3,
        ..Ladder::default()
    };
    Setup::Extra(Extra::Levels(Levels::new(ladder, u8::MAX)))
}

fn stage(stacks: &[&[Setup]]) -> Stage {
    let mut stage = Stage::with(stacks);
    stage.room = stage.room.with_variables([], OPENED);
    stage
}

/// What somebody reads when they say something.
fn reads(stage: &mut Stage, visit: VisitId, text: &str, ear: &Ear) -> Vec<String> {
    stage.ticks(2, ear);
    stage.say(visit, text);
    let heard = news(ear).into_iter();
    let whispers = heard.filter_map(|line| line.strip_prefix("0 whispers ").map(str::to_owned));
    whispers.collect()
}

#[test]
fn a_message_has_names_written_into_it() {
    let furni = picked(&[LAMP, CARPET]);
    let mut stage = stage(&[&[
        says("go"),
        writes("who", Written::People(UserSource::Trigger)),
        writes("what", Written::Furni(furni)),
        effect(tells("$(who): $(what)  $(else) $(trigger_text)")),
    ]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    let read = reads(&mut stage, visit, "go", &ear);
    assert_eq!(read, ["user 2: Thing 1+Thing 2\u{a0}\u{a0}$(else) go"]);
}

#[test]
fn numbers_that_are_there_by_themselves_are_told_in_words_if_they_have_any() {
    let of = |holder, name: &str| Subject {
        variable: Some(Variable::BuiltIn(name.into())),
        holder,
        ..Subject::default()
    };
    let day = || of(Holder::Room, "@current_time.day_of_week");
    let mut stage = stage(&[&[
        says("go"),
        writes_number("way", of(Holder::User, "@direction")),
        writes_number("day", day()),
        writes(
            "number",
            Written::Number {
                what: day(),
                in_words: false,
            },
        ),
        effect(tells("$(way) $(day) $(number)")),
    ]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    assert_eq!(reads(&mut stage, visit, "go", &ear), ["E Friday 5"]);
}

#[test]
fn what_stands_for_a_name_goes_along_with_a_call() {
    let who = || writes("who", Written::People(UserSource::Trigger));
    let mut stage = stage(&[
        &[says("go"), who(), calls(&[20, 30], false)],
        &[says("never"), effect(tells("first $(who)"))],
        &[
            says("never"),
            writes("who", Written::Furni(picked(&[LAMP]))),
            effect(tells("second $(who)")),
        ],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    let read = reads(&mut stage, visit, "go", &ear);
    assert_eq!(
        read,
        ["first user 2", "second Thing 1"],
        "its own comes first"
    );
}

#[test]
fn a_message_about_whoever_did_it_is_not_shown_if_nobody_did() {
    let says_when_time_has_come = |who| {
        let message = Message {
            text: "it is $(who)".to_owned(),
            users: UserSource::Selector,
            ..Message::default()
        };
        let mut stage = stage(&[&[
            Setup::Trigger(Trigger::Every(Beat::Normal, 500)),
            Setup::Selector(Selector {
                narrows: false,
                inverts: false,
                seeks: Sought::Named("user 2".to_owned()),
            }),
            writes("who", Written::People(who)),
            effect(Deed::Say {
                message,
                is_negative: false,
            }),
        ]]);
        let (_, ear) = enter(&mut stage.room, 2);
        let heard = stage.ticks(3, &ear).concat();
        heard.iter().any(|line| line.contains("whispers"))
    };
    assert!(says_when_time_has_come(UserSource::Selector));
    assert!(!says_when_time_has_come(UserSource::Trigger));
}

#[test]
fn what_is_said_in_a_place_is_a_variable() {
    let price = || of(Holder::Context, POINTS);
    let mut stage = stage(&[
        &[
            makes(Holder::Context),
            calls_numbers("1=one\n2=two\n_=many"),
        ],
        &[
            Setup::Trigger(Trigger::Says(Keyword {
                key: "buy #(n)".to_owned(),
                matching: Matching::Whole,
                ..Keyword::default()
            })),
            Setup::Extra(Extra::Catch(Catcher {
                name: "N".to_owned(),
                variable: Some(ItemId::new(POINTS)),
                in_words: true,
            })),
            changes(price(), Operation::Add, 1),
            writes_number("n", price()),
            effect(tells("$(n)")),
        ],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    assert_eq!(reads(&mut stage, visit, "Buy ONE", &ear), ["two"]);
    assert_eq!(reads(&mut stage, visit, "buy two", &ear), ["many"]);
    let none: [&str; 0] = [];
    assert_eq!(reads(&mut stage, visit, "buy three", &ear), none);
    assert_eq!(reads(&mut stage, visit, "buy", &ear), none);
}

#[test]
fn points_get_somebody_to_levels() {
    let raised = [Moments::SET, Moments::RAISED].map(|moment| (moment, true));
    let mut stage = stage(&[
        &[makes(Holder::User), has_levels()],
        &[
            says("more"),
            changes(of(Holder::User, POINTS), Operation::Add, 7),
            writes_number("level", of(Holder::User, LEVEL)),
            effect(tells("level $(level)")),
        ],
        &[
            Setup::Trigger(Trigger::Varied(VariableWatch {
                variable: of(Holder::User, LEVEL).variable,
                holder: Holder::User,
                moments: Moments::of(&raised),
                origins: Origins::ANY,
                ..VariableWatch::default()
            })),
            toggles(&[LAMP]),
        ],
        &[says("start"), gives(of(Holder::User, POINTS), 0)],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    reads(&mut stage, visit, "start", &ear);
    let mut more = || {
        stage.ticks(2, &ear);
        stage.say(visit, "more");
        let heard = news(&ear).join(" ");
        let level = heard.split("level ").nth(1).and_then(|rest| rest.get(..1));
        (level.map(str::to_owned), heard.contains(" 30="))
    };
    let told = |level: &str, is_new| (Some(level.to_owned()), is_new);
    // The number is only changed once all of the stack has gone off, message included.
    assert_eq!(more(), told("1", false));
    assert_eq!(more(), told("1", true));
    assert_eq!(more(), told("2", true));
    assert_eq!(more(), told("3", false));
}

#[test]
fn setting_what_is_worked_out_sets_what_it_is_worked_out_of() {
    let mut stage = stage(&[
        &[makes(Holder::User), has_levels()],
        &[says("start"), gives(of(Holder::User, POINTS), 3)],
        &[
            says("set"),
            changes(of(Holder::User, COUNTED), Operation::Set, 500),
            changes(of(Holder::User, LEVEL), Operation::Set, 1),
        ],
        &[
            says("ask"),
            writes_number("n", of(Holder::User, POINTS)),
            effect(tells("$(n)")),
        ],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    assert_eq!(reads(&mut stage, visit, "ask", &ear), ["null"]);
    reads(&mut stage, visit, "set", &ear);
    assert_eq!(
        reads(&mut stage, visit, "ask", &ear),
        ["null"],
        "it is not given"
    );
    reads(&mut stage, visit, "start", &ear);
    reads(&mut stage, visit, "set", &ear);
    assert_eq!(
        reads(&mut stage, visit, "ask", &ear),
        ["20"],
        "no more than there is a level for"
    );
}

#[test]
fn a_variable_says_when_it_was_got() {
    /// The day of the week, among what the calendar says of a variable of somebody.
    const DAY: i32 = 1_500_000_000 + POINTS * 32 + 5;
    let days = 1 << 5;
    let mut stage = Stage::with(&[
        &[
            makes(Holder::User),
            Setup::Extra(Extra::Calendar(Calendar::new(Occasion::Got, days, 1))),
        ],
        &[
            says("ask"),
            writes_number("day", of(Holder::User, DAY)),
            effect(tells("$(day)")),
        ],
    ]);
    let held = Held {
        number: Some(1),
        since: 1_799_900_000,
        changed: 1_800_000_000,
    };
    let kept = (Keeper::Somebody(2), ItemId::new(POINTS), held);
    stage.room = stage.room.with_variables([kept], OPENED);
    let (visit, ear) = enter(&mut stage.room, 2);
    // It was a Thursday.
    assert_eq!(reads(&mut stage, visit, "ask", &ear), ["4"]);
}

#[test]
fn a_stack_goes_off_when_a_number_was_changed_later_than_before() {
    /// The minute it was last changed in, counted from 1970.
    const MINUTE: i32 = 1_500_000_000 + POINTS * 32 + 22;
    let later = [Moments::SET, Moments::RAISED].map(|moment| (moment, true));
    let mut stage = stage(&[
        &[
            makes(Holder::User),
            Setup::Extra(Extra::Calendar(Calendar::new(
                Occasion::Changed,
                1 << 22,
                1,
            ))),
        ],
        &[says("give"), gives(of(Holder::User, POINTS), 1)],
        &[
            says("more"),
            changes(of(Holder::User, POINTS), Operation::Add, 1),
        ],
        &[
            Setup::Trigger(Trigger::Varied(VariableWatch {
                variable: of(Holder::User, MINUTE).variable,
                holder: Holder::User,
                moments: Moments::of(&later),
                origins: Origins::ANY,
                ..VariableWatch::default()
            })),
            toggles(&[LAMP]),
        ],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "give");
    let mut is_later = |cycles| {
        stage.ticks(cycles, &ear);
        stage.say(visit, "more");
        news(&ear).join(" ").contains(" 40=")
    };
    assert!(!is_later(4), "it is still the same minute");
    assert!(is_later(120));
    assert!(!is_later(4));
}

#[test]
fn a_selector_that_has_looked_whether_a_line_is_heard_rests_when_the_stack_goes_off() {
    let hears = |is_hidden| {
        let word = Setup::Trigger(Trigger::Says(Keyword {
            key: "abra".to_owned(),
            matching: Matching::Whole,
            is_hidden,
            ..Keyword::default()
        }));
        let seeks = Sought::These(vec![ItemId::new(LAMP)]);
        let selector = Setup::Selector(Selector {
            narrows: false,
            inverts: false,
            seeks,
        });
        let mut stage = stage(&[&[word, selector, toggles(&[LAMP])]]);
        let (visit, ear) = enter(&mut stage.room, 2);
        stage.say(visit, "abra");
        news(&ear)
    };
    assert_eq!(hears(false), ["1=1 10=1 11=1 12=1", "0 says abra"]);
    assert_eq!(hears(true), ["1=1 10=1 12=1", "0 whispers abra"]);
}

#[test]
fn whoever_comes_in_is_told_that_messages_repeat_what_is_said() {
    let hears = |text: &str| {
        let mut stage = stage(&[&[says("go"), effect(tells(text))]]);
        let ear = Ear::default();
        let arrival = arrival(2, 2, &ear);
        stage.room.apply(Command::Enter(Box::new(arrival)));
        ear.take().contains(&"notice of wired.error".to_owned())
    };
    assert!(hears("you said $(trigger_text)"));
    assert!(!hears("you said it"));
}
