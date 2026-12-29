//! What programs do with the variables of a room, and the box that has the keys for that.

use std::sync::{Arc, Mutex};

use polaris_game::furniture::wired::{
    Deed, Extra, FurniSource, Holder, Lasting, Maker, Moments, Operand, Origins, Picks, Setup,
    Subject, Trigger, UserSource, Variable, VariableWatch, WebKey, WebKeys,
};
use polaris_game::{
    Command, Entry, Held, ItemId, Keeper, Placement, VariableEntry, WebCall, WebRoom, WebSort,
    WebVariable, WiredCommand,
};
use polaris_runtime::Room as _;

use super::super::stage::{at, enter, settle};
use super::{OWNER, Stage, effect, news, piece, says, tells};

const POINTS: i32 = 10;
const KEYS: i32 = 20;

/// Somebody who has points from before and is not there.
const AWAY: i32 = 77;

fn key(sign: &str) -> WebKey {
    WebKey::read(&sign.repeat(WebKey::LENGTH)).unwrap()
}

fn makes(of: Holder, name: &str, lasts: Lasting, has_value: bool) -> Setup {
    Setup::Maker(Maker {
        table: None,
        of,
        name: name.to_owned(),
        has_value,
        lasts,
    })
}

fn keys(owner: i32) -> Setup {
    Setup::Extra(Extra::WebApi(Box::new(WebKeys {
        of: Some((ItemId::new(KEYS), owner)),
        read: Some(key("r")),
        write: Some(key("w")),
        clears: true,
    })))
}

/// Somebody gets points, if that is because of a program.
fn watches() -> Setup {
    Setup::Trigger(Trigger::Varied(VariableWatch {
        variable: Some(Variable::Made(ItemId::new(POINTS))),
        holder: Holder::User,
        moments: Moments::of(&[(Moments::GOT, true), (Moments::RAISED, true)]),
        origins: Origins::of(Origins::WEB.into()),
        ..VariableWatch::default()
    }))
}

fn gives() -> Setup {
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
        number: Operand::default(),
        replaces: true,
    })
}

fn stage() -> Stage {
    let mut stage = Stage::with(&[
        &[
            makes(Holder::User, "points", Lasting::Always, true),
            makes(Holder::User, "visits", Lasting::Visit, true),
            makes(Holder::User, "not plain", Lasting::Always, true),
            makes(Holder::Room, "goal", Lasting::Shared, true),
        ],
        &[keys(OWNER.into())],
        &[watches(), effect(tells("by a program"))],
        &[says("get"), gives()],
    ]);
    let held = Held {
        number: Some(5),
        since: 1_000,
        changed: 2_000,
    };
    let kept = [(Keeper::Somebody(AWAY), ItemId::new(POINTS), held)];
    stage.room = stage.room.with_variables(kept, 1_800_000_000_000);
    stage
}

/// Does something with the room over the web, and says what came of it.
fn browse<T: Send + 'static>(
    stage: &mut Stage,
    call: impl FnOnce(&mut dyn WebRoom) -> T + Send + 'static,
) -> T {
    let outcome = Arc::new(Mutex::new(None));
    let told = Arc::clone(&outcome);
    let call = WebCall::new(move |room| *told.lock().unwrap() = Some(call(room)));
    stage.room.apply(WiredCommand::Browse(call).into());
    outcome.lock().unwrap().take().unwrap()
}

fn points(room: &dyn WebRoom) -> WebVariable {
    let mut variables = room.variables().into_iter();
    variables
        .find(|variable| variable.name == "points")
        .unwrap()
}

fn noted(stage: &Stage) -> Vec<VariableEntry> {
    let entries = stage.pages.take_all().into_iter();
    let variables = entries.filter_map(|entry| match entry {
        Entry::Variable(entry) => Some(entry),
        _ => None,
    });
    variables.collect()
}

#[test]
fn a_program_only_sees_what_is_for_good_and_has_a_plain_name() {
    let mut stage = stage();
    let names = browse(&mut stage, |room| {
        let variables = room.variables().into_iter();
        variables
            .map(|own| (own.name, own.holder))
            .collect::<Vec<_>>()
    });
    let expected = [("goal", Holder::Room), ("points", Holder::User)];
    assert_eq!(
        names,
        expected.map(|(name, holder)| (name.to_owned(), holder))
    );
}

#[test]
fn a_program_is_told_of_them_in_the_order_the_tools_have() {
    let user = |name| makes(Holder::User, name, Lasting::Always, true);
    let mut stage = Stage::with(&[
        &[user("beta"), user("Gamma"), user("Alpha"), user("alpha")],
        &[makes(Holder::Furni, "zeal", Lasting::Always, true)],
        &[makes(Holder::Room, "Goal", Lasting::Shared, true)],
        &[keys(OWNER.into())],
    ]);
    let names = browse(&mut stage, |room| {
        let variables = room.variables().into_iter();
        variables.map(|own| own.name).collect::<Vec<_>>()
    });
    // Two that are only told apart by capitals go by their boxes.
    assert_eq!(names, ["Goal", "zeal", "Alpha", "alpha", "beta", "Gamma"]);
}

#[test]
fn what_a_program_changes_sets_off_what_waits_for_it() {
    let mut stage = stage();
    let (visit, ear) = enter(&mut stage.room, 2);
    news(&ear);
    let held = browse(&mut stage, |room| {
        let points = points(room);
        assert!(room.knows(WebSort::Users, 2) && !room.knows(WebSort::Users, 3));
        assert_eq!(room.name_of(WebSort::Users, 2).as_deref(), Some("user 2"));
        room.give(&points, WebSort::Users, 2, Some(7));
        room.value_of(&points, WebSort::Users, 2)
    });
    assert_eq!(held.unwrap().number, Some(7));
    let told = news(&ear);
    assert!(
        told.contains(&"0 whispers by a program".to_owned()),
        "{told:?}"
    );
    stage.say(visit, "get");
    let told = news(&ear);
    assert!(
        !told.contains(&"0 whispers by a program".to_owned()),
        "{told:?}"
    );
}

#[test]
fn somebody_who_is_away_has_what_a_program_gives_them_and_nothing_hears_of_it() {
    let mut stage = stage();
    let (_, ear) = enter(&mut stage.room, 2);
    news(&ear);
    noted(&stage);
    let holders = browse(&mut stage, |room| {
        let points = points(room);
        assert!(room.knows(WebSort::Users, AWAY));
        assert_eq!(room.name_of(WebSort::Users, AWAY), None);
        room.change(&points, WebSort::Users, AWAY, 9);
        room.holders(&points, WebSort::Users)
    });
    let [(AWAY, held)] = holders[..] else {
        panic!("{holders:?}");
    };
    assert_eq!((held.number, held.since), (Some(9), 1_000));
    assert_eq!(news(&ear), [""; 0]);
    assert!(matches!(
        noted(&stage)[..],
        [VariableEntry::Kept(Keeper::Somebody(AWAY), _, _)]
    ));

    browse(&mut stage, |room| {
        let points = points(room);
        room.remove(&points, WebSort::Users, AWAY);
        assert!(
            !room.knows(WebSort::Users, AWAY),
            "they have nothing here any more"
        );
    });
    assert!(matches!(
        noted(&stage)[..],
        [VariableEntry::Lost(Keeper::Somebody(AWAY), _)]
    ));
}

#[test]
fn a_variable_is_taken_from_everybody_at_once() {
    let mut stage = stage();
    enter(&mut stage.room, 2);
    let counts = browse(&mut stage, |room| {
        let points = points(room);
        room.give(&points, WebSort::Users, 2, Some(7));
        let count = room.clear(&points);
        let goal = room
            .variables()
            .into_iter()
            .find(|own| own.name == "goal")
            .unwrap();
        room.change_for_room(&goal, 4);
        assert_eq!(room.value_for_room(&goal).number, Some(4));
        (
            count,
            room.clear(&goal),
            room.holders(&points, WebSort::Users).len(),
        )
    });
    assert_eq!(counts, (2, 1, 0));
}

#[test]
fn keys_are_only_good_where_there_is_one_box_of_whoever_has_the_room() {
    let mut stage = stage();
    let has = |room: &mut dyn WebRoom| (room.keys().is_some(), room.is_owned());
    assert_eq!(browse(&mut stage, has), (true, true));
    let two = &[keys(OWNER.into()), keys(OWNER.into())];
    let mut stage = Stage::with(&[&[], two]);
    assert_eq!(browse(&mut stage, has), (false, false));
}

#[test]
fn whoever_has_the_box_has_another_key_made_in_place_of_the_one_before() {
    let mut stage = stage();
    let (owner, own) = stage.enter_owner();
    settle(&mut stage.room, owner, at(1, 0));
    let (guest, other) = enter(&mut stage.room, 2);
    news(&own);
    news(&other);
    stage.pages.take_all();
    let change = |visit, reads, sign: &str| {
        WiredCommand::ChangeKey(visit, ItemId::new(KEYS), reads, key(sign)).into()
    };
    stage.room.apply(change(guest, true, "g"));
    assert_eq!(news(&other), [""; 0]);
    stage.room.apply(change(owner, true, "n"));
    assert_eq!(
        news(&own),
        [format!("box 20 has {} for reading: true", "n".repeat(43))]
    );
    // Not again at once.
    stage.room.apply(change(owner, false, "m"));
    assert_eq!(news(&own), [""; 0]);
    let entries = stage.pages.take_all();
    let [Entry::Wired(_, setup)] = &entries[..] else {
        panic!("{}", entries.len());
    };
    let Setup::Extra(Extra::WebApi(keys)) = &**setup else {
        panic!("it is another box");
    };
    assert_eq!(
        (&keys.read, &keys.write),
        (&Some(key("n")), &Some(key("w")))
    );
    assert!(
        !format!("{entries:?}").contains("nnn"),
        "a key is never written down"
    );
}

#[test]
fn a_box_with_keys_is_only_put_down_once_and_in_a_room_of_ones_own() {
    let mut stage = Stage::with(&[]);
    let (owner, own) = stage.enter_owner();
    let laid = |id| {
        let mut item = piece(id, "wf_xtra_var_web_api", 1, at(0, 0), 0.0).item;
        item.owner = super::owner();
        item
    };
    let place = |item| {
        let to = Placement::Floor(at(4, 2), polaris_game::Direction::North);
        Command::Place(owner, Box::new(item), to)
    };
    let mut theirs = laid(50);
    theirs.owner.id = 2;
    stage.room.apply(place(theirs));
    assert_eq!(news(&own), ["refused"]);
    stage.pages.take_all();
    stage.room.apply(place(laid(51)));
    assert!(!news(&own).contains(&"refused".to_owned()));
    stage.room.apply(place(laid(52)));
    assert_eq!(news(&own), ["refused"]);
}
