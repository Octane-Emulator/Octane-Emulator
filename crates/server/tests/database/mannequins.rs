//! What people wear, in the database.

use polaris_server::store::Store;

use crate::fixture::Fixture;

#[test]
fn what_somebody_puts_on_is_kept() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO users (id, username, password, account_created, ip_register, ip_current, look) \
         VALUES (1, 'one', '', 0, '', '', 'hd-1'), (2, 'two', '', 0, '', '', 'hd-2')",
    );
    hotel.store.dress(1, "hd-1.ch-5-6").unwrap();
    let looks = hotel.ask("SELECT GROUP_CONCAT(look ORDER BY id) FROM users");
    assert_eq!(looks, "hd-1.ch-5-6,hd-2");
}
