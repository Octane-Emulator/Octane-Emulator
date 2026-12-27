//! How far plants are.

use std::collections::HashMap;

use polaris_game::{ItemId, Plant};
use polaris_server::store::Store as _;

use super::Fixture;

#[test]
fn how_far_a_plant_is_is_kept_for_as_long_as_it_is_in_a_room() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO items (id, user_id, room_id, item_id, extra_data) VALUES
             (700, 7, 5, 1, ''), (701, 7, 5, 1, ''), (702, 7, 6, 1, '');
         INSERT INTO item_plants_data (item_id, count_state, last_water_date, state) VALUES
             (700, 3, 1000, 0), (702, 1, 2000, 1);",
    );
    let store = &hotel.store;
    let plant = |grown, watered_at, is_dead| Plant {
        grown,
        watered_at,
        is_dead,
    };
    let [first, second] = [700, 701].map(ItemId::new);
    let right = HashMap::from([(first, plant(3, 1000, false))]);
    assert_eq!(store.plants_in(5).unwrap(), right);
    store
        .keep_plant(second, Some(plant(0, 1500, false)))
        .unwrap();
    store
        .keep_plant(second, Some(plant(1, 1600, true)))
        .unwrap();
    store.keep_plant(first, None).unwrap();
    let right = HashMap::from([(second, plant(1, 1600, true))]);
    assert_eq!(store.plants_in(5).unwrap(), right);
}

#[test]
fn it_is_known_how_often_a_plant_grows() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "DELETE FROM item_plants;
         INSERT INTO item_plants (item_name, grow_counts, death_count) VALUES ('Fern', 9, 10);
         INSERT INTO items_base (id, sprite_id, item_name, public_name, type, interaction_type) VALUES
             (90, 1, 'fERN', 'Fern', 's', 'plants'), (91, 1, 'ivy', 'Ivy', 's', 'plants');",
    );
    let all = hotel.store.catalogue().unwrap();
    let grows = |id| {
        let article = all.iter().find(|article| article.definition.id == id);
        article.map(|article| article.definition.service.grows)
    };
    assert_eq!(grows(90), Some(Some((9, 10))));
    assert!(
        all.iter()
            .any(|article| article.definition.service.grows.is_none())
    );
}
