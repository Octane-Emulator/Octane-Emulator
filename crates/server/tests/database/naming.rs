//! Taking another name, in the database.

use polaris_server::naming::records::NamingRecords as _;

use crate::fixture::Fixture;

#[test]
fn a_name_is_somebodys_alone() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO users (id, username, password, account_created, ip_register, ip_current, credits) \
             VALUES (1, 'Ada', '', 0, '', '', 20), (2, 'Bo', '', 0, '', '', 0);\n \
         INSERT INTO users_settings (user_id) VALUES (1);\n \
         INSERT INTO rooms (id, owner_id, owner_name, name) VALUES (4, 1, 'Ada', 'Four'), (5, 2, 'Bo', 'Five');",
    );
    let store = &hotel.store;
    assert_eq!(store.last_naming(1).unwrap(), 0);
    assert!(store.buy_naming(1, 21).unwrap().is_none());
    assert!(store.buy_naming(1, 15).unwrap().unwrap().is_some());
    assert_eq!(hotel.ask("SELECT credits FROM users WHERE id = 1"), "5");
    assert_eq!(
        hotel.ask("SELECT allow_name_change FROM users_settings"),
        "1"
    );
    assert!(store.buy_naming(1, 0).unwrap().unwrap().is_none());

    assert!(store.is_called("Bo").unwrap());
    assert!(!store.take_name(1, "Ada", "Bo", 50).unwrap());
    assert_eq!(
        hotel.ask("SELECT allow_name_change FROM users_settings"),
        "1"
    );
    assert!(!store.is_called("Grace").unwrap());
    assert!(store.take_name(1, "Ada", "Grace", 60).unwrap());
    assert_eq!(store.last_naming(1).unwrap(), 60);
    let names = "SELECT GROUP_CONCAT(owner_name ORDER BY id) FROM rooms";
    assert_eq!(hotel.ask(names), "Grace,Bo");
    assert_eq!(
        hotel.ask("SELECT allow_name_change FROM users_settings"),
        "0"
    );
    let log = "SELECT CONCAT(old_name, ' ', new_name) FROM namechange_log";
    assert_eq!(hotel.ask(log), "Ada Grace");
}
