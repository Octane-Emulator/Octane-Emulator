//! People who are new, in the database.

use octane_server::newcomer::records::NewcomerRecords as _;
use octane_server::newcomer::{Starter, Tour};

use crate::fixture::Fixture;

#[test]
fn newcomers_get_everything_once() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO users (id, username, password, account_created, ip_register, ip_current, mail) \
             VALUES (1, 'Ada', '', 0, '', '', NULL), (2, 'Bo', '', 0, '', '', 'bo@x.nl');\n \
         INSERT INTO users_settings (user_id) VALUES (1);\n \
         INSERT INTO rooms (id, owner_id, owner_name, name) VALUES (5, 2, 'Bo', 'Five');\n \
         INSERT INTO nux_gifts (id, type, value, image) VALUES (9, 'item', 'chair', 'c'), (7, 'room', '5', 'r');\n \
         INSERT INTO room_templates (template_id, name, model) VALUES (3, 'Loft', 'model_a');",
    );
    let store = &hotel.store;
    let gifts = store.starter_gifts().unwrap();
    assert_eq!(gifts[0].what, Starter::Room("5".to_owned()));
    assert_eq!(gifts[1].what, Starter::Piece("chair".to_owned()));

    let steps = "SELECT CONCAT(nux, ' ', nux_step, ' ', nux_reward) FROM users_settings";
    let mut tour = Tour::left(false, 4, false);
    tour.go_on();
    store.toured(1, tour).unwrap();
    assert_eq!(hotel.ask(steps), "0 4 0");
    assert!(store.claim_starter_gift(1).unwrap());
    assert!(!store.claim_starter_gift(1).unwrap());
    store.return_starter_gift(1).unwrap();
    assert!(store.claim_starter_gift(1).unwrap());
    tour.end();
    store.toured(1, tour).unwrap();
    assert_eq!(hotel.ask(steps), "1 5 1");

    // Whoever was here before is not asked, and neither is whoever has a room.
    assert!(!store.has_yet_to_begin(1, false).unwrap());
    assert!(store.has_yet_to_begin(1, true).unwrap());
    assert!(store.has_yet_to_begin(1, false).unwrap());
    assert!(!store.has_yet_to_begin(2, true).unwrap());
    let room = store.begin(1, "Ada", 3).unwrap().unwrap();
    assert_eq!(store.begin(1, "Ada", 3).unwrap(), None);
    let home = "SELECT home_room FROM users WHERE id = 1";
    assert_eq!(hotel.ask(home), room.to_string());

    assert_eq!(store.address_of(1).unwrap(), (String::new(), false));
    assert!(!store.take_address(1, "bo@x.nl").unwrap());
    assert!(store.take_address(1, "ada@x.nl").unwrap());
    assert_eq!(store.address_of(1).unwrap(), ("ada@x.nl".to_owned(), false));
}
