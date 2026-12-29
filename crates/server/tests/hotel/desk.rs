//! What the desk makes of things that change faster than they can be written down.

use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

use polaris_game::furniture::{Record, Spot};
use polaris_game::{Held, ItemId, Keeper, VariableEntry};
use polaris_server::sample;
use polaris_server::store::{Change, Desk, Store};

use crate::memory::Memory;

const KEY: u64 = 7;

/// A lamp in a room, in some state.
fn lamp(id: i32, state: i32) -> Change {
    let record = Record {
        id: ItemId::new(id),
        owner: 1,
        spot: Spot::Wall(polaris_game::furniture::WallPlace::stored(":w=1,1 l=1,1 l")),
        state: state.to_string(),
        allows_underpass: false,
    };
    Change::Furniture(1, record)
}

#[test]
fn what_changes_all_the_time_is_written_down_once_the_desk_gets_to_it() {
    let memory = Arc::new(Memory::default());
    let things = [1, 2].map(|id| (id, sample::stored(id, 1)));
    memory.tables.lock().unwrap().furniture = things.into();
    let store: Arc<dyn Store> = Arc::<Memory>::clone(&memory);
    let (inbox, _answers) = channel();
    let desk = Desk::open(2, &store, inbox).unwrap();

    // Something takes long. Meanwhile two lamps go on and off.
    let (go_on, waits) = channel::<()>();
    desk.note(KEY, "something slow", move |_| {
        waits.recv().ok();
        Ok(())
    });
    for state in 0..1_000 {
        desk.note_change(KEY, "a lamp", lamp(1, state));
        desk.note_change(KEY, "a lamp", lamp(2, state));
    }
    // Whoever asks sees them as they were by then, and not as they are later.
    let seen = Arc::new(Mutex::new(None));
    let (sight, looks) = (Arc::clone(&seen), Arc::clone(&memory));
    desk.note(KEY, "a look at it", move |_| {
        let state = looks.tables.lock().unwrap().furniture[&1].state.clone();
        *sight.lock().unwrap() = Some(state);
        Ok(())
    });
    for state in 1_000..2_000 {
        desk.note_change(KEY, "a lamp", lamp(1, state));
    }
    let held = |number| {
        VariableEntry::Kept(
            Keeper::Room,
            ItemId::new(9),
            Held {
                number: Some(number),
                since: 1,
                changed: 2,
            },
        )
    };
    for number in 0..1_000 {
        desk.note_change(KEY, "a variable", Change::Variable(1, held(number)));
    }
    assert_eq!(desk.errands().given, 4);
    go_on.send(()).unwrap();
    drop(desk);

    let tables = memory.tables.lock().unwrap();
    let state = |id: i32| tables.furniture[&id].state.as_str();
    assert_eq!((state(1), state(2)), ("1999", "999"));
    assert_eq!(seen.lock().unwrap().as_deref(), Some("999"));
}
