//! What boxes put in a room, take out of it and have people get.

use std::sync::Arc;

use octane_game::furniture::placing::Limits;
use octane_game::furniture::wired::{
    Deed, DoubleHeight, Doubling, Endowing, FurniSource, Holder, Lasting, Maker, Making, Model,
    Order, Picks, Selector, Setup, Sought, Supply, UserSource, Variable,
};
use octane_game::furniture::{Articles, FloorItem, Kind, Mount};
use octane_game::{
    Bequest, Command, Direction, Entry, ItemId, Provision, Rights, Settings, Stock, VisitId,
    WiredCommand, WiredRules,
};
use octane_runtime::Room as _;

use super::super::stage::{Ear, arrival, at, enter, settle, tick};
use super::facts::{fact, is};
use super::{CARPET, FURNITURE, LAMP, Stage, effect, news, picked, piece, says, tells};

/// The article the lamp is a copy of, one that is a gate, one that hangs on walls and one that breaks.
const LAMPS: i32 = 2;
const GATES: i32 = 3;
const POSTERS: i32 = 4;
const EGGS: i32 = 5;

fn articles() -> Articles {
    let lamp = piece(LAMP, "default", 3, FURNITURE, 0.0);
    let of = |id, kind: &str, mount| {
        let mut definition = (*lamp.item.definition).clone();
        definition.id = id;
        definition.kind = Kind::named(kind);
        definition.mount = mount;
        Arc::new(definition)
    };
    let all = [
        of(LAMPS, "default", Mount::Floor),
        of(GATES, "gate", Mount::Floor),
        of(POSTERS, "default", Mount::Wall),
        of(EGGS, "crackable", Mount::Floor),
    ];
    all.into_iter().collect()
}

fn rules() -> WiredRules {
    WiredRules {
        articles: articles(),
        ..WiredRules::default()
    }
}

fn supplies(supply: Supply) -> Setup {
    effect(Deed::Supply(Box::new(supply)))
}

/// A lamp as a box has seen it.
fn model(article: i32, square: (i32, i32), z: f64, state: &str) -> Model {
    Model {
        id: ItemId::new(LAMP),
        article,
        square,
        z,
        rotation: 2,
        state: Some(state.to_owned()),
    }
}

fn doubling(models: Vec<Model>) -> Doubling {
    Doubling {
        models,
        ..Doubling::default()
    }
}

fn doubles(models: Vec<Model>) -> Setup {
    supplies(Supply::Double(doubling(models)))
}

/// A lamp that turns on and off, which whoever has the stack go off stands beside.
fn lamp() -> FloorItem {
    piece(LAMP, "default", 3, FURNITURE, 0.0)
}

/// A room with something in it where somebody can say `go`, and `on` for another stack.
fn hall(floor: Vec<FloorItem>, first: &[Setup], second: &[Setup]) -> (Stage, VisitId, Ear) {
    let first: Vec<Setup> = [says("go")].iter().chain(first).cloned().collect();
    let second: Vec<Setup> = [says("on")].iter().chain(second).cloned().collect();
    let mut stage = Stage::by(rules(), floor, &[&first, &second]);
    let (visit, ear) = enter(&mut stage.room, 2);
    (stage, visit, ear)
}

fn say(stage: &mut Stage, visit: VisitId, word: &str, ear: &Ear) -> Vec<String> {
    stage.say(visit, word);
    let mut heard = news(ear);
    heard.retain(|line| !line.contains('=') && !line.contains(" says "));
    heard
}

/// What the hotel is asked for or told, but for goals and boxes.
fn entries(stage: &Stage) -> Vec<Entry> {
    stage.pages.take_all()
}

#[test]
fn doubles_go_where_their_models_stood_and_nobody_outside_hears_of_them() {
    let models = vec![
        model(LAMPS, (1, 0), 0.0, "2"),
        model(LAMPS, (1, 0), 0.0, "1"),
    ];
    let (mut stage, visit, ear) = hall(vec![lamp()], &[doubles(models)], &[]);
    let told = say(&mut stage, visit, "go", &ear);
    let there = [
        "double 0 at 1,0,0.0 turned 2: 2",
        "double 1 at 1,0,0.1 turned 2: 1",
    ];
    assert_eq!(told, there);
    let told = say(&mut stage, visit, "go", &ear);
    assert_eq!(told[0], "double 2 at 1,0,0.2 turned 2: 2");
    assert_eq!(entries(&stage), []);
}

#[test]
fn doubles_go_beside_somebody_as_far_from_each_other_as_their_models() {
    let doubling = Doubling {
        is_elsewhere: true,
        is_at_person: true,
        users: UserSource::Trigger,
        columns: 1,
        rows: -1,
        height: DoubleHeight::AsModels,
        rise: 150,
        ..doubling(vec![
            model(LAMPS, (3, 1), 1.0, "0"),
            model(LAMPS, (4, 1), 0.5, "0"),
            model(LAMPS, (9, 9), 0.0, "0"),
        ])
    };
    let boxes = [supplies(Supply::Double(doubling))];
    let (mut stage, visit, ear) = hall(vec![lamp()], &boxes, &[]);
    settle(&mut stage.room, visit, at(1, 2));
    ear.take();
    // The third would be beside the floor, of which nobody hears.
    let told = say(&mut stage, visit, "go", &ear);
    assert_eq!(
        told,
        [
            "double 0 at 2,1,0.1 turned 2: 0",
            "double 1 at 3,1,0.0 turned 2: 0",
            "moved 2147401728",
            "moved 2147401729",
        ]
    );
}

#[test]
fn nothing_is_put_down_by_what_is_not_there() {
    let beside = |source| {
        supplies(Supply::Double(Doubling {
            is_elsewhere: true,
            beside: source,
            ..doubling(vec![model(LAMPS, (1, 0), 0.0, "0")])
        }))
    };
    let first = [beside(FurniSource::Picked), beside(FurniSource::Selector)];
    let too_high = Doubling {
        height: DoubleHeight::AsModels,
        rise: 1,
        ..doubling(vec![model(LAMPS, (1, 0), 35.0, "0")])
    };
    let gone = [
        model(POSTERS, (1, 0), 0.0, "0"),
        model(77, (1, 0), 0.0, "0"),
    ];
    let second = [
        supplies(Supply::Double(too_high)),
        doubles(gone.to_vec()),
        doubles(Vec::new()),
    ];
    let (mut stage, visit, ear) = hall(vec![lamp()], &first, &second);
    for word in ["go", "on"] {
        assert_eq!(say(&mut stage, visit, word, &ear), Vec::<String>::new());
    }
}

#[test]
fn everybody_hears_now_and_then_that_there_was_no_place() {
    let gate = piece(3, "gate", 2, at(1, 0), 0.0);
    let models = vec![
        model(LAMPS, (1, 0), 0.0, "0"),
        model(EGGS, (2, 0), 0.0, "0"),
        model(LAMPS, (2, 0), 0.0, "0"),
    ];
    let (mut stage, visit, ear) = hall(vec![gate], &[doubles(models)], &[]);
    settle(&mut stage.room, visit, at(1, 2));
    let (_, other) = enter(&mut stage.room, 3);
    ear.take();
    let failed = "wired fails: placement_failure";
    // Those that find no place use up no number.
    let told = say(&mut stage, visit, "go", &ear);
    assert_eq!(told, ["double 0 at 2,0,0.0 turned 2: 0", failed]);
    assert!(news(&other).contains(&failed.to_owned()));
    let mut told = Vec::new();
    for _ in 0..10 {
        told.extend(say(&mut stage, visit, "go", &ear));
        tick(&mut stage.room);
    }
    assert!(!told.contains(&failed.to_owned()));
    let told = say(&mut stage, visit, "go", &ear);
    assert!(told.contains(&failed.to_owned()));
}

#[test]
fn a_room_takes_no_more_doubles_than_furniture() {
    let models = vec![model(LAMPS, (1, 0), 0.0, "0"); 3];
    let settings = Settings {
        wired: rules(),
        owner: super::owner(),
        furniture: Limits {
            total: 5,
            ..Limits::default()
        },
        ..Settings::default()
    };
    let boxes = [says("go"), doubles(models)];
    let mut stage = Stage::opened(settings, vec![lamp()], &[&boxes]);
    let (visit, ear) = enter(&mut stage.room, 2);
    let told = say(&mut stage, visit, "go", &ear);
    assert_eq!(told.len(), 3, "{told:?}");
    assert_eq!(told[2], "wired fails: placement_failure");
}

#[test]
fn doubles_come_with_a_variable_and_are_known_for_what_they_are() {
    let points = Setup::Maker(Maker {
        table: None,
        of: Holder::Furni,
        name: "points".to_owned(),
        has_value: true,
        lasts: Lasting::Always,
    });
    let mut with_points = Doubling {
        has_variable: true,
        variable: Some(ItemId::new(20)),
        ..doubling(vec![model(LAMPS, (1, 0), 0.0, "0")])
    };
    with_points.number.number = 7;
    let first = [says("go"), supplies(Supply::Double(with_points))];
    let double = ItemId::FIRST_DOUBLE;
    let about = |name: &str| {
        let mut what = fact(Holder::Furni, name);
        what.furni = picked(&[double]);
        what
    };
    let mut points_of = about("points");
    points_of.variable = Some(Variable::Made(ItemId::new(20)));
    let second = [
        points,
        says("on"),
        is(points_of, Order::Same, 7),
        is(about("@type"), Order::Same, 2),
        effect(tells("yes")),
    ];
    let mut stage = Stage::by(rules(), vec![lamp()], &[&first, &second]);
    let (visit, ear) = enter(&mut stage.room, 2);
    say(&mut stage, visit, "go", &ear);
    let told = say(&mut stage, visit, "on", &ear);
    assert_eq!(told, ["0 whispers yes"]);
    assert_eq!(
        entries(&stage),
        [],
        "the variable is of no matter to the hotel"
    );
}

#[test]
fn only_whoever_owns_the_room_or_the_box_takes_a_double_away() {
    let models = vec![model(LAMPS, (1, 0), 0.0, "0"); 3];
    let (mut stage, visit, ear) = hall(vec![lamp()], &[doubles(models)], &[]);
    say(&mut stage, visit, "go", &ear);
    settle(&mut stage.room, visit, at(1, 2));
    let double = |number| ItemId::new(ItemId::FIRST_DOUBLE + number);
    // Somebody to whom every room is as if it was theirs.
    let staff = Ear::default();
    let mut coming = arrival(3, 3, &staff);
    coming.rights = Rights::Owner;
    stage.room.apply(Command::Enter(Box::new(coming)));
    let staff = VisitId::new(3);
    settle(&mut stage.room, staff, at(3, 2));
    ear.take();
    stage.room.apply(Command::PickUp(visit, double(2)));
    stage.room.apply(Command::PickUp(staff, double(2)));
    assert_eq!(news(&ear), Vec::<String>::new());
    let (owner, _) = stage.enter_owner();
    ear.take();
    stage.room.apply(Command::PickUp(owner, double(2)));
    assert_eq!(news(&ear), ["picked up 2147401730"]);
    assert_eq!(entries(&stage), [], "nobody has it now");

    // Everybody else who clears the room does away with them.
    stage.room.apply(Command::PickAll(owner));
    let told = news(&ear);
    assert!(
        told.contains(&"2 are picked up at once".to_owned()),
        "{told:?}"
    );
    let entered = entries(&stage);
    let cleared = entered.iter().filter_map(|entry| match entry {
        Entry::Cleared(items) => Some(items.iter().any(|item| item.id.is_double())),
        _ => None,
    });
    assert_eq!(cleared.collect::<Vec<_>>(), [false]);
}

#[test]
fn a_box_takes_doubles_away_and_nothing_else() {
    let around = Setup::Selector(Selector {
        narrows: false,
        inverts: false,
        seeks: Sought::Alike {
            picks: picked(&[LAMP]),
            same_state: false,
        },
    });
    let found = Picks {
        source: FurniSource::Selector,
        items: Vec::new(),
    };
    let models = vec![model(LAMPS, (1, 0), 0.0, "0"); 2];
    let second = [around, supplies(Supply::Dissolve(found))];
    let (mut stage, visit, ear) = hall(vec![lamp()], &[doubles(models)], &second);
    say(&mut stage, visit, "go", &ear);
    let told = say(&mut stage, visit, "on", &ear);
    assert_eq!(told, ["2 are picked up at once by -1"]);
    assert_eq!(say(&mut stage, visit, "on", &ear), Vec::<String>::new());
    assert_eq!(entries(&stage), []);
}

fn made(id: i32) -> octane_game::Item {
    let mut item = piece(id, "default", 3, FURNITURE, 0.0).item;
    item.state = String::new();
    item
}

#[test]
fn furniture_is_asked_for_where_there_is_a_place_and_put_there_once_it_has_come() {
    let making = |square, article| {
        supplies(Supply::Make(Making {
            article,
            amount: 3,
            is_elsewhere: true,
            square,
            facing: Direction::South,
        }))
    };
    let first = [making((1, 0), LAMPS)];
    let second = [
        making((7, 0), LAMPS),
        making((1, 0), POSTERS),
        making((1, 0), 99),
    ];
    let (mut stage, visit, ear) = hall(vec![lamp()], &first, &second);
    say(&mut stage, visit, "on", &ear);
    assert_eq!(entries(&stage), []);
    for _ in 0..10 {
        say(&mut stage, visit, "go", &ear);
        tick(&mut stage.room);
    }
    let stock = Stock {
        article: LAMPS,
        amount: 3,
        square: at(1, 0),
        facing: Direction::South,
    };
    let asked = entries(&stage);
    assert_eq!(asked.len(), 8, "no more is asked for until some has come");
    assert_eq!(asked[0], Entry::Provided(Provision::Make(stock)));

    let put_out = |items| WiredCommand::PutOut(items, at(1, 0), Direction::South);
    stage.pages.take_feats();
    stage.room.apply(put_out(vec![made(50), made(51)]).into());
    assert_eq!(news(&ear), ["put down 50", "put down 51"]);
    let feats = stage.pages.take_feats();
    let all = "1 RoomDecoFurniCount =";
    assert_eq!(feats.iter().filter(|feat| feat.starts_with(all)).count(), 2);
    let kept: Vec<Entry> = entries(&stage);
    let heights = kept.iter().map(|entry| match entry {
        Entry::Changed(record) => (record.id.get(), record.owner),
        other => panic!("they are put down: {other:?}"),
    });
    assert_eq!(heights.collect::<Vec<_>>(), [(50, 1), (51, 1)]);
    say(&mut stage, visit, "go", &ear);
    assert_eq!(entries(&stage).len(), 1);

    // Somebody stands there by the time it comes.
    settle(&mut stage.room, visit, at(1, 0));
    entries(&stage);
    stage.room.apply(put_out(vec![made(52)]).into());
    assert_eq!(entries(&stage), [Entry::Discarded(ItemId::new(52))]);
}

#[test]
fn furniture_goes_back_to_its_owner_but_for_boxes() {
    let returns = supplies(Supply::Return {
        picks: picked(&[LAMP, CARPET, 10, 77]),
        is_for_good: true,
    });
    let carpet = piece(CARPET, "default", 1, at(1, 1), 0.0);
    let (mut stage, visit, ear) = hall(vec![lamp(), carpet], &[returns], &[]);
    let told = say(&mut stage, visit, "go", &ear);
    assert_eq!(told, ["picked up 1", "picked up 2"]);
    let returned = entries(&stage).into_iter().map(|entry| match entry {
        Entry::Provided(Provision::Return(item)) => item.id.get(),
        other => panic!("they go back: {other:?}"),
    });
    assert_eq!(returned.collect::<Vec<_>>(), [LAMP, CARPET]);
}

#[test]
fn only_what_can_go_back_counts_for_how_much_a_box_returns() {
    let doors = (100..220).map(|id| piece(id, "wf_trg_enter_room", 1, at(1, 1), 0.0));
    let carpets = (300..450).map(|id| piece(id, "default", 1, at(1, 1), 0.0));
    let all: Vec<i32> = (100..220).chain(300..450).collect();
    let returns = supplies(Supply::Return {
        picks: picked(&all),
        is_for_good: false,
    });
    let (mut stage, visit, ear) = hall(doors.chain(carpets).collect(), &[returns], &[]);
    for amount in [100, 50, 0] {
        say(&mut stage, visit, "go", &ear);
        let is_returned = |entry: &Entry| matches!(entry, Entry::Provided(Provision::Return(_)));
        let returned = entries(&stage);
        assert!(returned.iter().all(is_returned), "{returned:?}");
        assert_eq!(returned.len(), amount);
    }
}

#[test]
fn people_get_furniture_or_lose_it() {
    let endowing = Endowing {
        article: POSTERS,
        amount: 4,
        is_taken: true,
        users: UserSource::Trigger,
    };
    let unknown = Endowing {
        article: 99,
        ..endowing
    };
    let first = [endowing, unknown].map(|endowing| supplies(Supply::Endow(endowing)));
    let (mut stage, visit, ear) = hall(vec![lamp()], &first, &[]);
    say(&mut stage, visit, "go", &ear);
    let bequest = Bequest {
        users: vec![2],
        article: POSTERS,
        amount: 4,
        is_taken: true,
    };
    let asked = [Entry::Provided(Provision::Endow(bequest))];
    assert_eq!(entries(&stage), asked);
}

#[test]
fn a_double_moves_like_anything_else() {
    let models = vec![model(LAMPS, (1, 0), 0.0, "0")];
    let toggles = super::toggles(&[ItemId::FIRST_DOUBLE]);
    let (mut stage, visit, ear) = hall(vec![lamp()], &[doubles(models)], &[toggles]);
    say(&mut stage, visit, "go", &ear);
    stage.say(visit, "on");
    let told = news(&ear);
    assert!(
        told.iter().any(|line| line.contains("2147401728=1")),
        "{told:?}"
    );
    assert_eq!(entries(&stage), []);
}
