//! Effects people have from furniture.

use polaris_server::effect::{Gift, Given};
use polaris_server::store::Store as _;

use super::fixture::Fixture;

const HAS: &str = "SELECT GROUP_CONCAT(effect, ':', duration, ':', activation_timestamp, ':', total \
     ORDER BY effect) FROM users_effects WHERE user_id = 7";

fn gift(effect: i32, lasts: i32, from: Option<i32>, now: i64) -> Gift {
    Gift {
        user: 7,
        effect,
        lasts,
        from,
        now,
    }
}

#[test]
fn an_effect_is_had_once_and_its_box_is_gone_with_it() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run("INSERT INTO items (id, user_id, room_id, item_id, extra_data) VALUES (700, 7, 5, 90, ''), (701, 7, 5, 90, ''), (702, 8, 5, 90, '');");
    let give = |gift: Gift| hotel.store.give_effect(&gift).unwrap();
    let boxes = "SELECT GROUP_CONCAT(id ORDER BY id) FROM items WHERE id BETWEEN 700 AND 702";

    assert_eq!(give(gift(9, 0, Some(700), 1_000)), Given::New);
    let known = Given::Known { lasts: 0, left: 0 };
    assert_eq!(give(gift(9, 0, Some(701), 1_000)), known);
    assert_eq!(
        give(gift(8, 0, Some(702), 1_000)),
        Given::Gone,
        "not theirs"
    );
    assert_eq!(hotel.ask(boxes), "701,702");
    assert_eq!(hotel.ask(HAS), "9:0:1000:1");

    // One of a totem goes on for as long as it has left, and then there is a new one.
    assert_eq!(give(gift(25, 100, None, 1_000)), Given::New);
    let known = Given::Known {
        lasts: 100,
        left: 60,
    };
    assert_eq!(give(gift(25, 100, None, 1_040)), known);
    assert_eq!(hotel.ask(HAS), "9:0:1000:1,25:100:1000:1");
    assert_eq!(give(gift(25, 100, None, 1_100)), Given::New);
    hotel.run("UPDATE users_effects SET total = 3 WHERE effect = 25;");
    let known = Given::Known {
        lasts: 100,
        left: 100,
    };
    assert_eq!(give(gift(25, 100, None, 1_300)), known, "the next of three");
    assert_eq!(hotel.ask(HAS), "9:0:1000:1,25:100:1300:2");
}

#[test]
fn effects_begin_once_and_are_over_one_by_one() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run("INSERT INTO users_effects (user_id, effect, duration, total) VALUES (7, 4, 50, 2), (7, 5, 0, 1);");
    let store = &hotel.store;
    store.begin_effect(7, 4, 1_000).unwrap();
    store.begin_effect(7, 4, 1_010).unwrap();
    assert_eq!(hotel.ask(HAS), "4:50:1000:2,5:0:-1:1");
    // One that began at another time is not this one.
    store.end_effect(7, 4, 1_010).unwrap();
    assert_eq!(hotel.ask(HAS), "4:50:1000:2,5:0:-1:1");
    store.end_effect(7, 4, 1_000).unwrap();
    assert_eq!(hotel.ask(HAS), "4:50:-1:1,5:0:-1:1");
    store.begin_effect(7, 4, 2_000).unwrap();
    store.end_effect(7, 4, 2_000).unwrap();
    assert_eq!(hotel.ask(HAS), "5:0:-1:1");
}
