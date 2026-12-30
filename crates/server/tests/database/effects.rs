//! Effects people have from furniture.

use octane_server::effect::{Gift, Given};
use octane_server::store::Store as _;

use super::fixture::Fixture;

const HAS: &str = "SELECT GROUP_CONCAT(effect, ':', duration, ':', activation_timestamp, ':', total \
     ORDER BY effect) FROM users_effects WHERE user_id = 7";

const fn gift(effect: i32, lasts: i32, now: i64) -> Gift {
    Gift {
        user: 7,
        effect,
        lasts,
        now,
    }
}

#[test]
fn an_effect_is_had_once_and_goes_on_for_as_long_as_it_has_left() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    let give = |gift: Gift| hotel.store.give_effect(&gift).unwrap();
    assert_eq!(give(gift(9, 0, 1_000)), Given::New);
    let known = Given::Known { lasts: 0, left: 0 };
    assert_eq!(give(gift(9, 0, 1_000)), known);
    assert_eq!(hotel.ask(HAS), "9:0:1000:1");

    // One of a totem goes on for as long as it has left, and then there is a new one.
    assert_eq!(give(gift(25, 100, 1_000)), Given::New);
    let known = Given::Known {
        lasts: 100,
        left: 60,
    };
    assert_eq!(give(gift(25, 100, 1_040)), known);
    assert_eq!(hotel.ask(HAS), "9:0:1000:1,25:100:1000:1");
    assert_eq!(give(gift(25, 100, 1_100)), Given::New);
    hotel.run("UPDATE users_effects SET total = 3 WHERE effect = 25;");
    let known = Given::Known {
        lasts: 100,
        left: 100,
    };
    assert_eq!(give(gift(25, 100, 1_300)), known, "the next of three");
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

#[test]
fn what_is_over_is_gone_when_the_hotel_opens() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO rooms (id, owner_id, model) VALUES (1, 7, 'model_a');\n\
         INSERT INTO users_favorite_rooms (user_id, room_id) VALUES (7, 1), (7, 2);\n\
         INSERT INTO room_bans (room_id, user_id, ends) VALUES (1, 8, 999), (1, 9, 1000);\n\
         INSERT INTO room_mutes (room_id, user_id, ends) VALUES (1, 8, 999), (1, 9, 1000);\n\
         INSERT INTO users_effects (user_id, effect, total, duration, activation_timestamp) VALUES \
         (7, 1, 2, 50, 949), (7, 2, 1, 50, 949), (7, 3, 1, 50, 950), (7, 4, 1, 0, 10), (7, 5, 1, 50, -1);\n",
    );
    hotel.store.begin_anew(1_000).unwrap();
    assert_eq!(hotel.ask(HAS), "1:50:-1:1,3:50:950:1,4:0:10:1,5:50:-1:1");
    assert_eq!(
        hotel.ask("SELECT GROUP_CONCAT(room_id) FROM users_favorite_rooms"),
        "1"
    );
    for table in ["room_bans", "room_mutes"] {
        assert_eq!(
            hotel.ask(&format!("SELECT GROUP_CONCAT(user_id) FROM {table}")),
            "9"
        );
    }

    // A table that is not there keeps nobody from opening it.
    hotel.run("DROP TABLE room_mutes;\nUPDATE users_effects SET total = 0 WHERE effect = 5;\n");
    hotel.store.begin_anew(1_000).unwrap();
    assert_eq!(hotel.ask(HAS), "1:50:-1:1,3:50:950:1,4:0:10:1");
}
