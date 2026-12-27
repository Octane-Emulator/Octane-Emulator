//! Friends, who would like to be, and the headings they are kept under.

use polaris_server::friend::{Asker, Heading, Prospect, Whom};
use polaris_server::store::{Caller, Login, Store};

use crate::fixture::Fixture;

const PEOPLE: &str = "
INSERT INTO users (id, username, password, account_created, ip_register, ip_current, `rank`, look, motto)
    VALUES (1, 'Ada', '', 0, '', '', 1, 'hd-1', 'one'), (2, 'Zoe', '', 0, '', '', 2, 'hd-2', 'two'),
           (3, 'Bo_b', '', 0, '', '', 7, 'hd-3', ''), (4, 'Boxb', '', 0, '', '', 1, 'hd-4', '');
INSERT INTO permission_ranks (id, rank_name, level, badge, prefix, prefix_color, log_commands)
    VALUES (1, 'User', 1, '', '', '', '0');
INSERT INTO users_settings (user_id, max_friends, block_friendrequests)
    VALUES (1, 300, '0'), (2, 200, '1'), (3, 300, '0'), (4, 300, '0');
";

fn hotel_with_people() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(PEOPLE);
    Some(hotel)
}

fn rows(hotel: &Fixture) -> String {
    hotel.ask(
        "SELECT COALESCE(GROUP_CONCAT(user_one_id, '-', user_two_id, ' ', relation, ' ', category \
             ORDER BY user_one_id, user_two_id SEPARATOR '; '), '') FROM messenger_friendships",
    )
}

#[test]
fn whoever_was_asked_can_say_yes_once() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    for _ in 0..2 {
        store.ask_for_friendship(1, 2).unwrap();
    }
    store.ask_for_friendship(3, 2).unwrap();
    let names = |askers: Vec<Asker>| -> Vec<_> { askers.into_iter().map(|a| a.name).collect() };
    assert_eq!(names(store.askers(2).unwrap()), ["Ada", "Bo_b"]);

    assert!(!store.befriend(2, 1, 50).unwrap(), "nobody asked that");
    assert!(store.befriend(1, 2, 50).unwrap());
    assert!(!store.befriend(1, 2, 60).unwrap());
    assert_eq!(rows(&hotel), "1-2 0 0; 2-1 0 0");
    let since = "SELECT GROUP_CONCAT(DISTINCT friends_since) FROM messenger_friendships";
    assert_eq!(hotel.ask(since), "50");
    assert_eq!(names(store.askers(2).unwrap()), ["Bo_b"]);

    let zoe = store.friend_in(1, 2).unwrap().unwrap();
    assert_eq!((zoe.name.as_str(), zoe.motto.as_str()), ("Zoe", "two"));
    assert_eq!(store.friend_in(1, 3).unwrap(), None);
    store.unfriend(2, 1).unwrap();
    assert_eq!(rows(&hotel), "");
}

#[test]
fn what_was_asked_is_forgotten_both_ways() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let asked = [(1, 2), (2, 1), (3, 2), (4, 2), (2, 4)];
    for (asker, user) in asked {
        store.ask_for_friendship(asker, user).unwrap();
    }
    let left = || hotel.ask("SELECT COUNT(*) FROM messenger_friendrequests");
    store.forget_requests(1, 2).unwrap();
    assert_eq!(left(), "3");
    store.forget_all_requests(2).unwrap();
    assert_eq!(left(), "1");
}

#[test]
fn somebody_is_looked_up_before_they_are_asked() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    hotel.run(
        "INSERT INTO messenger_friendships (user_one_id, user_two_id) VALUES (2, 3), (3, 2), (2, 4);
         INSERT INTO users_blocked (user_id, target_id) VALUES (2, 1);
         INSERT INTO messenger_friendrequests (user_to_id, user_from_id) VALUES (1, 2);",
    );
    let zoe = Prospect {
        id: 2,
        rank: 2,
        friends: 2,
        most: 200,
        blocks_requests: true,
        blocks_asker: true,
        is_asked: false,
        has_asked: true,
    };
    assert_eq!(store.prospect(&Whom::User(2), 1).unwrap(), Some(zoe));
    let called = Whom::Called("Zoe".to_owned());
    assert_eq!(store.prospect(&called, 1).unwrap(), Some(zoe));
    let other = store.prospect(&called, 3).unwrap().unwrap();
    assert!(!other.blocks_asker && !other.has_asked && !other.is_asked);
    assert_eq!(store.prospect(&Whom::User(9), 1).unwrap(), None);
    // A number is not taken for the beginning of a name, nor a name for a number.
    let called = Whom::Called("2".to_owned());
    assert_eq!(store.prospect(&called, 1).unwrap(), None);
}

#[test]
fn friends_are_under_the_headings_they_were_put_under() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    hotel.run("INSERT INTO messenger_friendships (user_one_id, user_two_id) VALUES (1, 2), (2, 1), (1, 3), (1, 99), (1, 1)");
    let work = store.add_heading(1, "Work").unwrap();
    let home = store.add_heading(1, "Home").unwrap();
    assert!(work > 0 && home > work);
    store.move_friend(1, 2, work).unwrap();
    store.move_friend(1, 3, home).unwrap();
    store.set_relation(1, 2, 3).unwrap();
    store.rename_heading(1, work, "work").unwrap();
    // It is not theirs.
    store.rename_heading(2, home, "mine").unwrap();
    store.drop_heading(1, home).unwrap();

    hotel.run("UPDATE users SET auth_ticket = 'a-ticket' WHERE id = 1;");
    let ticket = polaris_session::ticket::validate("a-ticket").unwrap();
    let caller = Caller {
        address: "203.0.113.7".parse().unwrap(),
        machine: String::new(),
    };
    let login = store.redeem(&ticket, &caller, 2_000_000_000).unwrap();
    let Login::Known(account) = login else {
        panic!("{login:?}");
    };
    let heading = Heading {
        id: work,
        name: "work".to_owned(),
    };
    assert_eq!(account.friends.headings, [heading]);
    assert_eq!(account.friends.most, 300);
    let friends: Vec<_> = account.friends.friends.values().collect();
    let shown: Vec<_> = friends
        .iter()
        .map(|f| (f.id, f.relation, f.heading))
        .collect();
    assert_eq!(shown, [(2, 3, work), (3, 0, 0)]);
}

#[test]
fn people_are_found_by_how_their_names_begin() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let found = |beginning: &str, most| -> Vec<String> {
        let people = hotel.store.people_called(beginning, most).unwrap();
        people.into_iter().map(|person| person.name).collect()
    };
    assert_eq!(found("Bo", 50), ["Bo_b", "Boxb"]);
    assert_eq!(found("Bo_", 50), ["Bo_b"]);
    assert_eq!(found("%", 50), [""; 0]);
    assert_eq!(found("Bo", 1).len(), 1);
    assert_eq!(found("Bo", 0), [""; 0]);
}
