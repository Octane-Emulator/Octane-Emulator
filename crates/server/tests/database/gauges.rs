//! How busy the connections to the database are.

use polaris_server::store::Store as _;

use super::Fixture;

#[test]
fn a_connection_is_back_once_it_has_been_used() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    let quiet = hotel.store.connections();
    assert_eq!((quiet.active, quiet.waiting), (0, 0));
    assert!(quiet.maximum >= quiet.open && quiet.open > 0);
    hotel.store.settings().unwrap();
    hotel.store.nobody_is_in().unwrap();
    assert_eq!(hotel.store.connections().active, 0);
}
