//! Taking another name, in the database.

use octane_server::naming::records::NamingRecords as _;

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

    assert!(store.is_called("Bo", 1).unwrap());
    assert!(!store.take_name(1, "Ada", "Bo", 50, false).unwrap());
    assert_eq!(
        hotel.ask("SELECT allow_name_change FROM users_settings"),
        "1"
    );
    assert!(!store.is_called("Grace", 1).unwrap());
    assert!(store.take_name(1, "Ada", "Grace", 60, false).unwrap());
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

#[test]
fn an_old_name_is_kept_for_whoever_had_it() {
    if Fixture::is_old() {
        // There is nowhere to keep them, and the other test says that names are taken all the same.
        return;
    }
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO users (id, username, password, account_created, ip_register, ip_current) \
             VALUES (1, 'Ada', '', 0, '', ''), (2, 'Bo', '', 0, '', '');\n \
         INSERT INTO users_settings (user_id) VALUES (1), (2);",
    );
    let store = &hotel.store;
    let names = |user| {
        let kept = store.kept_names(user).unwrap();
        kept.into_iter().map(|kept| kept.name).collect::<Vec<_>>()
    };
    assert!(store.take_name(1, "Ada", "Grace", 50, true).unwrap());
    assert!(store.take_name(1, "Grace", "Eve", 60, true).unwrap());
    assert_eq!(names(1), ["Grace", "Ada"]);
    assert!(store.is_called("ada", 2).unwrap());
    assert!(!store.is_called("ada", 1).unwrap(), "but not for them");
    // They take it back.
    assert!(store.take_name(1, "Eve", "Ada", 70, true).unwrap());
    assert_eq!(names(1), ["Eve", "Grace"]);

    let grace = store.kept_names(1).unwrap()[1].id;
    store.let_go_of_name(2, grace).unwrap();
    assert!(store.is_called("Grace", 2).unwrap(), "it is not theirs");
    store.let_go_of_name(1, grace).unwrap();
    assert!(!store.is_called("Grace", 2).unwrap());

    assert!(store.take_name(2, "Bo", "Grace", 80, false).unwrap());
    assert!(!store.is_called("Bo", 1).unwrap(), "nothing was kept");
    hotel.run("DELETE FROM users WHERE id = 1");
    assert!(
        !store.is_called("Eve", 2).unwrap(),
        "nobody is left to keep it for"
    );
    assert!(store.take_name(2, "Grace", "Eve", 90, true).unwrap());
    assert!(store.take_name(2, "Eve", "Ada", 95, true).unwrap());
    assert_eq!(names(2), ["Eve", "Grace"], "and theirs now");
}
