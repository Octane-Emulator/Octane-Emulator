//! Who has rights in rooms, and who is banned from them.

use polaris_server::store::Store;

use crate::fixture::Fixture;

const PEOPLE: &str = "
INSERT INTO users (id, username, password, account_created, ip_register, ip_current, `rank`)
    VALUES (1, 'Ada', '', 0, '', '', 1), (2, 'Zoe', '', 0, '', '', 1), (3, 'Bo', '', 0, '', '', 7);
INSERT INTO rooms (id, owner_id, owner_name, name) VALUES (5, 1, 'Ada', 'Five'), (6, 1, 'Ada', 'Six');
INSERT INTO room_models (name, door_x, door_y, door_dir, heightmap, public_items)
    VALUES ('model_a', 0, 1, 2, 'x000', '');
UPDATE rooms SET model = 'model_a';
INSERT INTO messenger_friendships (user_one_id, user_two_id) VALUES (1, 2);
";

fn hotel_with_people() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(PEOPLE);
    Some(hotel)
}

fn named(people: &[(i32, &str)]) -> Vec<(i32, String)> {
    let named = people.iter().map(|&(user, name)| (user, name.to_owned()));
    named.collect()
}

#[test]
fn rights_are_written_down_once_and_taken_as_a_whole() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    // Older hotels have some twice, and some of nobody.
    hotel.run("INSERT INTO room_rights (room_id, user_id) VALUES (5, 3), (5, 3), (5, 99), (6, 3)");
    for _ in 0..2 {
        store.give_rights(5, 2).unwrap();
    }
    let rows = "SELECT COUNT(*) FROM room_rights WHERE room_id = 5 AND user_id = 2";
    assert_eq!(hotel.ask(rows), "1");
    let holders = store.right_holders(5).unwrap();
    assert_eq!(holders, named(&[(3, "Bo"), (2, "Zoe")]));
    assert!(store.room(5, 2, 0).unwrap().unwrap().1.has_rights);

    assert!(store.take_rights(5, 3).unwrap());
    assert!(!store.take_rights(5, 3).unwrap());
    assert!(!store.room(5, 3, 0).unwrap().unwrap().1.has_rights);
    assert_eq!(store.take_all_rights(5).unwrap(), [2, 99]);
    assert_eq!(store.right_holders(5).unwrap(), named(&[]));
    assert_eq!(store.right_holders(6).unwrap(), named(&[(3, "Bo")]));
}

#[test]
fn a_shorter_ban_adds_nothing_to_a_longer_one() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let bans = || hotel.ask("SELECT GROUP_CONCAT(ends ORDER BY ends) FROM room_bans");
    for (until, expected) in [
        (100, "100"),
        (90, "100"),
        (100, "100"),
        (2_147_483_647, "100,2147483647"),
    ] {
        store.ban_from(5, 2, until).unwrap();
        assert_eq!(bans(), expected, "{until}");
    }
    store.ban_from(5, 3, 50).unwrap();
    let banned = |now| store.banned_from(5, now).unwrap();
    assert_eq!(banned(49), named(&[(3, "Bo"), (2, "Zoe")]));
    assert_eq!(banned(50), named(&[(2, "Zoe")]));
    assert_eq!(store.banned_from(6, 0).unwrap(), named(&[]));
    assert!(store.room(5, 2, 500).unwrap().unwrap().1.is_banned);

    store.pardon(5, 2).unwrap();
    assert_eq!(bans(), "50");
    assert!(!store.room(5, 2, 0).unwrap().unwrap().1.is_banned);
}

#[test]
fn it_is_known_who_is_a_friend_and_of_what_rank_people_are() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    assert_eq!(store.friend(1, 2).unwrap().as_deref(), Some("Zoe"));
    assert_eq!(store.friend(2, 1).unwrap().as_deref(), Some("Ada"));
    assert_eq!(store.friend(1, 3).unwrap(), None);
    assert_eq!(store.rank_of(3).unwrap(), Some(7));
    assert_eq!(store.rank_of(99).unwrap(), None);
}
