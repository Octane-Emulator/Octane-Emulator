//! Boxes that find the furniture and the people the others with them are about.

use polaris_game::furniture::wired::{
    Area, Check, Comparison, Deed, Extra, Filter, FurniSource, Holder, Message, Order, Picks,
    Selector, Setup, Sought, Source, UserSource,
};
use polaris_game::{ItemId, VisitId};

use super::super::stage::{Ear, at, enter, settle};
use super::facts::{becomes, fact, is};
use super::{FURNITURE, LAMP, Stage, effect, news, picked, piece, says, tells, wants};

/// Another lamp, two squares behind the first.
const OTHER: i32 = 3;

fn seeks(seeks: Sought) -> Setup {
    Setup::Selector(Selector {
        narrows: false,
        inverts: false,
        seeks,
    })
}

/// One that leaves only what it seeks of what the others have found.
fn leaves(seeks: Sought) -> Setup {
    Setup::Selector(Selector {
        narrows: true,
        inverts: false,
        seeks,
    })
}

fn these(ids: &[i32]) -> Sought {
    Sought::These(ids.iter().copied().map(ItemId::new).collect())
}

/// What selectors find.
fn found() -> Picks {
    Picks {
        source: FurniSource::Selector,
        items: Vec::new(),
    }
}

/// Puts what is found in its next state.
fn toggles_found() -> Setup {
    effect(Deed::Toggle {
        picks: found(),
        backwards: false,
    })
}

/// Says something to whoever is found.
fn tells_found() -> Setup {
    effect(Deed::Say {
        message: Message {
            text: "you".to_owned(),
            users: UserSource::Selector,
            ..Message::default()
        },
        is_negative: false,
    })
}

/// A room with two lamps, and somebody on the first of them.
fn on_the_lamp(stacks: &[&[Setup]]) -> (Stage, VisitId, Ear) {
    let lamps = vec![
        piece(LAMP, "default", 3, FURNITURE, 0.0),
        piece(OTHER, "default", 3, at(2, 2), 0.0),
    ];
    let mut stage = Stage::around(lamps, stacks);
    let (visit, ear) = enter(&mut stage.room, 2);
    settle(&mut stage.room, visit, FURNITURE);
    ear.take();
    (stage, visit, ear)
}

/// What a client hears when somebody says `go`, but for that and for boxes that light up.
fn heard_on(rest: &[Setup]) -> String {
    let stack: Vec<Setup> = [says("go")].iter().chain(rest).cloned().collect();
    let (mut stage, visit, ear) = on_the_lamp(&[&stack]);
    stage.say(visit, "go");
    let is_box = |state: &&str| state.starts_with(|sign| "1234".contains(sign)) && state.len() > 3;
    let heard = news(&ear).into_iter().map(|line| {
        let words = line.split(' ').filter(|word| !is_box(word));
        words.collect::<Vec<_>>().join(" ")
    });
    let heard = heard.filter(|line| !line.is_empty() && line != "0 says go");
    heard.collect::<Vec<_>>().join(", ")
}

#[test]
fn effects_are_about_what_the_selectors_with_them_find() {
    let both = [seeks(these(&[LAMP])), seeks(these(&[OTHER]))];
    let [one, other] = both;
    assert_eq!(heard_on(&[one.clone(), toggles_found()]), "1=1");
    assert_eq!(heard_on(&[one, other, toggles_found()]), "1=1 3=1");
    // Nothing to find it with, so there is nothing it is about.
    assert_eq!(heard_on(&[toggles_found()]), "");
}

#[test]
fn a_selector_can_leave_some_of_what_others_find_wherever_it_lies() {
    let of_both = [
        leaves(these(&[OTHER])),
        seeks(these(&[LAMP, OTHER])),
        toggles_found(),
    ];
    assert_eq!(heard_on(&of_both), "3=1");
    // By itself it is left with nothing.
    assert_eq!(heard_on(&[leaves(these(&[OTHER])), toggles_found()]), "");
}

#[test]
fn a_filter_leaves_so_many() {
    let one = Setup::Extra(Extra::Filter(Filter {
        amount: 1,
        is_random: false,
        ..Filter::new(false)
    }));
    let both = seeks(these(&[OTHER, LAMP]));
    assert_eq!(heard_on(&[one, both, toggles_found()]), "3=1");
}

#[test]
fn people_are_found_where_furniture_is() {
    let on = |ids: &[i32]| seeks(Sought::PeopleOnFurni(picked(ids)));
    assert_eq!(heard_on(&[on(&[LAMP]), tells_found()]), "0 whispers you");
    assert_eq!(heard_on(&[on(&[OTHER]), tells_found()]), "");
}

#[test]
fn a_selector_that_is_about_what_is_found_has_the_others_look_first() {
    let on_found = seeks(Sought::PeopleOnFurni(found()));
    let lamp = seeks(these(&[LAMP]));
    let told = heard_on(&[on_found, lamp, tells_found()]);
    assert_eq!(told, "0 whispers you", "though it lies below the other");
}

#[test]
fn a_part_of_the_room_is_searched() {
    let of = |area| [seeks(Sought::FurniIn(area)), toggles_found()];
    // The second lamp stands in it, and the first does not.
    assert_eq!(heard_on(&of(Area::new([0, 2, 3, 1]))), "3=1");
    assert_eq!(heard_on(&of(Area::new([0, 2, 0, 1]))), "");
}

#[test]
fn a_condition_counts_what_is_found() {
    let found = |quantity| {
        let two = Check::Count {
            comparison: Comparison::Equal,
            quantity,
            of: Source::Furni(FurniSource::Selector),
            items: Vec::new(),
        };
        let both = seeks(these(&[LAMP, OTHER]));
        heard_on(&[both, wants(false, two), toggles_found()])
    };
    assert_eq!(found(2), "1=1 3=1");
    assert_eq!(found(1), "");
}

#[test]
fn a_selector_finds_what_those_in_another_stack_do() {
    let elsewhere = seeks(Sought::Elsewhere {
        by_all: false,
        count: 0,
        items: vec![ItemId::new(20)],
    });
    let (mut stage, visit, ear) = on_the_lamp(&[
        &[says("go"), elsewhere, toggles_found()],
        &[says("never"), seeks(these(&[OTHER]))],
    ]);
    stage.say(visit, "go");
    // Those over there do not light up, for theirs has not gone off.
    assert_eq!(news(&ear), ["3=1 10=1 11=1 12=1", "0 says go"]);
}

#[test]
fn a_selector_has_lights_of_its_own() {
    let stack = [
        says("go"),
        seeks(these(&[LAMP, OTHER])),
        leaves(these(&[LAMP])),
        toggles_found(),
    ];
    let (mut stage, visit, ear) = on_the_lamp(&[&stack]);
    let mut lights = || {
        stage.say(visit, "go");
        let heard = news(&ear).swap_remove(0);
        stage.ticks(1, &ear);
        heard
    };
    assert_eq!(lights(), "1=1 10=1 11=1 12=4 13=1");
    assert_eq!(lights(), "1=2 10=0 11=2 12=5 13=0");
}

/// A room with a gate into the red team, in which user 1 is.
fn with_the_red_team(stacks: &[&[Setup]]) -> (Stage, VisitId, Ear) {
    let gate = piece(LAMP, "battlebanzai_gate_red", 1, FURNITURE, 0.0);
    let mut stage = Stage::around(vec![gate], stacks);
    let (one, ear) = enter(&mut stage.room, 1);
    settle(&mut stage.room, one, FURNITURE);
    ear.take();
    (stage, one, ear)
}

#[test]
fn whoever_plays_is_found_by_their_team() {
    let finds = |team| {
        let stack = [says("go"), seeks(Sought::Players(team)), tells_found()];
        let (mut stage, one, ear) = with_the_red_team(&[&stack]);
        let (_, other) = enter(&mut stage.room, 2);
        ear.take();
        stage.say(one, "go");
        [ear, other].map(|ear| news(&ear).join(", ").contains("whispers you"))
    };
    assert_eq!(finds(Some(1)), [true, false]);
    assert_eq!(finds(None), [true, false]);
    assert_eq!(finds(Some(3)), [false, false]);
}

#[test]
fn a_box_sets_the_score_of_a_team_that_somebody_has_been_in() {
    let of_room = |name| fact(Holder::Room, name);
    let sets = [
        says("go"),
        becomes(of_room("@team_red_score"), 5),
        becomes(of_room("@team_blue_score"), 7),
    ];
    let checks = [
        is(of_room("@team_red_score"), Order::Same, 5),
        is(of_room("@team_blue_score"), Order::Same, 0),
        is(of_room("@team_red_size"), Order::Same, 1),
        is(fact(Holder::User, "@team_score"), Order::Same, 5),
    ];
    for check in checks {
        let asks = [says("so?"), check.clone(), effect(tells("yes"))];
        let (mut stage, one, ear) = with_the_red_team(&[&sets, &asks]);
        stage.say(one, "go");
        ear.take();
        stage.say(one, "so?");
        let heard = news(&ear).join(", ");
        assert!(heard.contains("whispers yes"), "{check:?}: {heard}");
    }
}
