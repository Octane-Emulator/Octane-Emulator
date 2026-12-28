//! What people promise to achieve, in the database.

use polaris_server::promise::{Look, Promise, Seen};
use polaris_server::store::Store as _;

use super::fixture::Fixture;

const STATUES: &str = "
INSERT INTO items_base (id, item_name, public_name, interaction_type)
VALUES (90, 'ny_resolution', '', 'achievement_resolution');
INSERT INTO items (id, user_id, item_id, room_id, extra_data)
VALUES (5, 7, 90, 0, '0'), (6, 7, 90, 3, '0'), (8, 9, 90, 0, '0');
";

const NOW: i64 = 1_800_000_000;

fn promise(item: i32, achievement: i32) -> Promise {
    Promise {
        item,
        user: 7,
        achievement,
        level: 2,
        badge: "ACH_Walk2".to_owned(),
        since: NOW,
        until: NOW + 100,
        kept_at: 0,
    }
}

fn look(item: i32, levels: &[(i32, i32)], promise: Option<Promise>, now: i64) -> Look {
    Look {
        item,
        user: 7,
        levels: levels.iter().copied().collect(),
        promise,
        now,
    }
}

#[test]
fn a_promise_is_made_once_and_kept_by_getting_there() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(STATUES);
    let see = |look: &Look| hotel.store.see_promise(look).unwrap();
    assert_eq!(see(&look(5, &[], None, NOW)), Seen::Nothing(vec![]));
    let made = promise(5, 4);
    let at_one = [(4, 1)];
    let wanted = look(5, &at_one, Some(made.clone()), NOW);
    assert_eq!(see(&wanted), Seen::Promise(made.clone()));
    let other = look(6, &at_one, Some(promise(6, 4)), NOW);
    assert_eq!(see(&other), Seen::Nothing(vec![4]), "it is taken");
    let another = look(5, &at_one, Some(promise(5, 9)), NOW + 5);
    assert_eq!(see(&another), Seen::Promise(made.clone()));

    let kept = Promise {
        kept_at: NOW + 6,
        ..made
    };
    let there = look(5, &[(4, 2)], None, NOW + 6);
    assert_eq!(see(&there), Seen::Promise(kept.clone()));
    assert!(!hotel.store.take_back_promise(5).unwrap());
    assert_eq!(see(&look(5, &[], None, NOW + 900)), Seen::Promise(kept));
}

#[test]
fn a_promise_ends_with_its_time_and_with_whoever_made_it() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(STATUES);
    let see = |look: &Look| hotel.store.see_promise(look).unwrap();
    see(&look(5, &[], Some(promise(5, 4)), NOW));
    let late = look(5, &[], None, NOW + 100);
    assert_eq!(see(&late), Seen::Nothing(vec![]));

    see(&look(5, &[], Some(promise(5, 4)), NOW));
    assert!(hotel.store.take_back_promise(5).unwrap());
    assert!(!hotel.store.take_back_promise(5).unwrap());

    // One is on a statue that somebody else has by now, and one on a statue that is gone.
    for (item, achievement) in [(8, 1), (404, 2)] {
        let row = format!("({item}, 7, {achievement}, 2, 'A', 1, {}, 0)", NOW + 100);
        hotel.run(&format!(
            "INSERT INTO achievement_resolutions (item_id, user_id, achievement_id, target_level, \
                 badge_code, started_at, ends_at, completed_at) VALUES {row}"
        ));
    }
    assert_eq!(see(&look(5, &[], None, NOW)), Seen::Nothing(vec![]));

    see(&look(5, &[], Some(promise(5, 4)), NOW));
    hotel.store.hand_on_promise(5, Some("new")).unwrap();
    assert_eq!(see(&look(5, &[], None, NOW)), Seen::Nothing(vec![]));
    let state = hotel.ask("SELECT extra_data FROM items WHERE id = 5");
    assert_eq!(state, "new");
}

#[test]
fn getting_to_a_level_keeps_what_was_promised_in_time() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(STATUES);
    let promised = look(6, &[], Some(promise(6, 4)), NOW);
    hotel.store.see_promise(&promised).unwrap();
    let keep = |level, now| hotel.store.keep_promises((7, 4, level), now).unwrap();
    assert_eq!(keep(1, NOW + 1), []);
    assert_eq!(keep(2, NOW + 100), []);
    let kept = keep(3, NOW + 2);
    let [kept] = kept.as_slice() else {
        panic!("one is kept: {kept:?}");
    };
    assert_eq!((kept.article, kept.room), (90, 3));
    assert_eq!((kept.promise.item, kept.promise.kept_at), (6, NOW + 2));
    assert_eq!(keep(3, NOW + 3), []);
    hotel.store.engrave(6, "done").unwrap();
    let state = hotel.ask("SELECT extra_data FROM items WHERE id = 6");
    assert_eq!(state, "done");
}
