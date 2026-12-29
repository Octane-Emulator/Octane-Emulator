//! The box with keys for programs, and who people are that have variables.

use polaris_server::housekeeping::records::HousekeepingRecords as _;
use polaris_server::store::Store as _;

use super::Fixture;

const NAME: &str = "wf_xtra_var_web_api";

/// Two people, a box that goes by what it is called and one that goes by how it behaves, and copies of them in rooms.
fn stock(hotel: &Fixture) {
    let text = |item: i32, owner: i32| {
        let (read, write) = ("r".repeat(43), "w".repeat(43));
        format!(
            r#"{{"itemId":{item},"ownerId":{owner},"readKey":"{read}","writeKey":"{write}","bulkDelete":false}}"#
        )
    };
    let (own, another) = (text(1970, 1961), text(1971, 5));
    hotel.run(&format!(
        "INSERT INTO users (id, username, password, mail, account_created, ip_register, ip_current, machine_id, credits, look)
         VALUES (1961, 'Ada', '', '', 0, '', '', '', 0, 'hd-1'), (1962, 'Bea', '', '', 0, '', '', '', 0, 'hd-2');
         INSERT INTO items_base (id, item_name, public_name, interaction_type) VALUES
             (1910, '{NAME}', '', 'default'), (1911, 'x', '', '{NAME}'), (1912, 'chair', '', 'default');
         INSERT INTO items (id, user_id, item_id, room_id, extra_data, wired_data) VALUES
             (1970, 1961, 1910, 1905, '', '{own}'), (1971, 1961, 1911, 1906, '', '{another}'),
             (1972, 1962, 1912, 1905, '', '');"
    ));
}

#[test]
fn the_keys_in_a_room_are_those_of_whoever_has_the_box() {
    let Some(hotel) = Fixture::new() else { return };
    stock(&hotel);
    let keys = hotel.store.web_keys(1905).unwrap();
    assert_eq!(keys.len(), 1);
    assert!(keys[0].read.is_some() && keys[0].write.is_some());
    let not_theirs = hotel.store.web_keys(1906).unwrap();
    assert!(not_theirs.iter().all(|keys| keys.read.is_none()));
    assert_eq!(hotel.store.web_keys(1907).unwrap(), []);
}

#[test]
fn nobody_gets_more_of_those_boxes_than_the_hotel_says() {
    let Some(hotel) = Fixture::new() else { return };
    stock(&hotel);
    let give = |user, article, count| {
        let given = hotel.store.give_items(user, article, count).unwrap();
        given.map_err(polaris_server::wired::api::Enough::text)
    };
    let one = Err("wiredfurni.web_api.error.one_per_user");
    assert_eq!(
        give(1961, 1910, 1),
        one,
        "they have one by its name and one by what it does"
    );
    assert_eq!(give(1962, 1911, 2), one);
    assert_eq!(give(1962, 1911, 1), Ok(()));
    assert_eq!(give(1962, 1912, 9), Ok(()));
    hotel.run("REPLACE INTO wired_emulator_settings (`key`, `value`, `comment`) VALUES ('wired.api.max_per_user', '3', '')");
    assert_eq!(give(1962, 1911, 2), Ok(()));
    assert_eq!(
        give(1962, 1911, 1),
        Err("wiredfurni.web_api.error.max_per_user")
    );
}

#[test]
fn people_who_have_something_are_known_by_their_faces() {
    let Some(hotel) = Fixture::new() else { return };
    stock(&hotel);
    let mut faces = hotel.store.faces(&[1962, 1961, 1999]).unwrap();
    faces.sort_by_key(|face| face.user);
    let faces: Vec<_> = faces
        .iter()
        .map(|face| (face.user, &*face.name, &*face.figure))
        .collect();
    assert_eq!(faces, [(1961, "Ada", "hd-1"), (1962, "Bea", "hd-2")]);
    assert_eq!(hotel.store.faces(&[]).unwrap(), []);
}
