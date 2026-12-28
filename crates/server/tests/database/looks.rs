//! What people look like, in the database.

use polaris_game::room::profile::Gender;
use polaris_server::looks::Look;
use polaris_server::looks::records::LooksRecords as _;

use crate::fixture::Fixture;

#[test]
fn a_look_is_worn_and_kept() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO users (id, username, password, account_created, ip_register, ip_current) \
             VALUES (1, 'Ada', '', 0, '', '');",
    );
    hotel.store.wear_look(1, "hd-1", Gender::Female).unwrap();
    assert_eq!(
        hotel.ask("SELECT CONCAT(look, gender) FROM users WHERE id = 1"),
        "hd-1F"
    );

    hotel.run(
        "INSERT INTO users_wardrobe (user_id, slot_id, look, gender) VALUES \
             (1, 4, 'hd-4', 'M'), (1, 4, 'hd-5', 'F'), (2, 1, 'hd-9', 'M');",
    );
    let look = |slot, figure: &str, gender| Look {
        slot,
        figure: figure.to_owned(),
        gender,
    };
    let first = look(2, "hd-2", Gender::Male);
    hotel.store.keep_look(1, &first).unwrap();
    let kept = hotel.store.looks_kept(1).unwrap();
    assert_eq!(kept, [first, look(4, "hd-5", Gender::Female)]);
    let after = [
        look(2, "hd-7", Gender::Female),
        look(4, "hd-8", Gender::Male),
    ];
    for look in &after {
        hotel.store.keep_look(1, look).unwrap();
    }
    assert_eq!(hotel.store.looks_kept(1).unwrap(), after);
    assert_eq!(hotel.ask("SELECT COUNT(*) FROM users_wardrobe"), "4");
}
