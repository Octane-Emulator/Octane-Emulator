//! Clothing that is sold as furniture.

use polaris_server::clothing::Cloth;
use polaris_server::store::Store as _;

use super::Fixture;

#[test]
fn clothing_is_listed_as_the_furniture_says_and_goes_into_wardrobes() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        r"
INSERT INTO items_base (id, item_name, public_name, customparams, interaction_type) VALUES
    (90, 'clothing_hat', '', '12, 13', 'clothing'), (91, 'clothing_coat', '', '14', 'clothing'),
    (92, 'clothing_shoe', '', '15', 'default'), (93, 'clothing_scarf', '', '16', 'clothing');
INSERT INTO catalog_clothing (id, name, setid) VALUES (3, 'clothing_coat', '0'), (4, 'clothing_scarf', '99');
INSERT INTO items (id, user_id, room_id, item_id, extra_data) VALUES (700, 7, 5, 90, '');
",
    );
    let cloth = |id, name: &str, sets: &[i32]| Cloth {
        id,
        name: name.to_owned(),
        sets: sets.to_vec(),
    };
    let listed = hotel.store.clothing().unwrap();
    // Where a table goes on counting is its own affair.
    let hat = listed.last().map_or(0, |cloth| cloth.id);
    let right = [
        cloth(3, "clothing_coat", &[14]),
        cloth(4, "clothing_scarf", &[99]),
        cloth(hat, "clothing_hat", &[12, 13]),
    ];
    assert_eq!(listed, right);
    assert_eq!(hotel.store.clothing().unwrap(), right, "it is done once");

    assert!(
        !hotel.store.redeem_clothing(8, hat, 700).unwrap(),
        "not theirs"
    );
    assert!(hotel.store.redeem_clothing(7, hat, 700).unwrap());
    assert!(
        !hotel.store.redeem_clothing(7, hat, 700).unwrap(),
        "it is gone"
    );
    let has = "SELECT GROUP_CONCAT(user_id, ':', clothing_id) FROM users_clothing";
    assert_eq!(hotel.ask(has), format!("7:{hat}"));

    // Neither happens when one cannot.
    hotel.run("INSERT INTO items (id, user_id, room_id, item_id, extra_data) VALUES (701, 7, 5, 90, '');\n");
    assert!(hotel.store.redeem_clothing(7, hat, 701).is_err());
    assert_eq!(hotel.ask("SELECT COUNT(*) FROM items WHERE id = 701"), "1");
}
