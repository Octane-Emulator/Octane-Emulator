//! Who rents a space in a room.

use polaris_game::Lease;
use polaris_server::furniture::letting::{Hindrance, Tenancy};
use polaris_server::purse::Booking;
use polaris_server::store::Store as _;

use super::Fixture;

#[test]
fn a_space_is_let_to_one_who_pays() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO users (id, username, password, account_created, ip_register, ip_current, credits) VALUES
             (61, 'tenant', '', 0, '', '', 100), (62, 'other', '', 0, '', '', 100);
         INSERT INTO users_settings (user_id) VALUES (61), (62);
         INSERT INTO items (id, user_id, room_id, item_id, extra_data) VALUES
             (700, 62, 5, 1, ''), (701, 62, 5, 1, '61:500')",
    );
    let tenancy = |item, tenant, price| Tenancy {
        item,
        lease: Lease {
            tenant,
            until: 2000,
        },
        booking: Some(Booking::for_space(tenant, item, price)),
        now: 1000,
    };
    let state = || {
        hotel.ask(
            "SELECT CONCAT_WS(' ', (SELECT GROUP_CONCAT(extra_data ORDER BY id) FROM items WHERE id IN (700, 701)),
                 users.credits, rent_space_id, rent_space_endtime)
             FROM users JOIN users_settings ON user_id = users.id WHERE users.id = 61",
        )
    };
    let too_dear = hotel.store.let_space(&tenancy(700, 61, 101)).unwrap();
    assert_eq!(too_dear, Err(Hindrance::TooDear));
    assert_eq!(state(), ",61:500 100 0 0");
    let paid = hotel.store.let_space(&tenancy(700, 61, 60)).unwrap();
    assert_eq!(paid.unwrap().unwrap().after, 40);
    assert_eq!(state(), "61:2000,61:500 40 700 2000");
    let tables = &hotel.store;
    let taken = tables.let_space(&tenancy(700, 62, 60)).unwrap();
    assert_eq!(taken, Err(Hindrance::Taken));
    let another = tables.let_space(&tenancy(701, 61, 10)).unwrap();
    assert_eq!(another, Err(Hindrance::HasAnother));
    let gone = tables.let_space(&tenancy(799, 62, 10)).unwrap();
    assert_eq!(gone, Err(Hindrance::Taken));

    tables.vacate(700, 61).unwrap();
    assert_eq!(state(), "0:0,61:500 40 0 0");
    assert_eq!(tables.name_of(61).unwrap().as_deref(), Some("tenant"));
    assert_eq!(tables.name_of(99).unwrap(), None);
}
