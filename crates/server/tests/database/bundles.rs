//! Rooms that are sold, in the database.

use octane_server::bundle::{ForSale, PlayersRoom, Sale, Sold};
use octane_server::purse::Currency;
use octane_server::store::Store;

use crate::fixture::Fixture;

const HOTEL: &str = "\
INSERT INTO users (id, username, password, account_created, ip_register, ip_current, credits) VALUES
    (1, 'one', '', 0, '', '', 100), (2, 'two', '', 0, '', '', 100);
INSERT INTO users_currency (user_id, type, amount) VALUES (1, 5, 10);
INSERT INTO users_badges (user_id, slot_id, badge_code) VALUES (1, 0, 'HAS');
INSERT INTO items_base (id, sprite_id, item_name, public_name, type, interaction_type) VALUES
    (1, 1, 'chair', 'Chair', 's', 'default'), (2, 2, 'poster', 'Poster', 'i', 'default'),
    (3, 3, 'web', 'Web', 's', 'wf_xtra_var_web_api');
INSERT INTO rooms (id, owner_id, owner_name, name, description, model, users_max, paper_floor,
    thickness_wall, wall_height, override_model, score) VALUES
    (5, 2, 'two', 'Fine room', 'With things', 'model_b', 33, '101', -1, 7, '1', 9);
INSERT INTO room_models_custom (id, name, door_x, door_y, door_dir, heightmap) VALUES
    (5, 'custom_5', 1, 2, 3, 'x0x');
INSERT INTO items (id, user_id, room_id, item_id, wall_pos, x, y, z, rot, extra_data, limited_data,
    guild_id) VALUES
    (1, 2, 5, 1, '', 3, 4, 1.5, 2, '1', '1:10', 6), (2, 2, 5, 1, '', 3, 5, 0, 0, '', '0:0', 0),
    (3, 2, 5, 2, ':w=1,2 l=3,4 r', 0, 0, 0, 0, 'x', '0:0', 0),
    (4, 2, 5, 3, '', 1, 1, 0, 0, '', '0:0', 0), (5, 2, 0, 1, '', 0, 0, 0, 0, '', '0:0', 0);
INSERT INTO bots (id, user_id, room_id, name, motto, figure, gender, x, y, chat_lines, type) VALUES
    (1, 2, 5, 'Bob', 'Hi', 'hd-1-1', 'F', 6, 7, 'One\\rTwo', 'bartender');";

fn hotel() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(HOTEL);
    Some(hotel)
}

fn sale() -> Sale {
    Sale {
        user: 1,
        name: "one".to_owned(),
        room: 5,
        most: 1,
        credits: 30,
        points: 4,
        currency: Currency::new(5),
        is_spared_credits: false,
        is_spared_points: false,
        has_bots: true,
        badges: vec!["HAS".to_owned(), "NEW".to_owned()],
    }
}

fn text(hotel: &Fixture, query: &str) -> String {
    hotel.ask(query)
}

#[test]
fn a_room_is_sold_with_what_is_in_it() {
    let Some(hotel) = hotel() else { return };
    let Sold::Done {
        room,
        name,
        paid,
        badges,
    } = hotel.store.buy_room(&sale()).unwrap()
    else {
        panic!("they can have it");
    };
    assert_eq!((name.as_str(), paid.len()), ("Fine room", 2));
    let new: Vec<_> = badges.iter().map(|badge| badge.code.as_str()).collect();
    assert_eq!(new, ["NEW"]);
    let look = "SELECT CONCAT_WS('|', owner_id, owner_name, description, model, users_max, \
         paper_floor, thickness_wall, wall_height, override_model, score)";
    assert_eq!(
        text(&hotel, &format!("{look} FROM rooms WHERE id = {room}")),
        "1|one|With things|model_b|33|101|-1|7|1|0"
    );
    let pieces = "SELECT GROUP_CONCAT(CONCAT_WS(',', user_id, item_id, x, y, z + 0, rot, \
         extra_data, limited_data, guild_id) ORDER BY id SEPARATOR ' ')";
    let all = text(
        &hotel,
        &format!("{pieces} FROM items WHERE room_id = {room}"),
    );
    // Nobody gets into it from the web, and nothing in it is rare or a guild's.
    assert_eq!(all.split(' ').count(), 3, "{all}");
    assert!(all.starts_with("1,1,3,4,1.5"), "{all}");
    assert!(!all.contains("1:10"), "{all}");
    assert_eq!(
        text(
            &hotel,
            &format!(
                "SELECT CONCAT(name, door_y, heightmap) FROM room_models_custom WHERE id = {room}"
            )
        ),
        format!("custom_{room}2x0x")
    );
    assert_eq!(
        text(
            &hotel,
            &format!(
                "SELECT CONCAT_WS(',', user_id, name, x, y, type) FROM bots WHERE room_id = {room}"
            )
        ),
        "1,Bob,6,7,bartender"
    );
    assert_eq!(
        text(
            &hotel,
            "SELECT CAST(credits AS CHAR) FROM users WHERE id = 1"
        ),
        "70"
    );
    // What it is like is as it was.
    assert_eq!(
        text(
            &hotel,
            "SELECT CAST(COUNT(*) AS CHAR) FROM items WHERE room_id = 5"
        ),
        "4"
    );

    assert_eq!(hotel.store.buy_room(&sale()).unwrap(), Sold::TooMany(1));
}

#[test]
fn whoever_gets_no_room_pays_nothing() {
    let Some(hotel) = hotel() else { return };
    let gone = Sale { room: 6, ..sale() };
    let dear = Sale {
        credits: 101,
        ..sale()
    };
    assert_eq!(hotel.store.buy_room(&gone).unwrap(), Sold::NoRoom);
    assert_eq!(hotel.store.buy_room(&dear).unwrap(), Sold::TooPoor);
    let left = "SELECT CONCAT((SELECT credits FROM users WHERE id = 1), ',', \
         (SELECT amount FROM users_currency WHERE user_id = 1 AND type = 5), ',', \
         (SELECT COUNT(*) FROM rooms))";
    assert_eq!(text(&hotel, left), "100,10,1");

    let plain = Sale {
        has_bots: false,
        is_spared_credits: true,
        is_spared_points: true,
        ..dear
    };
    assert!(
        matches!(hotel.store.buy_room(&plain).unwrap(), Sold::Done { paid, .. } if paid.is_empty())
    );
    assert_eq!(text(&hotel, left), "100,10,2");
    assert_eq!(text(&hotel, "SELECT CAST(COUNT(*) AS CHAR) FROM bots"), "1");
}

#[test]
fn a_room_is_named_after_whoever_buys_it() {
    let Some(hotel) = hotel() else { return };
    let longest = format!("%username% {}", "x".repeat(49));
    hotel.run("UPDATE rooms SET description = 'Home of %username%' WHERE id = 5");
    for (called, name) in [
        ("%username%s house", "ones house".to_owned()),
        ("At %username%'s, %username%", "At one's, one".to_owned()),
        (
            &longest,
            format!("a-name-of-twenty-five-too {}", "x".repeat(34)),
        ),
    ] {
        hotel.run(&format!(
            "UPDATE rooms SET name = '{}' WHERE id = 5",
            called.replace('\'', "''")
        ));
        let sale = Sale {
            name: if called == longest {
                "a-name-of-twenty-five-too".to_owned()
            } else {
                "one".to_owned()
            },
            most: 9,
            credits: 0,
            points: 0,
            ..sale()
        };
        let Sold::Done {
            room, name: told, ..
        } = hotel.store.buy_room(&sale).unwrap()
        else {
            panic!("they can have it");
        };
        assert_eq!(told, name);
        let kept = format!("SELECT name FROM rooms WHERE id = {room}");
        assert_eq!(text(&hotel, &kept), name);
        assert_eq!(text(&hotel, "SELECT name FROM rooms WHERE id = 5"), called);
        let kept = format!("SELECT description FROM rooms WHERE id = {room}");
        assert_eq!(text(&hotel, &kept), format!("Home of {}", sale.name));
    }
}

#[test]
fn a_room_is_put_up_for_sale() {
    let Some(hotel) = hotel() else { return };
    let listing = |room| ForSale {
        room,
        parent: -1,
        min_rank: 3,
        credits: 12,
        points: 2,
        currency: 5,
    };
    assert_eq!(hotel.store.list_room(&listing(6)).unwrap(), None);
    let number = hotel.store.list_room(&listing(5)).unwrap().unwrap();
    let assortment = hotel.store.assortment().unwrap();
    let page = assortment
        .pages
        .iter()
        .find(|page| page.id == number)
        .unwrap();
    assert_eq!(
        (
            page.name.as_str(),
            page.caption.as_str(),
            page.room,
            page.min_rank
        ),
        ("room_bundle_5", "Room Bundle: Fine room", 5, 3)
    );
    assert!(page.is_enabled && page.is_visible);
    let offer = assortment
        .offers
        .iter()
        .find(|offer| offer.page == number)
        .unwrap();
    assert_eq!((offer.credits, offer.points, offer.currency), (12, 2, 5));
    assert_eq!(offer.contents, "1:2;2:1;3:1;");
}

#[test]
fn a_page_for_a_room_there_is_not_never_sells_one_that_is_made_later() {
    let Some(hotel) = hotel() else { return };
    // As they come with a new hotel, which has no rooms yet.
    hotel.run(
        "INSERT INTO catalog_pages (id, parent_id, caption, page_layout, room_id, page_headline, \
             page_teaser, page_special, page_text1, page_text2, page_text_details, page_text_teaser) VALUES
             (10, -1, 'Ours', 'room_bundle', 5, '', '', '', '', '', '', ''),
             (11, -1, 'Chill', 'room_bundle', 6, '', '', '', '', '', '', '');
         INSERT INTO catalog_items (id, item_ids, page_id, catalog_name) VALUES
             (20, '1', 10, 'ours'), (21, '1', 11, 'chill');",
    );
    let sold = || {
        let pages = hotel.store.assortment().unwrap().pages;
        let sold = pages
            .iter()
            .map(|page| (page.id, page.room, page.is_enabled));
        sold.collect::<Vec<_>>()
    };
    assert_eq!(sold(), [(10, 5, true), (11, 0, false)]);

    // Somebody makes the room that has the number.
    hotel.run(
        "INSERT INTO rooms (id, owner_id, owner_name, name, description) VALUES (6, 2, 'two', 'Mine', '');",
    );
    assert_eq!(sold(), [(10, 5, true), (11, 0, false)]);
    let stored =
        "SELECT CONCAT_WS(',', room_id, visible, enabled) FROM catalog_pages WHERE id = 11";
    assert_eq!(hotel.ask(stored), "0,0,0");
}

#[test]
fn whoever_runs_the_hotel_hears_of_a_players_room_that_is_for_sale() {
    let Some(hotel) = hotel() else { return };
    hotel.run(
        "INSERT INTO permission_ranks (id, rank_name, level, badge) VALUES (1, 'Member', 1, ''), (4, 'Support', 4, '');
         ALTER TABLE permission_definitions ADD COLUMN IF NOT EXISTS rank_1 TINYINT NOT NULL DEFAULT 0,
             ADD COLUMN IF NOT EXISTS rank_4 TINYINT NOT NULL DEFAULT 0;
         INSERT INTO permission_definitions (permission_key, max_value, comment, rank_1, rank_4) VALUES
             ('acc_supporttool', 1, '', 0, 1);
         UPDATE users SET `rank` = 1;
         INSERT INTO users (id, username, password, account_created, ip_register, ip_current, `rank`) VALUES
             (3, 'staff', '', 0, '', '', 4);
         INSERT INTO rooms (id, owner_id, owner_name, name, description) VALUES
             (6, 3, 'staff', 'Built for it', ''), (7, 99, '', 'Of nobody', '');
         INSERT INTO catalog_pages (id, parent_id, caption, page_layout, room_id, enabled, page_headline, \
             page_teaser, page_special, page_text1, page_text2, page_text_details, page_text_teaser) VALUES
             (10, -1, 'Players', 'room_bundle', 5, '1', '', '', '', '', '', '', ''),
             (11, -1, 'Staff', 'room_bundle', 6, '1', '', '', '', '', '', '', ''),
             (12, -1, 'Nobodys', 'room_bundle', 7, '1', '', '', '', '', '', '', ''),
             (13, -1, 'Closed', 'room_bundle', 5, '0', '', '', '', '', '', '', ''),
             (14, -1, 'Chairs', 'default_3x3', 5, '1', '', '', '', '', '', '', '');",
    );
    let assortment = hotel.store.assortment().unwrap();
    let players = PlayersRoom {
        page: 10,
        room: 5,
        owner: "two".to_owned(),
    };
    assert_eq!(assortment.players_rooms, [players]);
    // It may be meant, so it is still for sale.
    let page = assortment.pages.iter().find(|page| page.id == 10).unwrap();
    assert_eq!((page.room, page.is_enabled), (5, true));
}
