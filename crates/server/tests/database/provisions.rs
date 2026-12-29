//! Furniture that boxes make and take, videos, hidden boxes and what a room is advertised with.

use polaris_game::ItemId;
use polaris_game::furniture::wired::Advert;
use polaris_server::furniture::StoredItem;
use polaris_server::room::Promotion;
use polaris_server::store::Store as _;

use super::NOW;
use super::fixture::Fixture;

const HOUSE: &str = "
INSERT INTO users (id, username, password, account_created, ip_register, ip_current, credits, `rank`)
    VALUES (1, 'Ada', '', 0, '', '', 100, 1), (2, 'Zoe', '', 0, '', '', 5, 1);
INSERT INTO users_settings (user_id) VALUES (1), (2);
INSERT INTO items_base (id, item_name) VALUES (3, 'chair');
INSERT INTO room_models_custom (id, name, door_x, door_y, door_dir, heightmap) VALUES (900, 'own', 0, 0, 2, '00');
INSERT INTO rooms (id, owner_id, owner_name, name, model, override_model) VALUES (900, 1, 'Ada', 'hall', 'own', '1');
";

fn hotel() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(HOUSE);
    Some(hotel)
}

#[test]
fn furniture_is_made_and_taken() {
    let Some(hotel) = hotel() else { return };
    let store = &hotel.store;
    let made = store.make_furniture(2, 3, 3).unwrap();
    let is_theirs = |item: &StoredItem| {
        (item.owner, &*item.owner_name, item.article) == (2, "Zoe", 3) && item.place.room == 0
    };
    assert!(made.len() == 3 && made.iter().all(is_theirs), "{made:?}");
    assert_eq!(store.make_furniture(2, 99, 3).unwrap(), []);
    let count = |more: &str| hotel.ask(&format!("SELECT CONCAT(COUNT(*)) FROM items{more}"));
    assert_eq!(
        count(" WHERE user_id = 2 AND item_id = 3 AND extra_data = ''"),
        "3"
    );

    let ids: Vec<ItemId> = made.iter().map(|item| ItemId::new(item.id)).collect();
    // One is in a room by now, and one is somebody else's.
    hotel.run(&format!(
        "UPDATE items SET room_id = 900 WHERE id = {}",
        ids[0]
    ));
    hotel.run(&format!(
        "UPDATE items SET user_id = 1 WHERE id = {}",
        ids[1]
    ));
    assert_eq!(
        store.take_furniture(2, &ids).unwrap().map(|all| all.len()),
        Some(0)
    );
    assert_eq!(count(""), "2");
    assert_eq!(count(&format!(" WHERE id = {}", ids[2])), "0");
}

#[test]
fn staff_give_themselves_all_of_it_or_nothing() {
    let Some(hotel) = hotel() else { return };
    let store = &hotel.store;
    hotel.run(
        "INSERT INTO items_base (id, item_name, interaction_type) VALUES \
             (4, 'poster', 'default'), (5, 'throne', 'default'), (6, 'block', 'recolorable'), \
             (7, 'wf_xtra_var_web_api', 'wf_xtra_var_web_api'); \
         INSERT INTO items (id, user_id, item_id, extra_data, limited_data) VALUES (70, 1, 5, '', '10:3')",
    );
    let made = store.donate(2, 4, "12", 3).unwrap();
    let is_theirs = |item: &StoredItem| {
        (item.owner, &*item.owner_name, item.article, &*item.state) == (2, "Zoe", 4, "12")
            && item.place.room == 0
            && item.limited.is_none()
    };
    assert!(made.len() == 3 && made.iter().all(is_theirs), "{made:?}");
    let block = store.donate(2, 6, "", 1).unwrap();
    assert_eq!(block[0].state, "255,255,255", "in the first of its colours");

    let count = || hotel.ask("SELECT CONCAT(COUNT(*)) FROM items");
    assert_eq!(count(), "5");
    assert_eq!(
        store.donate(2, 99, "", 1).unwrap(),
        [],
        "there is none of it"
    );
    assert_eq!(
        store.donate(2, 5, "", 1).unwrap(),
        [],
        "there is only so much"
    );
    // Nobody has more than one box with keys for the web.
    assert_eq!(store.donate(2, 7, "", 2).unwrap(), []);
    assert_eq!(count(), "5");
    assert_eq!(store.donate(2, 7, "", 1).unwrap().len(), 1);
    assert_eq!(store.donate(2, 7, "", 1).unwrap(), []);
    assert_eq!(count(), "6");
}

#[test]
fn what_was_in_a_chest_that_is_taken_is_somebodys_yet() {
    let Some(hotel) = hotel() else { return };
    hotel.run(
        "INSERT INTO items (id, user_id, item_id, extra_data) VALUES (70, 2, 3, ''); \
         INSERT INTO wired_chests (item_id, owner_id, coins, settings) VALUES (70, 2, 40, '')",
    );
    let released = hotel.store.take_furniture(2, &[ItemId::new(70)]);
    let released = released.unwrap().unwrap();
    let owners: Vec<i32> = released.iter().map(|(owner, _)| *owner).collect();
    assert_eq!(owners, [2]);
    assert_eq!(
        hotel.ask("SELECT CONCAT(credits) FROM users WHERE id = 2"),
        "45"
    );
    let left = "SELECT CONCAT((SELECT COUNT(*) FROM items), (SELECT COUNT(*) FROM wired_chests))";
    assert_eq!(hotel.ask(left), "00");
}

#[test]
fn all_is_taken_or_nothing() {
    let Some(hotel) = hotel() else { return };
    // Nobody can have as much as is in the last of them.
    hotel.run(
        "INSERT INTO items (id, user_id, item_id, extra_data) VALUES (70, 2, 3, ''), (71, 2, 3, ''), (72, 2, 3, ''); \
         INSERT INTO wired_chests (item_id, owner_id, coins, settings) VALUES (71, 2, 40, ''), (72, 2, 2147483640, '')",
    );
    let all = [70, 71, 72].map(ItemId::new);
    assert!(hotel.store.take_furniture(2, &all).unwrap().is_none());
    let left = "SELECT CONCAT_WS(' ', (SELECT COUNT(*) FROM items), (SELECT SUM(coins) FROM wired_chests), \
                    (SELECT credits FROM users WHERE id = 2), (SELECT COUNT(*) FROM logs_economy))";
    assert_eq!(hotel.ask(left), "3 2147483680 5 0");
    let taken = hotel.store.take_furniture(2, &all[..2]).unwrap().unwrap();
    assert_eq!(taken.len(), 1);
    assert_eq!(hotel.ask(left), "1 2147483640 45 1");
}

#[test]
fn a_room_has_videos_and_hides_its_boxes() {
    let Some(hotel) = hotel() else { return };
    let store = &hotel.store;
    let is = || {
        let (room, _) = store.room(900, 1, NOW).unwrap().unwrap();
        (room.shows_videos, room.hides_wired)
    };
    assert_eq!(is(), (false, false));
    store.allow_videos(900, true).unwrap();
    assert_eq!(is(), (true, false));
    store.hide_wired(900, true).unwrap();
    store.allow_videos(900, false).unwrap();
    assert_eq!(is(), (false, true));
    store.hide_wired(900, false).unwrap();
    assert_eq!(is(), (false, false));
}

#[test]
fn a_room_is_advertised_until_that_is_over() {
    let Some(hotel) = hotel() else { return };
    let store = &hotel.store;
    let advert = |title: &str| Advert {
        title: title.to_owned(),
        text: format!("about {title}"),
        category: 4,
    };
    let shown = |now| store.room(900, 1, now).unwrap().unwrap().0.promotion;
    let promotion = |title: &str, since| {
        Some(Promotion {
            title: title.to_owned(),
            text: format!("about {title}"),
            since,
            until: since + 7200,
            category: 4,
        })
    };
    assert_eq!(shown(NOW), None);
    let advertise = |title, now| store.advertise(900, &advert(title), now).unwrap();
    assert_eq!(advertise("one", NOW), NOW + 7200);
    assert_eq!(shown(NOW), promotion("one", NOW));
    assert_eq!(advertise("two", NOW + 7199), NOW + 7200);
    assert_eq!(shown(NOW), promotion("one", NOW));
    let later = NOW + 7200;
    assert_eq!(advertise("three", later), later + 7200);
    assert_eq!(shown(later), promotion("three", later));
}
