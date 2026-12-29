//! What people do with variables in the creator tools, and what they are told there.

use polaris_game::furniture::wired::{
    Deed, FurniSource, Holder, Lasting, Maker, Moments, Operand, Origins, Picks, Setup, Subject,
    Trigger, UserSource, Variable, VariableWatch,
};
use polaris_game::{
    ByHand, Change, Command, Entry, Face, Held, HolderQuery, ItemId, Keeper, PieceWish, SetNumber,
    ToolWish, Upkeep, VariableEntry, VisitId, WiredCommand, WiredPass,
};
use polaris_runtime::Room as _;

use super::super::stage::{Ear, arrival, at, enter, settle};
use super::super::{bots, pets};
use super::facts::colourful;
use super::{LAMP, OWNER, Stage, effect, news, says, tells, toggle};

/// The boxes that make the variables of people, of furniture and of the room.
const POINTS: i32 = 10;
const FUEL: i32 = 11;
const GOAL: i32 = 12;

const OPENED: i64 = 1_800_000_000_000;

/// Somebody who has points from before and is not there.
const AWAY: i32 = 77;

fn makes(of: Holder, name: &str, lasts: Lasting) -> Setup {
    Setup::Maker(Maker {
        table: None,
        of,
        name: name.to_owned(),
        has_value: true,
        lasts,
    })
}

/// The boxes that make variables, one for each sort of thing.
fn makers() -> [Setup; 3] {
    [
        makes(Holder::User, "points", Lasting::Always),
        makes(Holder::Furni, "fuel", Lasting::Always),
        makes(Holder::Room, "goal", Lasting::Always),
    ]
}

/// A trigger that waits for something to become of the points of somebody, by whoever does it.
fn watches(moment: Moments, origins: Origins) -> Setup {
    Setup::Trigger(Trigger::Varied(VariableWatch {
        variable: Some(Variable::Made(ItemId::new(POINTS))),
        holder: Holder::User,
        moments: Moments::of(&[(moment, true)]),
        origins,
        ..VariableWatch::default()
    }))
}

fn whispers(text: &str) -> Setup {
    effect(tells(text))
}

fn gives(number: i32) -> Setup {
    effect(Deed::Give {
        what: Subject {
            cell: None,
            variable: Some(Variable::Made(ItemId::new(POINTS))),
            holder: Holder::User,
            furni: Picks {
                source: FurniSource::Trigger,
                items: Vec::new(),
            },
            users: UserSource::Trigger,
        },
        number: Operand {
            number,
            ..Operand::default()
        },
        replaces: true,
    })
}

/// A room with those three variables and some stacks, in which somebody who is away has five points.
fn stage(stacks: &[&[Setup]]) -> Stage {
    let makers = makers();
    let all: Vec<&[Setup]> = [&makers[..]]
        .into_iter()
        .chain(stacks.iter().copied())
        .collect();
    let mut stage = Stage::with(&all);
    let held = Held {
        number: Some(5),
        since: 1_799_999_000,
        changed: 1_799_999_500,
    };
    let kept = [(Keeper::Somebody(AWAY), ItemId::new(POINTS), held)];
    stage.room = stage.room.with_variables(kept, OPENED);
    stage
}

fn wish(stage: &mut Stage, visit: VisitId, wish: ToolWish) {
    stage.room.apply(WiredCommand::Tool(visit, wish).into());
}

/// Has somebody type a number for what something has.
fn set(stage: &mut Stage, visit: VisitId, (sort, target): (i32, i32), variable: i32, number: i32) {
    let set = SetNumber {
        sort,
        target,
        variable,
        number,
        name: String::new(),
    };
    wish(stage, visit, ToolWish::Set(Some(Box::new(set))));
}

fn keep(stage: &mut Stage, visit: VisitId, what: Upkeep, target: i32, number: i32) {
    let by_hand = ByHand {
        what,
        sort: 0,
        target,
        variable: POINTS,
        number,
    };
    wish(stage, visit, ToolWish::Keep(Some(by_hand)));
}

/// What a client is told of what somebody has, once it asks.
fn has(stage: &mut Stage, visit: VisitId, ear: &Ear, unit: i32) -> Vec<String> {
    news(ear);
    wish(
        stage,
        visit,
        ToolWish::Inspect {
            sort: 1,
            number: unit,
        },
    );
    news(ear)
}

/// The same without what is there by itself.
fn made(told: &[String]) -> Vec<String> {
    let is_made = |word: &&str| !(word.starts_with(['@', '~', '-']) && word.contains('='));
    let made = |line: &String| {
        // The last of them has the comma.
        let line = line.replace(", picked for", " , picked for");
        let made: Vec<&str> = line.split(' ').filter(is_made).collect();
        made.join(" ").replace(" , picked for", ", picked for")
    };
    told.iter().map(made).collect()
}

/// Changes something about what somebody looks at, and says whether that could be and what it has then.
fn change(
    stage: &mut Stage,
    (visit, ear): (VisitId, &Ear),
    (sort, number): (i32, i32),
    variable: &str,
    (value, action): (i32, i32),
) -> (bool, String) {
    news(ear);
    let change = Change {
        sort,
        number,
        variable: variable.to_owned(),
        value,
        action,
    };
    wish(stage, visit, ToolWish::Change(Box::new(change)));
    let told = news(ear);
    let has = told.iter().find(|line| line.contains(", picked for "));
    let is_done = !told.contains(&"menu error 100".to_owned());
    (is_done, has.cloned().unwrap_or_default())
}

/// What was written down for good since last asked.
fn noted(stage: &Stage) -> Vec<VariableEntry> {
    let entries = stage.pages.take_all().into_iter();
    let variables = entries.filter_map(|entry| match entry {
        Entry::Variable(entry) => Some(entry),
        _ => None,
    });
    variables.collect()
}

#[test]
fn nobody_who_may_not_look_into_boxes_is_told_anything() {
    let mut stage = stage(&[]);
    let (guest, ear) = enter(&mut stage.room, 2);
    stage.ticks(2, &ear);
    news(&ear);
    let page = HolderQuery {
        variable: "user:10".to_owned(),
        page: 1,
        size: 50,
        order: 0,
        people: -1,
    };
    for asked in [
        ToolWish::ShowAll,
        ToolWish::Clear("user:10".to_owned()),
        ToolWish::ShowHolders("user:10".to_owned()),
        ToolWish::PageHolders(page),
        ToolWish::ShowKept(2),
        ToolWish::Inspect { sort: 1, number: 0 },
        ToolWish::Shift {
            unit: 0,
            to: (1, 1),
            way: 2,
        },
        ToolWish::ShowAgain(ItemId::new(POINTS)),
    ] {
        wish(&mut stage, guest, asked);
    }
    keep(&mut stage, guest, Upkeep::Give, 2, 3);
    set(&mut stage, guest, (3, 0), GOAL, 3);
    assert_eq!(news(&ear), [""; 0]);
    assert_eq!(ear.count_overviews(), 0);
    assert_eq!(noted(&stage), []);
}

#[test]
fn whoever_may_set_boxes_gives_changes_and_takes_what_somebody_has() {
    let mut stage = stage(&[]);
    let (owner, own) = stage.enter_owner();
    settle(&mut stage.room, owner, at(1, 0));
    enter(&mut stage.room, 2);
    assert_eq!(
        made(&has(&mut stage, owner, &own, 1)),
        ["unit 1 has, picked for []"]
    );
    keep(&mut stage, owner, Upkeep::Give, 2, 3);
    assert_eq!(
        made(&has(&mut stage, owner, &own, 1)),
        ["unit 1 has user:10=3, picked for []"]
    );
    set(&mut stage, owner, (0, 2), POINTS, 8);
    assert_eq!(
        made(&has(&mut stage, owner, &own, 1)),
        ["unit 1 has user:10=8, picked for []"]
    );
    keep(&mut stage, owner, Upkeep::Take, 2, 0);
    assert_eq!(
        made(&has(&mut stage, owner, &own, 1)),
        ["unit 1 has, picked for []"]
    );
    let entries = noted(&stage);
    assert!(
        matches!(
            entries[..],
            [
                VariableEntry::Kept(Keeper::Somebody(2), _, _),
                VariableEntry::Kept(Keeper::Somebody(2), _, _),
                VariableEntry::Lost(Keeper::Somebody(2), _),
            ]
        ),
        "{entries:?}"
    );
}

#[test]
fn a_piece_says_what_it_has_and_which_boxes_it_was_picked_for() {
    let mut stage = stage(&[&[says("go"), effect(toggle(&[LAMP]))]]);
    let (owner, own) = stage.enter_owner();
    set(&mut stage, owner, (1, LAMP), FUEL, 4);
    let ask = ToolWish::Inspect {
        sort: 0,
        number: LAMP,
    };
    news(&own);
    wish(&mut stage, owner, ask.clone());
    assert_eq!(
        made(&news(&own)),
        ["piece 1 has, picked for [21]"],
        "it has none to set"
    );
    wish(
        &mut stage,
        owner,
        ToolWish::Keep(Some(ByHand {
            what: Upkeep::Give,
            sort: 1,
            target: LAMP,
            variable: FUEL,
            number: 4,
        })),
    );
    wish(&mut stage, owner, ask);
    assert_eq!(
        made(&news(&own)),
        ["piece 1 has furni:11=4, picked for [21]"]
    );
    set(&mut stage, owner, (3, 0), GOAL, 9);
    let ask = ToolWish::Inspect {
        sort: -10,
        number: 0,
    };
    wish(&mut stage, owner, ask);
    assert_eq!(made(&news(&own)), ["the room has room:12=9, picked for []"]);
}

#[test]
fn triggers_tell_what_the_tools_change_from_what_boxes_do() {
    let mut stage = stage(&[
        &[
            watches(Moments::GOT, Origins::of(Origins::TOOLS.into())),
            whispers("by hand"),
        ],
        &[says("get"), gives(1)],
        &[
            watches(Moments::GOT, Origins::of(Origins::WIRED.into())),
            whispers("by boxes"),
        ],
    ]);
    let (owner, own) = stage.enter_owner();
    let heard = |ear: &Ear| {
        let lines = news(ear).into_iter();
        lines
            .filter(|line| line.contains("whispers"))
            .collect::<Vec<_>>()
    };
    keep(&mut stage, owner, Upkeep::Give, i32::from(OWNER), 3);
    assert_eq!(heard(&own), ["0 whispers by hand"]);
    keep(&mut stage, owner, Upkeep::Take, i32::from(OWNER), 0);
    stage.say(owner, "get");
    assert_eq!(heard(&own), ["0 whispers by boxes"]);
}

#[test]
fn whoever_may_look_is_told_of_all_variables_once_a_cycle_if_anything_has_changed() {
    let mut stage = stage(&[&[says("get"), gives(1)]]);
    let (owner, own) = stage.enter_owner();
    own.count_overviews();
    stage.ticks(1, &own);
    assert_eq!(own.count_overviews(), 1, "whoever comes in");
    stage.ticks(3, &own);
    assert_eq!(own.count_overviews(), 0);
    stage.say(owner, "get");
    stage.say(owner, "get");
    stage.ticks(1, &own);
    assert_eq!(own.count_overviews(), 1);
    // Whoever changes something is shown all of it at once.
    keep(&mut stage, owner, Upkeep::Give, i32::from(OWNER), 3);
    assert_eq!(own.count_overviews(), 1);
}

#[test]
fn a_variable_is_only_taken_from_everybody_by_whoever_has_its_box() {
    let mut stage = stage(&[]);
    let (visit, ear) = (VisitId::new(5), Ear::default());
    let mut guest = arrival(5, 5, &ear);
    guest.wired = WiredPass {
        may_look: true,
        may_set: polaris_game::Sway::Everything,
        is_unkickable: false,
        bounty: polaris_game::furniture::wired::Bounty::Nothing,
        is_testing: false,
        tries_out: false,
        owns_all: false,
    };
    stage.room.apply(Command::Enter(Box::new(guest)));
    settle(&mut stage.room, visit, at(1, 0));
    news(&ear);
    keep(&mut stage, visit, Upkeep::Clear, 0, 0);
    wish(&mut stage, visit, ToolWish::Clear("user:10".to_owned()));
    // Neither can they change what somebody has who is not there.
    keep(&mut stage, visit, Upkeep::Take, AWAY, 0);
    assert_eq!(news(&ear), ["menu error 7"; 3]);
    assert_eq!(noted(&stage), []);

    let (owner, _) = stage.enter_owner();
    wish(&mut stage, owner, ToolWish::Clear("user:10".to_owned()));
    let entries = noted(&stage);
    assert!(
        matches!(entries[..], [VariableEntry::Gone(id, Holder::User)] if id.get() == POINTS),
        "{entries:?}"
    );
}

#[test]
fn what_somebody_has_who_is_away_is_shown_once_the_hotel_has_said_who_that_is() {
    let mut stage = stage(&[&[watches(Moments::SET, Origins::ANY), whispers("changed")]]);
    let (owner, own) = stage.enter_owner();
    stage.pages.take_all();
    wish(&mut stage, owner, ToolWish::ShowKept(AWAY));
    assert_eq!(news(&own), [""; 0]);
    let asked = stage.pages.take_all();
    assert!(
        matches!(&asked[..], [Entry::FacesAsked(users)] if users[..] == [AWAY]),
        "{asked:?}"
    );
    let face = Face {
        user: AWAY,
        name: "Nina".to_owned(),
        figure: "hd-1".to_owned(),
    };
    stage.room.apply(WiredCommand::HearFaces(vec![face]).into());
    assert_eq!(
        news(&own),
        ["77 'Nina' 'hd-1' has for good user:10=5 at 1799999000,1799999500"]
    );

    let change = |variable: &str, number, action| ToolWish::SetKept {
        holder: AWAY,
        variable: variable.to_owned(),
        number,
        action,
    };
    wish(&mut stage, owner, change("user:10", 6, 0));
    let told = news(&own);
    assert_eq!(told[0], "changed for good: true");
    assert!(told[1].starts_with("77 'Nina' 'hd-1' has for good user:10=6 at 1799999000,18"));
    assert_eq!(
        told.len(),
        2,
        "no trigger hears of whoever is not there: {told:?}"
    );
    wish(&mut stage, owner, change("user:10", 6, 1));
    assert_eq!(news(&own)[0], "changed for good: false", "they have it");
    wish(&mut stage, owner, change("user:10", 0, 2));
    assert_eq!(
        news(&own),
        ["changed for good: true", "77 'Nina' 'hd-1' has for good"]
    );
    let entries = noted(&stage);
    assert!(
        matches!(
            entries[..],
            [
                VariableEntry::Kept(Keeper::Somebody(AWAY), _, _),
                VariableEntry::Lost(Keeper::Somebody(AWAY), _),
            ]
        ),
        "{entries:?}"
    );
}

#[test]
fn whoever_is_away_is_on_a_page_as_well_once_the_hotel_has_said_who_that_is() {
    let mut stage = stage(&[]);
    let (owner, own) = stage.enter_owner();
    keep(&mut stage, owner, Upkeep::Give, i32::from(OWNER), 3);
    news(&own);
    let page = HolderQuery {
        variable: "user:10".to_owned(),
        page: 1,
        size: 50,
        order: 0,
        people: -1,
    };
    let mut shown = |order, people| {
        let page = HolderQuery {
            order,
            people,
            ..page.clone()
        };
        wish(&mut stage, owner, ToolWish::PageHolders(page));
        if stage.pages.take_all().iter().any(is_asked_for) {
            assert_eq!(news(&own), [""; 0], "it waits for who that is");
            stage
                .room
                .apply(WiredCommand::HearFaces(vec![nina()]).into());
        }
        news(&own)
    };
    let both = "page 1 of user:10 by 50, 2 in all: 77 Nina=5 1 user 1=3";
    assert_eq!(shown(0, -1), [both], "the highest first");
    let nobody = "page 1 of user:10 by 50, 0 in all:";
    assert_eq!(shown(0, 4), [nobody]);
}

fn nina() -> Face {
    Face {
        user: AWAY,
        name: "Nina".to_owned(),
        figure: "hd-1".to_owned(),
    }
}

fn is_asked_for(entry: &Entry) -> bool {
    matches!(entry, Entry::FacesAsked(users) if users[..] == [AWAY])
}

#[test]
fn what_is_there_by_itself_is_shown_of_whatever_somebody_looks_at() {
    let mut stage = stage(&[]);
    let (owner, own) = stage.enter_owner();
    let mut looks = |sort, number| {
        news(&own);
        wish(&mut stage, owner, ToolWish::Inspect { sort, number });
        news(&own).concat()
    };
    let lamp = looks(0, LAMP);
    assert!(lamp.contains(" -180=1 "), "whose it is: {lamp}");
    assert!(lamp.contains(" @opacity=100"), "ours go by name: {lamp}");
    assert!(!lamp.contains("-2000="), "it does not move freely: {lamp}");
    let person = looks(1, 0);
    assert!(person.contains(" -200=0 "), "{person}");
    assert!(!person.contains(" -110="), "no piece: {person}");
    let room = looks(-10, 0);
    assert!(room.contains(" -301=1 "), "one is in it: {room}");
}

/// What the emulator's own test of the same asks.
#[test]
fn a_flag_is_given_once_and_taken_away() {
    let mut stage = stage(&[]);
    let (owner, own) = stage.enter_owner();
    settle(&mut stage.room, owner, at(1, 0));
    enter(&mut stage.room, 2);
    stage.pages.take_all();
    let by = (owner, &own);
    for (what, flag) in [((0, LAMP), "-2000"), ((1, 1), "-221")] {
        let shown = format!(" {flag}=");
        let (is_done, has) = change(&mut stage, by, what, flag, (1, 1));
        assert!(is_done && has.contains(&shown), "{has}");
        let (is_done, has) = change(&mut stage, by, what, flag, (1, 1));
        assert!(!is_done && has.contains(&shown), "it has it: {has}");
        let (is_done, has) = change(&mut stage, by, what, flag, (0, 2));
        assert!(is_done && !has.contains(&shown), "{has}");
        assert!(!change(&mut stage, by, what, flag, (0, 2)).0);
    }
    let entries = stage.pages.take_all();
    let rights = entries.iter().filter_map(|entry| match entry {
        Entry::Rights(user, has_rights) => Some((*user, *has_rights)),
        _ => None,
    });
    let rights: Vec<_> = rights.collect();
    assert_eq!(rights, [(2, true), (2, false)]);
}

/// This as well.
#[test]
fn what_cannot_be_changed_or_is_not_had_is_refused() {
    let mut stage = stage(&[]);
    let (owner, own) = stage.enter_owner();
    let by = (owner, &own);
    for (what, variable, action, why) in [
        ((0, LAMP), "-180", 0, "whose it is stays"),
        ((0, LAMP), "-110", 2, "no flag to take away"),
        ((0, 999), "-110", 0, "no such piece"),
        ((0, LAMP), "-221", 1, "that is of people"),
        ((1, 0), "-240", 0, "an empty hand has none"),
        ((-10, 0), "-300", 0, "that is as it is"),
        ((0, LAMP), "furni:11", 0, "it does not have it"),
        ((0, LAMP), "user:10", 1, "that is of people"),
        ((0, LAMP), "-110", 9, "nothing one can do"),
        ((0, LAMP), "nonsense", 0, "no variable"),
    ] {
        assert!(
            !change(&mut stage, by, what, variable, (1, action)).0,
            "{why}"
        );
    }
    let (guest, ear) = enter(&mut stage.room, 2);
    let by = (guest, &ear);
    assert!(!change(&mut stage, by, (0, LAMP), "furni:11", (1, 1)).0);
    assert_eq!(noted(&stage), []);
}

#[test]
fn what_a_box_makes_is_given_set_and_taken_of_what_somebody_looks_at() {
    let mut stage = stage(&[]);
    let (owner, own) = stage.enter_owner();
    let by = (owner, &own);
    for (what, variable) in [((0, LAMP), "furni:11"), ((1, 0), "user:10")] {
        let shows = |value| format!(" {variable}={value}");
        for (value, action, is_done, shown) in [
            (4, 0, false, None),
            (4, 1, true, Some(4)),
            (5, 1, false, Some(4)),
            (6, 0, true, Some(6)),
            (6, 0, true, Some(6)),
            (0, 2, true, None),
            (0, 2, false, None),
        ] {
            let (done, has) = change(&mut stage, by, what, variable, (value, action));
            assert_eq!(done, is_done, "{variable} {value} {action}");
            match shown {
                Some(value) => assert!(has.contains(&shows(value)), "{has}"),
                None => assert!(!has.contains(variable), "{has}"),
            }
        }
    }
    let goal = change(&mut stage, by, (-10, 0), "room:12", (9, 0));
    assert!(goal.0 && goal.1.contains(" room:12=9"), "{goal:?}");
}

#[test]
fn whose_a_pet_or_bot_is_goes_with_what_it_has_for_good() {
    let mut stage = stage(&[]);
    let mut bot = bots::bot(3);
    bot.owner.id = AWAY;
    let rex = pets::pet(6, OWNER);
    let there = stage.room.with_bots([bots::standing(bot, at(3, 3))]);
    stage.room = there.with_pets([pets::standing(rex, at(2, 3))]);
    let (owner, own) = stage.enter_owner();
    stage.pages.take_all();
    news(&own);
    let (rex, bot) = (-12, -7);
    keep(&mut stage, owner, Upkeep::Give, rex, 3);
    news(&own);
    wish(&mut stage, owner, ToolWish::ShowKept(rex));
    let told = news(&own).concat();
    assert!(
        told.starts_with("-12 'pet 6' '12 1 FFFFFF' of 1 'user 1' 'hd-")
            && told.contains("user:10=3"),
        "{told}"
    );
    wish(&mut stage, owner, ToolWish::ShowKept(bot));
    assert_eq!(news(&own), [""; 0]);
    assert!(stage.pages.take_all().iter().any(is_asked_for));
    stage
        .room
        .apply(WiredCommand::HearFaces(vec![nina()]).into());
    let told = news(&own);
    assert_eq!(
        told,
        ["-7 'bot 3' 'hd-180-1' of 77 'Nina' 'hd-1' has for good"]
    );
}

#[test]
fn a_piece_is_asked_for_what_it_is_by_itself() {
    let mut stage = stage(&[]);
    let (owner, own) = stage.enter_owner();
    news(&own);
    let ask = |name: &str, action, number| {
        ToolWish::Piece(PieceWish {
            item: ItemId::new(LAMP),
            action,
            name: name.to_owned(),
            number,
        })
    };
    wish(&mut stage, owner, ask("@height", 0, 0));
    assert_eq!(news(&own), ["piece: 1  0 false false"]);
    wish(&mut stage, owner, ask("@gravity", 1, 7));
    assert_eq!(news(&own), ["piece: 1 @gravity 0 false false"]);
    wish(&mut stage, owner, ask("@opacity", 1, 40));
    assert_eq!(news(&own), ["piece: 1 @opacity 40 true true"]);
    wish(&mut stage, owner, ask("@opacity", 0, 0));
    assert_eq!(news(&own), ["piece: 1 @opacity 40 true true"]);
    wish(&mut stage, owner, ask("@opacity", 1, 101));
    assert_eq!(news(&own), ["piece: 1 @opacity 0 false false"]);
}

#[test]
fn what_is_on_loan_goes_by_the_number_of_the_client_in_the_tools() {
    let loan = ItemId::on_loan(LAMP, 0);
    let mut lamp = colourful(LAMP, at(3, 1));
    lamp.item.id = loan;
    let mut stage = Stage::around(vec![lamp], &[]);
    let (owner, own) = stage.enter_owner();
    news(&own);
    let shown = loan.shown();
    let ask = ToolWish::Piece(PieceWish {
        item: ItemId::new(shown),
        action: 1,
        name: "@opacity".to_owned(),
        number: 40,
    });
    wish(&mut stage, owner, ask);
    let told = news(&own);
    let answer = format!("piece: {shown} @opacity 40 true true");
    assert!(told.contains(&answer), "{told:?}");
}

#[test]
fn a_piece_that_comes_in_any_colour_is_given_one_in_the_tools() {
    let mut stage = Stage::around(vec![colourful(LAMP, at(3, 1))], &[]);
    let (owner, own) = stage.enter_owner();
    news(&own);
    let mut asked = |part: &str, action, number| {
        let wanted = ToolWish::Piece(PieceWish {
            item: ItemId::new(LAMP),
            action,
            name: format!("~recolorable_furni.color.rgb{part}"),
            number,
        });
        wish(&mut stage, owner, wanted);
        let told = news(&own).into_iter();
        let mut told = told.filter(|line| line.starts_with("piece: "));
        told.next().expect("an answer")
    };
    // It is given the nearest of those it comes in.
    let painted = asked("", 1, 0x20_00_F0);
    assert_eq!(
        painted,
        "piece: 1 ~recolorable_furni.color.rgb 255 true true"
    );
    let blue = asked(".blue", 0, 0);
    assert_eq!(
        blue,
        "piece: 1 ~recolorable_furni.color.rgb.blue 255 true true"
    );
    let is_none = asked("", 1, 0x1_00_00_00);
    assert_eq!(
        is_none,
        "piece: 1 ~recolorable_furni.color.rgb 0 false false"
    );
}

#[test]
fn people_are_moved_in_the_tools_and_others_only_by_whoever_has_the_room() {
    let mut stage = stage(&[]);
    let (owner, own) = stage.enter_owner();
    settle(&mut stage.room, owner, at(1, 0));
    enter(&mut stage.room, 2);
    news(&own);
    let shift = |unit, to, way| ToolWish::Shift { unit, to, way };
    wish(&mut stage, owner, shift(1, (3, 1), 4));
    assert_eq!(news(&own), ["1 rides to 3,1 at 0.0 in 500"]);
    // Where there is no floor nobody is put.
    wish(&mut stage, owner, shift(1, (90, 1), 4));
    wish(&mut stage, owner, shift(1, (-1, 1), 4));
    assert_eq!(news(&own), [""; 0]);
}

#[test]
fn a_number_that_was_made_up_changes_nothing() {
    let mut stage = stage(&[]);
    let (owner, own) = stage.enter_owner();
    news(&own);
    own.count_overviews();
    wish(&mut stage, owner, ToolWish::Set(None));
    wish(&mut stage, owner, ToolWish::Keep(None));
    set(&mut stage, owner, (0, 999), POINTS, 3);
    assert_eq!(news(&own), ["menu error 7"; 0]);
    assert_eq!(own.count_overviews(), 3, "they are shown how all of it is");
    assert_eq!(noted(&stage), []);
}
