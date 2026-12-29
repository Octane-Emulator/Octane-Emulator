//! Boxes that show the view of people around, and what those may not do meanwhile.

use polaris_game::furniture::FloorItem;
use polaris_game::furniture::wired::{
    Approach, Check, Condition, Deed, Directive, Film, FilmParts, FurniSource, Happening, Held,
    Holder, Lasting, Maker, Message, Quantifier, Selector, Setup, Shot, ShotKind, Sorts, Sought,
    Trigger, UserSource, Variable,
};
use polaris_game::{
    Command, Entry, Handling, ItemId, Keeper, MonitorWish, Rights, Sway, VariableEntry, VisitId,
    WiredCommand, WiredPass,
};
use polaris_runtime::Room as _;

use super::super::stage::{Ear, arrival, at, enter, settle, tick};
use super::facts::{fact, has};
use super::{CARPET, LAMP, Stage, effect, news, picked, piece, toggle, toggles};

/// What somebody can still do whose view is shown around: walk, say something and use things.
const EVERYTHING: [i32; 3] = [1, 1, 1];

/// An effect on the view of some people, with these numbers on its form.
fn film(kind: ShotKind, viewers: UserSource, numbers: &[i32]) -> Film {
    spoken(kind, viewers, numbers, UserSource::Trigger, "", &[])
}

/// The same with others that it goes to or who say something, and what they say.
fn spoken(
    kind: ShotKind,
    viewers: UserSource,
    numbers: &[i32],
    others: UserSource,
    text: &str,
    picks: &[i32],
) -> Film {
    let shot = Shot::made(
        kind,
        FilmParts {
            numbers,
            furni: [FurniSource::Picked; 3],
            users: [viewers, others, UserSource::Trigger, UserSource::Trigger],
            variables: [Some(Variable::Made(POINTS)), None],
            text: text.to_owned(),
        },
    );
    Film {
        viewers,
        picks: picked(picks).items,
        second_picks: Vec::new(),
        shot,
    }
}

fn films(film: Film) -> Setup {
    effect(Deed::Film(Box::new(film)))
}

/// Takes hold of the view of whoever set it off, who can still do what is a one here.
fn takes([walks, talks, uses]: [i32; 3]) -> Setup {
    let numbers = [walks, talks, 0, 200, 800, uses, 0, talks, 0, 0];
    films(film(ShotKind::Take, UserSource::Trigger, &numbers))
}

fn gives_back() -> Setup {
    films(film(ShotKind::GiveBack, UserSource::Trigger, &[0, 0]))
}

fn shakes() -> Setup {
    films(film(ShotKind::Shake, UserSource::Trigger, &[1_000, 8]))
}

/// A selector that finds everybody, but no bots and pets.
fn everybody() -> Setup {
    Setup::Selector(Selector {
        narrows: false,
        inverts: false,
        seeks: Sought::Sorts(Sorts::of(1)),
    })
}

/// Goes off when somebody clicks a piece, which they may do whatever their view does.
fn clicks(id: i32) -> Setup {
    Setup::Trigger(Trigger::Clicks(picked(&[id])))
}

fn click(stage: &mut Stage, visit: VisitId, id: i32) {
    stage.room.apply(Command::Click(visit, ItemId::new(id)));
}

/// What somebody hears that is no lamp and nothing that is said.
fn told(ear: &Ear) -> Vec<String> {
    let mut heard = news(ear);
    heard.retain(|line| !line.contains('=') && !line.contains(" says "));
    heard
}

/// Whether somebody goes where they click.
fn goes(stage: &mut Stage, visit: VisitId, ear: &Ear, x: u16) -> bool {
    ear.take();
    stage.room.apply(Command::Walk(visit, at(x, 2)));
    tick(&mut stage.room);
    let goes = ear.take().concat().contains(" facing ");
    // Whoever is on their way gets there.
    stage.ticks(6, ear);
    goes
}

fn is_gagged(stage: &Stage) -> Vec<bool> {
    let entries = stage.pages.take_all().into_iter();
    let gagged = entries.filter_map(|entry| match entry {
        Entry::Gagged(_, is_gagged) => Some(is_gagged),
        _ => None,
    });
    gagged.collect()
}

#[test]
fn whose_view_is_shown_around_does_what_the_box_lets_them() {
    for may in [[0, 0, 0], [1, 0, 0], [0, 1, 0], [0, 0, 1], EVERYTHING] {
        let mut stage =
            Stage::with(&[&[clicks(CARPET), takes(may)], &[clicks(LAMP), gives_back()]]);
        let (owner, ear) = stage.enter_owner();
        click(&mut stage, owner, CARPET);
        assert_eq!(told(&ear).len(), 1);
        let [walks, talks, uses] = may.map(|may| may == 1);
        let gagged = if talks { vec![] } else { vec![true] };
        assert_eq!(is_gagged(&stage), gagged, "{may:?}");

        assert_eq!(goes(&mut stage, owner, &ear, 1), walks, "{may:?}");
        stage.say(owner, "ciao");
        let says = news(&ear).contains(&"0 says ciao".to_owned());
        assert_eq!(says, talks, "{may:?}");
        stage.room.apply(Command::Use(owner, ItemId::new(LAMP)));
        assert_eq!(!news(&ear).is_empty(), uses, "{may:?}");

        // As soon as they have it back they do all of it again.
        stage.pages.take_all();
        click(&mut stage, owner, LAMP);
        assert_eq!(told(&ear), ["view: 70[0, 0]"]);
        let freed = if talks { vec![] } else { vec![false] };
        assert_eq!(is_gagged(&stage), freed, "{may:?}");
        assert!(goes(&mut stage, owner, &ear, 2));
        stage.say(owner, "ciao");
        assert_eq!(news(&ear), ["0 says ciao"]);
    }
}

#[test]
fn a_variable_says_whose_view_is_shown_around() {
    let asks = [
        clicks(CARPET),
        has(fact(Holder::User, "@is_camera_controlled")),
        toggles(&[LAMP]),
    ];
    let stacks: [&[Setup]; 3] = [
        &[clicks(90), takes(EVERYTHING)],
        &[clicks(91), gives_back()],
        &asks,
    ];
    let carpet = |id, x| piece(id, "default", 1, at(x, 2), 0.0);
    let pieces = vec![
        carpet(90, 0),
        carpet(91, 1),
        carpet(CARPET, 2),
        piece(LAMP, "default", 2, at(3, 2), 0.0),
    ];
    let mut stage = Stage::around(pieces, &stacks);
    let (visit, ear) = enter(&mut stage.room, 2);
    let mut is_so = |after: i32| {
        click(&mut stage, visit, after);
        news(&ear);
        click(&mut stage, visit, CARPET);
        !news(&ear).is_empty()
    };
    assert!(is_so(90));
    assert!(!is_so(91));
}

#[test]
fn a_gate_for_one_way_is_shut_for_whoever_may_not_walk() {
    for (walks, uses, passes) in [(0, 1, false), (1, 0, false), (1, 1, true)] {
        let gate = piece(5, "onewaygate", 2, at(2, 1), 0.0);
        let carpet = piece(CARPET, "default", 1, at(0, 2), 0.0);
        let stack = [clicks(CARPET), takes([walks, 1, uses])];
        let mut stage = Stage::around(vec![gate, carpet], &[&stack]);
        let (visit, ear) = enter(&mut stage.room, 2);
        settle(&mut stage.room, visit, at(2, 0));
        click(&mut stage, visit, CARPET);
        news(&ear);
        let pass = Command::Handle(visit, ItemId::new(5), Handling::PassThrough);
        stage.room.apply(pass);
        assert_eq!(news(&ear) == ["gate 5 opens"], passes, "{walks} {uses}");
    }
}

#[test]
fn whose_view_is_shown_around_walks_to_furniture_even_if_they_may_not_walk() {
    let walks = effect(Deed::Approach(Box::new(Approach::People {
        picks: picked(&[LAMP]),
        users: UserSource::Trigger,
    })));
    let mut stage = Stage::with(&[
        &[clicks(CARPET), walks.clone(), takes([0, 1, 1])],
        &[clicks(LAMP), walks],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    // Without somebody to show it around for, only those with rights are told that it does nothing.
    click(&mut stage, visit, LAMP);
    tick(&mut stage.room);
    assert!(!ear.take().concat().contains(" facing "));

    // Taking hold of the view comes first, whatever the stack looks like.
    click(&mut stage, visit, CARPET);
    let mut heard = String::new();
    for _ in 0..4 {
        tick(&mut stage.room);
        heard.push_str(&ear.take().concat());
    }
    assert!(heard.contains("0 at 2,1"), "{heard}");
}

#[test]
fn a_view_is_taken_hold_of_before_anything_is_done_with_it() {
    let zooms = films(film(ShotKind::Zoom, UserSource::Trigger, &[0, 400]));
    let stack = [
        clicks(CARPET),
        gives_back(),
        zooms,
        shakes(),
        takes(EVERYTHING),
    ];
    let mut stage = Stage::with(&[&stack]);
    let (visit, ear) = enter(&mut stage.room, 2);
    click(&mut stage, visit, CARPET);
    let views = [
        "view: 76[1, 1, 0, 200, 800, 1, 0, 1, 0, 0]",
        "view: 71[1000, 8]",
        "view: 74[0, 400]",
        "view: 70[0, 0]",
    ];
    assert_eq!(told(&ear), views);
}

#[test]
fn a_view_goes_to_something_once_that_is_where_it_is_to_be() {
    let goes = |by| films(spoken(ShotKind::Move, by, &[100, 1, 0], by, "", &[LAMP]));
    let moves = effect(Deed::Shift {
        picks: picked(&[LAMP]),
        columns: 1,
        rows: 0,
    });
    let stack = [
        clicks(CARPET),
        goes(UserSource::Trigger),
        moves,
        takes(EVERYTHING),
    ];
    let mut stage = Stage::with(&[&stack]);
    let (visit, ear) = enter(&mut stage.room, 2);
    click(&mut stage, visit, CARPET);
    let heard = told(&ear);
    let there = "view: 72[100, 1, 3000, 1000, 0, 10, 1]".to_owned();
    assert!(heard.contains(&there), "{heard:?}");
}

#[test]
fn nobody_is_made_to_say_anything_who_cannot_type_anything() {
    for (may_talk, heard) in [(1, &["0 says hello"][..]), (0, &[])] {
        let talks = effect(Deed::Direct(Box::new(Directive::Utter(Message {
            text: "hello".to_owned(),
            to_everybody: true,
            ..Message::default()
        }))));
        let boxes: [&[Setup]; 2] = [
            &[clicks(CARPET), takes([1, may_talk, 1])],
            &[clicks(LAMP), talks],
        ];
        let mut stage = Stage::with(&boxes);
        let (visit, ear) = enter(&mut stage.room, 2);
        click(&mut stage, visit, CARPET);
        ear.take();
        click(&mut stage, visit, LAMP);
        let mut said = news(&ear);
        said.retain(|line| line.contains(" says "));
        assert_eq!(said, heard);
    }
}

#[test]
fn whoever_has_the_room_alone_is_told_that_boxes_ask_people_too_often() {
    let mut stage = Stage::with(&[&[clicks(CARPET), shakes()]]);
    let (owner, ear) = stage.enter_owner();
    let helper = Ear::default();
    let mut coming = arrival(4, 4, &helper);
    coming.rights = Rights::Given;
    stage.room.apply(Command::Enter(Box::new(coming)));
    helper.take();
    ear.take();
    let warn = |stage: &mut Stage| stage.room.apply(WiredCommand::WarnOfInvitations.into());
    let watch = |stage: &mut Stage, wish| stage.room.apply(WiredCommand::Watch(owner, wish).into());
    warn(&mut stage);
    warn(&mut stage);
    assert_eq!(told(&ear), ["wired fails: group_invitation_limit"]);
    assert_eq!(told(&helper), Vec::<String>::new());
    stage.ticks(4, &ear);
    ear.take();
    watch(&mut stage, MonitorWish::Troubles);
    let counted = "how often everything has come up; GROUP_INVITATION_LIMIT 1, 2000 ago";
    assert_eq!(told(&ear), [counted]);
    // What is forgotten there is still not told again at once.
    watch(&mut stage, MonitorWish::Clear);
    warn(&mut stage);
    watch(&mut stage, MonitorWish::Troubles);
    assert_eq!(told(&ear), ["how often everything has come up"; 2]);
}

#[test]
fn what_needs_a_view_to_be_shown_around_is_told_to_those_with_rights_now_and_then() {
    let mut stage = Stage::with(&[&[clicks(CARPET), shakes()]]);
    let (owner, ear) = stage.enter_owner();
    let (visit, other) = enter(&mut stage.room, 2);
    ear.take();
    let fails = "wired fails: camera_not_controlled";
    click(&mut stage, visit, CARPET);
    click(&mut stage, visit, CARPET);
    assert_eq!(told(&ear), [fails]);
    assert_eq!(told(&other), Vec::<String>::new());
    let count = WiredCommand::Watch(owner, MonitorWish::Troubles);
    stage.room.apply(count.into());
    let counted = "how often everything has come up; CAMERA_NOT_CONTROLLED 1, 0 ago";
    assert_eq!(told(&ear), [counted]);
    stage.ticks(41, &ear);
    ear.take();
    click(&mut stage, visit, CARPET);
    assert_eq!(told(&ear), [fails]);
}

#[test]
fn views_go_to_different_things_as_long_as_there_are_enough() {
    let numbers = [100, 1, 0];
    let goes = |picks: &[i32]| {
        let viewers = UserSource::Selector;
        films(spoken(
            ShotKind::Move,
            viewers,
            &numbers,
            viewers,
            "",
            picks,
        ))
    };
    let all = [0, 0, 0, 200, 800, 0, 0, 0, 0, 0];
    let takes_all = films(film(ShotKind::Take, UserSource::Selector, &all));
    let stack = [
        clicks(CARPET),
        everybody(),
        takes_all,
        goes(&[LAMP, CARPET]),
    ];
    let mut stage = Stage::with(&[&stack]);
    let (visit, one) = enter(&mut stage.room, 2);
    let (_, other) = enter(&mut stage.room, 3);
    for _ in 0..4 {
        one.take();
        other.take();
        click(&mut stage, visit, CARPET);
        let ends = [&one, &other].map(|ear| {
            let heard = told(ear);
            let goes = heard.last().unwrap();
            ["10, 1]", "10, 2]"].map(|end| goes.ends_with(end))
        });
        assert_ne!(ends[0], ends[1]);
        stage.ticks(2, &one);
    }
}

/// The variable that hangs on how what is said ends, which is that of the last box of the first stack.
const POINTS: ItemId = ItemId::new(12);

fn makes_points() -> Setup {
    Setup::Maker(Maker {
        table: None,
        of: Holder::User,
        name: "points".to_owned(),
        has_value: true,
        lasts: Lasting::Always,
    })
}

/// Has something said on a view: by whom, whether it has a button to go on with, and what adds one to the points.
fn speaks(by: UserSource, picks: &[i32], goes_on_after: i32, endings: i32) -> Setup {
    let is_somebody = i32::from(picks.is_empty());
    let numbers = [
        is_somebody,
        1,
        5_000,
        0,
        1,
        goes_on_after,
        1,
        0,
        1,
        0,
        0,
        endings,
    ];
    films(spoken(
        ShotKind::Speak,
        UserSource::Trigger,
        &numbers,
        by,
        "Hi %user%",
        picks,
    ))
}

/// What user 2 has of the points now, if that has changed.
fn points(stage: &Stage) -> Option<i32> {
    let entries = stage.pages.take_all().into_iter();
    let mut points = entries.filter_map(|entry| match entry {
        Entry::Variable(VariableEntry::Kept(Keeper::Somebody(2), points, held))
            if points == POINTS =>
        {
            held.number
        }
        _ => None,
    });
    points.next_back()
}

/// The same room with somebody in it who has ten points and whose view is shown around.
fn film_room(floor: Vec<FloorItem>, speech: Setup) -> (Stage, VisitId, Ear) {
    let first = [clicks(CARPET), speech, makes_points()];
    let mut stage = Stage::around(floor, &[&first, &[clicks(LAMP), takes(EVERYTHING)]]);
    let held = Held {
        number: Some(10),
        since: 0,
        changed: 0,
    };
    stage.room = stage
        .room
        .with_variables([(Keeper::Somebody(2), POINTS, held)], 0);
    let (visit, ear) = enter(&mut stage.room, 2);
    click(&mut stage, visit, LAMP);
    ear.take();
    stage.pages.take_all();
    (stage, visit, ear)
}

fn usual() -> Vec<FloorItem> {
    vec![
        piece(LAMP, "default", 3, at(2, 1), 0.0),
        piece(CARPET, "default", 1, at(1, 2), 0.0),
    ]
}

/// The number of the last bubble that was put on a view.
fn bubble(ear: &Ear) -> i32 {
    let heard = told(ear);
    let shown = heard.iter().rfind(|line| line.contains("80["));
    let numbers = shown.unwrap().rsplit_once("80[").unwrap().1;
    numbers.split(", ").nth(5).unwrap().parse().unwrap()
}

fn ends(stage: &mut Stage, visit: VisitId, id: i32, how: i32) -> Option<i32> {
    stage.pages.take_all();
    let ends = WiredCommand::ConcludeSpeech(visit, 1, (id, how));
    stage.room.apply(ends.into());
    points(stage)
}

#[test]
fn going_on_counts_once_and_not_before_its_time() {
    let speech = speaks(UserSource::Trigger, &[LAMP], 3_000, 1);
    let (mut stage, visit, ear) = film_room(usual(), speech);
    let (stranger, _) = enter(&mut stage.room, 3);
    click(&mut stage, visit, CARPET);
    let id = bubble(&ear);
    assert_eq!(ends(&mut stage, visit, id, 0), None, "it is too early");
    stage.ticks(6, &ear);
    assert_eq!(ends(&mut stage, stranger, id, 0), None, "it is not theirs");
    assert_eq!(ends(&mut stage, visit, id, 1), None, "it stays for longer");
    assert_eq!(ends(&mut stage, visit, id, 7), None);
    assert_eq!(ends(&mut stage, visit, id, 0), Some(11));
    assert_eq!(ends(&mut stage, visit, id, 0), None, "it is over");
}

#[test]
fn whoever_leaves_has_said_what_they_had_to() {
    let everybody_speaks = [everybody(), speaks(UserSource::Selector, &[], 0, 16)];
    let first = [
        clicks(CARPET),
        everybody_speaks[1].clone(),
        makes_points(),
        everybody(),
    ];
    let mut stage = Stage::around(usual(), &[&first, &[clicks(LAMP), takes(EVERYTHING)]]);
    let held = Held {
        number: Some(10),
        since: 0,
        changed: 0,
    };
    let kept = [(Keeper::Somebody(2), POINTS, held)];
    stage.room = stage.room.with_variables(kept, 0);
    let (visit, ear) = enter(&mut stage.room, 2);
    let (other, _) = enter(&mut stage.room, 3);
    click(&mut stage, visit, LAMP);
    click(&mut stage, visit, CARPET);
    let id = bubble(&ear);
    // As long as they are there nothing comes of it.
    assert_eq!(ends(&mut stage, visit, id, 2), None);
    click(&mut stage, visit, CARPET);
    stage.pages.take_all();
    stage.room.apply(Command::Leave(other));
    assert_eq!(points(&stage), Some(11));
}

#[test]
fn there_are_only_so_many_bubbles_on_a_view() {
    let mut floor = usual();
    let speakers: Vec<i32> = (100..125).collect();
    for &id in &speakers {
        floor.push(piece(id, "default", 1, at(3, 2), 0.0));
    }
    let speech = speaks(UserSource::Trigger, &speakers, 0, 4);
    let (mut stage, visit, ear) = film_room(floor, speech);
    let helper = Ear::default();
    let mut coming = arrival(4, 4, &helper);
    coming.rights = Rights::Given;
    stage.room.apply(Command::Enter(Box::new(coming)));
    helper.take();
    ear.take();

    click(&mut stage, visit, CARPET);
    let shown = told(&ear);
    assert_eq!(shown.len(), 1, "all of them come at once");
    assert_eq!(shown[0].matches("80[").count(), 20);
    assert!(shown[0].contains("Hi user 2"));
    assert_eq!(told(&helper), ["wired fails: cinematic_speech_limit"]);

    // Those that are there already make room for what else they say, and that counts for each.
    stage.pages.take_all();
    click(&mut stage, visit, CARPET);
    assert_eq!(told(&ear)[0].matches("80[").count(), 20);
    assert_eq!(points(&stage), Some(30));
}

/// Goes off when somebody has had their view given back by themselves, and changes the lamp.
fn skipped() -> [Setup; 2] {
    [
        Setup::Trigger(Trigger::Happens(Happening::SkipsScene)),
        toggles(&[LAMP]),
    ]
}

#[test]
fn whoever_may_skip_a_scene_has_their_view_back_before_anything_else() {
    for (may_skip, sets_boxes, tries_out, works) in [
        (0, false, false, false),
        (1, false, false, true),
        (0, true, false, true),
        (0, true, true, false),
    ] {
        let numbers = [0, 0, 0, 200, 700, 0, may_skip, 0, 0, 0];
        let takes = films(film(ShotKind::Take, UserSource::Trigger, &numbers));
        let speech = speaks(UserSource::Trigger, &[CARPET], 0, 31);
        let first = [clicks(CARPET), takes, speech];
        let mut stage = Stage::around(usual(), &[&first, &skipped()]);
        let (visit, ear) = enter(&mut stage.room, 2);
        let pass = WiredPass {
            may_look: sets_boxes,
            may_set: if sets_boxes {
                Sway::Everything
            } else {
                Sway::Nothing
            },
            tries_out,
            ..WiredPass::default()
        };
        let entitled = Command::Entitle(visit, Rights::None, pass);
        stage.room.apply(entitled);
        let skip = || WiredCommand::SkipScene(visit).into();
        ear.take();
        stage.room.apply(skip());
        assert_eq!(news(&ear), Vec::<String>::new(), "nothing is shown yet");

        click(&mut stage, visit, CARPET);
        news(&ear);
        stage.room.apply(skip());
        let heard = news(&ear);
        if works {
            assert_eq!(heard, ["view: 70[700, 0]", "1=1 20=1 21=1"]);
            stage.room.apply(skip());
            assert_eq!(news(&ear), Vec::<String>::new(), "they have it already");
        } else {
            assert_eq!(heard, Vec::<String>::new());
        }
    }
}

#[test]
fn a_condition_knows_whose_view_is_shown_around() {
    let asks = |users, quantifier, is_negated| {
        Setup::Condition(Condition {
            is_negated,
            check: Check::Filmed { users, quantifier },
        })
    };
    let all = UserSource::Selector;
    // One of the two has their view shown around, and then neither is there.
    for (users, quantifier, is_negated, holds) in [
        (UserSource::Trigger, Quantifier::All, false, true),
        (UserSource::Trigger, Quantifier::All, true, false),
        (all, Quantifier::All, false, false),
        (all, Quantifier::All, true, true),
        (all, Quantifier::Any, false, true),
        (all, Quantifier::Any, true, false),
        (UserSource::Signal, Quantifier::All, false, false),
        (UserSource::Signal, Quantifier::All, true, false),
    ] {
        let lamp = effect(toggle(&[LAMP]));
        let asked = [
            clicks(CARPET),
            everybody(),
            asks(users, quantifier, is_negated),
            lamp,
        ];
        let mut stage = Stage::around(usual(), &[&[clicks(LAMP), takes(EVERYTHING)], &asked]);
        let (visit, ear) = enter(&mut stage.room, 2);
        enter(&mut stage.room, 3);
        click(&mut stage, visit, LAMP);
        news(&ear);
        click(&mut stage, visit, CARPET);
        let is_on = news(&ear).concat().contains("1=1");
        assert_eq!(is_on, holds, "{users:?} {quantifier:?} {is_negated}");
    }
}

#[test]
fn a_view_is_ones_own_again_whenever_they_come_in() {
    let mut stage = Stage::with(&[&[clicks(CARPET), takes([0, 0, 0])]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    click(&mut stage, visit, CARPET);
    assert!(!goes(&mut stage, visit, &ear, 1));
    stage.room.apply(Command::Leave(visit));
    let (visit, ear) = enter(&mut stage.room, 2);
    assert!(goes(&mut stage, visit, &ear, 1));
}
