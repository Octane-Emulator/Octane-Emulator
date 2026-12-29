//! What it takes to break things, and what is in them.

use polaris_game::furniture::Membership;
use polaris_server::furniture::{Haul, Remains};
use polaris_server::store::Store as _;

use super::Fixture;

const EGGS: &str = r"
INSERT INTO items_base (id, item_name, public_name, interaction_type)
    VALUES (90, 'egg', '', 'crackable'), (91, 'pass', '', 'crackable_subscription_box'), (92, 'chick', '', 'default');
INSERT INTO items_crackable
        (item_id, item_name, count, prizes, achievement_tick, achievement_cracked, required_effect, subscription_duration, subscription_type)
    VALUES (90, 'egg', 20, '92:3;93:1', 'EggTick', 'EggCracked', 12, NULL, NULL), (91, 'pass', 1, '', '', '', 0, 31, 'hc');
INSERT INTO items (id, user_id, room_id, item_id, extra_data) VALUES (700, 7, 5, 90, '20');
";

#[test]
fn what_is_in_things_that_break_is_read_with_them() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(EGGS);
    hotel.run("UPDATE items_base SET clothing_on_walk = 'ca-7-62' WHERE id = 92");
    let catalogue = hotel.store.catalogue().unwrap();
    let cracks = |id: i32| {
        let article = catalogue.iter().find(|a| a.definition.id == id).unwrap();
        article.definition.service.cracks.clone()
    };
    let egg = cracks(90).unwrap();
    assert_eq!((egg.blows, egg.costume), (20, 12));
    let counts_for = ("EggTick".to_owned(), "EggCracked".to_owned());
    assert_eq!(egg.counts_for, counts_for);
    assert_eq!(egg.prizes, [(92, 3), (93, 1)]);
    assert_eq!(cracks(91).unwrap().membership, Some((Membership::Club, 31)));
    assert_eq!(cracks(92), None);
    let clothes = catalogue
        .iter()
        .map(|a| a.definition.service.clothes.as_str());
    let clothes: Vec<&str> = clothes.filter(|clothes| !clothes.is_empty()).collect();
    assert_eq!(clothes, ["ca-7-62"]);
}

#[test]
fn what_is_broken_goes_when_what_was_in_it_comes() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(EGGS);
    let mut remains = Remains {
        item: 700,
        is_gone: false,
        finder: 7,
        prize: Some(92),
        state: "well done".to_owned(),
    };
    let count = || {
        hotel.ask("SELECT GROUP_CONCAT(item_id, ':', user_id, ':', room_id ORDER BY id) FROM items WHERE item_id >= 90")
    };
    let there = hotel.store.empty_broken(&remains).unwrap().unwrap();
    assert_eq!((there[0].article, there[0].place.room), (92, 0));
    assert_eq!(there[0].state, "well done");
    assert_eq!(count(), "90:7:5,92:7:0");
    (remains.is_gone, remains.prize) = (true, None);
    assert_eq!(hotel.store.empty_broken(&remains).unwrap(), Some(vec![]));
    assert_eq!(count(), "92:7:0");
    remains.prize = Some(92);
    assert_eq!(hotel.store.empty_broken(&remains).unwrap(), None);
    assert_eq!(count(), "92:7:0", "it was gone, and so nothing is in it");
}

#[test]
fn a_box_and_its_key_go_when_both_have_what_was_in_it() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(EGGS);
    hotel.run(
        "INSERT INTO items (id, user_id, room_id, item_id) VALUES (701, 8, 5, 91);
         INSERT INTO mystery_box_prizes (catalog_item_id, colour, enabled, weight)
             VALUES (1, 'red', 1, 5), (2, '', 1, 1), (3, 'red', 0, 1), (4, 'blue', 1, 1)",
    );
    let mut chances = hotel.store.mysteries(Some("red")).unwrap();
    chances.sort_unstable();
    assert_eq!(chances, [(1, 5), (2, 1)]);
    assert_eq!(hotel.store.mysteries(None).unwrap(), [(2, 1)]);

    let there = || {
        hotel.ask("SELECT GROUP_CONCAT(item_id, ':', user_id ORDER BY user_id, item_id) FROM items WHERE item_id >= 90")
    };
    let mut haul = Haul {
        spent: [(700, 7), (701, 7)],
        prizes: [vec![92], vec![92, 92]],
    };
    assert_eq!(hotel.store.share_out(&haul).unwrap(), None);
    assert_eq!(
        there(),
        "90:7,91:8",
        "the key is not theirs, and nothing happens"
    );
    haul.spent[1].1 = 8;
    let shares = hotel.store.share_out(&haul).unwrap().unwrap();
    assert_eq!(shares.map(|share| share.len()), [1, 2]);
    assert_eq!(there(), "92:7,92:8,92:8");
}
