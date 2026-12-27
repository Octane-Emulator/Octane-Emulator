//! How a room is set.

use polaris_server::room::{Access, Chat, Idling, Moderation, RoomRecord};
use polaris_server::sample;
use polaris_server::store::Store;

use crate::fixture::Fixture;

const ROOMS: &str = "
INSERT INTO users (id, username, password, account_created, ip_register, ip_current)
    VALUES (1, 'Ada', '', 0, '', '');
INSERT INTO room_models (name, door_x, door_y, door_dir, heightmap, public_items)
    VALUES ('model_a', 0, 1, 2, 'x000', '');
INSERT INTO rooms (id, owner_id, owner_name, name, score, users, builders_club_trial_locked)
    VALUES (5, 1, 'Ada', 'Five', 3, 2, 1), (6, 1, 'Ada', 'Six', 0, 0, 0);
";

/// A room in which nothing is as it is in a new one.
fn wanted(before: &RoomRecord, is: bool) -> RoomRecord {
    let choice = i32::from(is);
    RoomRecord {
        name: "Café 😀".to_owned(),
        description: "it's a \\ place".to_owned(),
        password: "p;ss".to_owned(),
        max_users: 41,
        category: 7,
        tags: vec!["fun".to_owned(), "café".to_owned()],
        trade_mode: choice,
        allows_pets: is,
        feeds_pets: !is,
        silences_pets: is,
        allows_walkthrough: !is,
        allows_underpass: is,
        leaves_by_door: !is,
        hides_walls: is,
        wall_thickness: -2,
        floor_thickness: 1,
        chat: Chat {
            mode: 1,
            weight: 2,
            speed: choice,
            distance: 14,
            protection: 2,
        },
        moderation: Moderation {
            mute: 1,
            kick: 2,
            ban: 5,
        },
        idling: Idling {
            sleeps: is,
            sleeps_after: 60,
            leaves: !is,
            leaves_after: 90,
        },
        ..before.clone()
    }
}

#[test]
fn a_room_is_set_to_all_of_it_and_nothing_else_is_touched() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(ROOMS);
    let read = |room| hotel.store.room(room, 1, 1_000).unwrap().unwrap().0;
    let (before, other) = (read(5), read(6));
    assert!(before.is_locked_for_loans && !other.is_locked_for_loans);
    for is in [true, false] {
        let wanted = wanted(&before, is);
        hotel.store.set_room(&wanted).unwrap();
        assert_eq!(read(5), wanted);
    }
    assert_eq!(read(6), other);
    let rest = "SELECT CONCAT_WS(' ', tags, users, score, model) FROM rooms WHERE id = 5";
    assert_eq!(hotel.ask(rest), "fun;café; 2 3 model_a");
}

#[test]
fn a_room_is_open_to_whom_it_says() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(ROOMS);
    for (access, name) in [
        (Access::Doorbell, "locked"),
        (Access::Password, "password"),
        (Access::Invisible, "invisible"),
        (Access::Friends, "friends_only"),
        (Access::Open, "open"),
    ] {
        let room = RoomRecord {
            access,
            ..sample::room(5)
        };
        hotel.store.set_room(&room).unwrap();
        assert_eq!(hotel.ask("SELECT state FROM rooms WHERE id = 5"), name);
        let (read, _) = hotel.store.room(5, 1, 1_000).unwrap().unwrap();
        assert_eq!((read.access, read.tags.len()), (access, 0));
    }
}
