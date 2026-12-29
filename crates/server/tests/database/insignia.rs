//! Badges in the database.

use polaris_server::insignia::records::InsigniaRecords as _;

use polaris_server::store::Store as _;

use crate::fixture::Fixture;

#[test]
fn badges_are_worn_where_somebody_says() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO users_badges (id, user_id, slot_id, badge_code) VALUES \
             (11, 1, 2, 'OLD'), (12, 1, 0, 'NEW'), (13, 1, 0, 'ADM'), (14, 2, 1, 'NEW');",
    );
    let own = hotel.store.insignia(1).unwrap();
    let own: Vec<_> = own
        .iter()
        .map(|b| (b.id, b.code.as_str(), b.slot, b.owners))
        .collect();
    assert_eq!(
        own,
        [(11, "OLD", 2, 1), (12, "NEW", 0, 2), (13, "ADM", 0, 1)]
    );

    let choice = [(3, "new".to_owned()), (1, "none".to_owned())];
    let outcome = hotel.store.wear_insignia(1, &choice).unwrap();
    assert!(outcome.is_new);
    let worn = hotel.store.insignia_worn(1).unwrap();
    assert_eq!(worn, outcome.worn);
    assert_eq!(
        (worn[0].slot, worn[0].code.as_str(), worn.len()),
        (3, "NEW", 1)
    );
    let look = "SELECT GROUP_CONCAT(CONCAT_WS('|', id, slot_id) ORDER BY id) FROM users_badges";
    assert_eq!(hotel.ask(look), "11|0,12|3,13|0,14|1");
    assert!(!hotel.store.wear_insignia(1, &choice).unwrap().is_new);

    assert_eq!(hotel.store.insignia_of(1, "NEW").unwrap(), (12, 2));
    assert_eq!(hotel.store.insignia_of(1, "new").unwrap().0, 0);
    assert_eq!(hotel.store.insignia_of(2, "OLD").unwrap(), (0, 1));
    hotel.store.strip_insignia(1, &["ADM".to_owned()]).unwrap();
    assert_eq!(hotel.store.insignia(1).unwrap().len(), 2);
}

#[test]
fn only_what_is_in_no_room_is_done_away_with() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO items_base (id, sprite_id, item_name, public_name) VALUES (1, 1, 'chair', 'Chair');\n \
         INSERT INTO items (id, user_id, room_id, item_id) VALUES (5, 1, 0, 1), (6, 1, 3, 1), (7, 1, 0, 1);",
    );
    let items = [5, 6].map(polaris_game::ItemId::new);
    hotel.store.delete_furniture(&items).unwrap();
    let left = "SELECT GROUP_CONCAT(id ORDER BY id) FROM items";
    assert_eq!(hotel.ask(left), "6,7");
}
