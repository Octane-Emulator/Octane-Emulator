//! What a website may ask, in the database.

use polaris_server::website::records::WebsiteRecords as _;

use super::Fixture;

#[test]
fn what_the_owner_has_set_is_read_and_what_is_nothing_is_not() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(
        "INSERT INTO emulator_api (`key`, `value`) VALUES ('cms.api.keys', 'a|b|*'), ('cms.api.x', NULL);",
    );
    let read = hotel.store.website_settings().unwrap();
    assert_eq!(read.get("cms.api.keys").map(String::as_str), Some("a|b|*"));
    assert_eq!(read.len(), 1);
}
