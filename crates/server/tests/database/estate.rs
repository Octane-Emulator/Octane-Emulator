//! Making rooms and being rid of them, and which ones people like.

use polaris_server::account::Account;
use polaris_server::room::Access;
use polaris_server::room::estate::{NewRoom, Plan, Wish};
use polaris_server::store::{Caller, Login, Store};

use crate::fixture::Fixture;

/// Two people who both know rooms 5 and 6, and all that can be known of a room.
const ROOMS: &str = "
INSERT INTO permission_ranks (id, rank_name, level, badge, prefix, prefix_color, log_commands,
        max_rooms, max_favourite_rooms)
    VALUES (1, 'User', 1, '', '', '', '0', 60, 40);
INSERT INTO users (id, username, password, account_created, ip_register, ip_current, home_room,
        auth_ticket)
    VALUES (1, 'Ada', '', 0, '', '', 5, 'Ticket-1'), (2, 'Bo', '', 0, '', '', 6, 'Ticket-2');
INSERT INTO room_models (name, door_x, door_y, door_dir, heightmap, public_items, club_only)
    VALUES ('model_a', 0, 1, 2, 'x000', '', '0'), ('model_c', 0, 1, 2, 'x000', '', '1');
INSERT INTO rooms (id, owner_id, owner_name, name, score) VALUES (5, 1, 'Ada', 'Five', 3),
    (6, 1, 'Ada', 'Six', 0);
INSERT INTO room_models_custom (id, name, door_x, door_y, door_dir, heightmap)
    VALUES (5, 'custom_5', 0, 0, 2, 'x0'), (6, 'custom_6', 0, 0, 2, 'x0');
INSERT INTO room_rights (room_id, user_id) VALUES (5, 2), (6, 2);
INSERT INTO room_votes (room_id, user_id) VALUES (5, 2), (6, 2);
INSERT INTO room_bans (room_id, user_id, ends) VALUES (5, 2, 9), (6, 2, 9);
INSERT INTO room_wordfilter (room_id, word) VALUES (5, 'x'), (6, 'x');
INSERT INTO users_favorite_rooms (user_id, room_id) VALUES (2, 6), (2, 5), (1, 5);
INSERT INTO room_furni_wired_variables (room_id, furni_id, variable_item_id) VALUES (5, 1, 2), (6, 1, 2);
INSERT INTO room_user_wired_variables (room_id, user_id, variable_item_id) VALUES (5, 7, 2), (6, 7, 2);
INSERT INTO room_wired_variables (room_id, variable_item_id) VALUES (5, 2), (6, 2);
INSERT INTO room_wired_array_values (room_id, variable_item_id, owner_type, owner_id) VALUES (5, 2, 1, 5), (6, 2, 1, 6);
INSERT INTO room_wired_array_entries (room_id, variable_item_id, owner_type, owner_id, entry_index, entry_data)
    VALUES (5, 2, 1, 5, 0, '{}'), (6, 2, 1, 6, 0, '{}');
INSERT INTO room_competition_entries (id, competition_id, room_id, user_id)
    VALUES (50, 1, 5, 1), (51, 2, 5, 1), (60, 1, 6, 2);
INSERT INTO room_competition_votes (competition_id, entry_id, user_id)
    VALUES (1, 50, 2), (2, 51, 2), (1, 60, 2);
";

fn hotel_with_rooms() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(ROOMS);
    Some(hotel)
}

fn count(hotel: &Fixture, rows: &str) -> String {
    hotel.ask(&format!("SELECT COUNT(*) FROM {rows}"))
}

fn account_of(hotel: &Fixture, ticket: &str) -> Account {
    let ticket = polaris_session::ticket::validate(ticket).unwrap();
    let caller = Caller {
        address: "203.0.113.7".parse().unwrap(),
        machine: String::new(),
    };
    match hotel.store.redeem(&ticket, &caller, 1_000).unwrap() {
        Login::Known(account) => *account,
        login => panic!("they are not let in: {login:?}"),
    }
}

#[test]
fn a_new_room_is_as_its_owner_wants_it() {
    let Some(hotel) = hotel_with_rooms() else {
        return;
    };
    assert_eq!(hotel.store.count_rooms(1).unwrap(), 2);
    assert_eq!(hotel.store.count_rooms(2).unwrap(), 0);
    let new = NewRoom {
        owner: 2,
        owner_name: "Bo".to_owned(),
        wish: Wish {
            name: "Café 😀".to_owned(),
            description: "it's a \\ place".to_owned(),
            plan: "model_a".to_owned(),
            category: 3,
            max_users: 40,
            trade_mode: 2,
        },
    };
    let id = hotel.store.create_room(&new, 1_234).unwrap();
    assert_eq!(hotel.store.count_rooms(2).unwrap(), 1);
    hotel.store.set_roller_speed(id, -1).unwrap();
    let (room, standing) = hotel.store.room(id, 2, 1_000).unwrap().unwrap();
    assert_eq!(room.roller_speed, -1);
    assert!(standing.is_owner && !standing.may_like());
    assert_eq!((room.id, room.owner_id, room.score), (id, 2, 0));
    assert_eq!(
        (room.owner_name.as_str(), room.access),
        ("Bo", Access::Open)
    );
    assert_eq!(
        (room.name, room.description),
        (new.wish.name, new.wish.description)
    );
    assert_eq!((room.category, room.max_users, room.trade_mode), (3, 40, 2));
    let rest = format!("SELECT CONCAT_WS(' ', model, date_created) FROM rooms WHERE id = {id}");
    assert_eq!(hotel.ask(&rest), "model_a 1234");
}

#[test]
fn the_floor_plans_are_known_with_who_they_are_for() {
    let Some(hotel) = hotel_with_rooms() else {
        return;
    };
    let mut plans = hotel.store.directory().unwrap().plans;
    plans.sort_by(|a, b| a.name.cmp(&b.name));
    let plan = |name: &str, is_for_club| Plan {
        name: name.to_owned(),
        is_for_club,
    };
    assert_eq!(plans, [plan("model_a", false), plan("model_c", true)]);
}

#[test]
fn nothing_is_left_of_a_room_and_everything_of_the_others() {
    let Some(hotel) = hotel_with_rooms() else {
        return;
    };
    hotel.store.delete_room(5).unwrap();
    assert_eq!(hotel.ask("SELECT GROUP_CONCAT(id) FROM rooms"), "6");
    assert_eq!(
        hotel.ask("SELECT GROUP_CONCAT(id) FROM room_models_custom"),
        "6"
    );
    for table in [
        "room_rights",
        "room_votes",
        "room_bans",
        "room_wordfilter",
        "users_favorite_rooms",
        "room_competition_entries",
        "room_furni_wired_variables",
        "room_user_wired_variables",
        "room_wired_variables",
        "room_wired_array_values",
        "room_wired_array_entries",
    ] {
        let left = hotel.ask(&format!("SELECT GROUP_CONCAT(room_id) FROM {table}"));
        assert_eq!(left, "6", "{table}");
    }
    let votes = hotel.ask("SELECT GROUP_CONCAT(entry_id) FROM room_competition_votes");
    assert_eq!(votes, "60");
    let homes = hotel.ask("SELECT GROUP_CONCAT(home_room ORDER BY id) FROM users");
    assert_eq!(homes, "0,6");
}

#[test]
fn only_what_is_on_loan_in_the_room_goes() {
    let Some(hotel) = hotel_with_rooms() else {
        return;
    };
    hotel.run(
        "
INSERT INTO items (id, user_id, room_id, item_id) VALUES (1, 1, 5, 1), (2, 1, 5, 1), (3, 1, 6, 1);
INSERT INTO builders_club_items (item_id, user_id, room_id) VALUES (2, 1, 5), (3, 1, 6);
",
    );
    hotel.store.end_loans(5).unwrap();
    assert_eq!(
        hotel.ask("SELECT GROUP_CONCAT(id ORDER BY id) FROM items"),
        "1,3"
    );
    let loans = hotel.ask("SELECT GROUP_CONCAT(item_id) FROM builders_club_items");
    assert_eq!(loans, "3");
}

#[test]
fn what_people_think_of_rooms_is_written_down() {
    let Some(hotel) = hotel_with_rooms() else {
        return;
    };
    let account = account_of(&hotel, "Ticket-2");
    assert_eq!(account.favourites, [5, 6]);
    assert_eq!(
        (account.rank.most_rooms, account.rank.most_favourites),
        (60, 40)
    );

    hotel.store.set_favourite(2, 5, false).unwrap();
    hotel.store.set_favourite(2, 9, true).unwrap();
    hotel.store.set_favourite(2, 9, true).unwrap();
    let rooms =
        "SELECT GROUP_CONCAT(room_id ORDER BY room_id) FROM users_favorite_rooms WHERE user_id = ";
    assert_eq!(hotel.ask(&format!("{rooms}2")), "6,9");
    assert_eq!(hotel.ask(&format!("{rooms}1")), "5");

    hotel.store.set_home(2, 77).unwrap();
    let homes = hotel.ask("SELECT GROUP_CONCAT(home_room ORDER BY id) FROM users");
    assert_eq!(homes, "5,77");

    let may_like = |user| {
        hotel
            .store
            .room(5, user, 1_000)
            .unwrap()
            .unwrap()
            .1
            .may_like()
    };
    assert!(may_like(3));
    hotel.store.like_room(5, 3).unwrap();
    assert!(!may_like(3));
    assert_eq!(hotel.ask("SELECT score FROM rooms WHERE id = 5"), "4");
    assert_eq!(count(&hotel, "room_votes WHERE room_id = 5"), "2");

    hotel.store.classify_room(5, 8, 1).unwrap();
    let rooms = "SELECT GROUP_CONCAT(CONCAT(category, '/', trade_mode) ORDER BY id) FROM rooms";
    assert_eq!(hotel.ask(rooms), "8/1,1/2");
}
