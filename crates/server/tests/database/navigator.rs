//! Finding rooms, and how people have their navigator.

use std::collections::HashMap;

use octane_server::navigator::{
    Field, ListMode, Listing, Personal, Search, Seeker, Shelf, Shown, Window,
};
use octane_server::room::Access;
use octane_server::store::{Caller, Login, Store};

use crate::fixture::Fixture;

const NOW: i64 = 2_000_000_000;

/// Rooms with names that are hard to look for, of four people who are not all in.
const ROOMS: &str = "
INSERT INTO users (id, username, password, account_created, ip_register, ip_current, online)
    VALUES (1, 'Ada', '', 0, '', '', '1'), (2, 'lab', '', 0, '', '', '0'),
        (3, 'Bo-b', '', 0, '', '', '0'), (4, 'ÉCOLE', '', 0, '', '', '0');
INSERT INTO permission_ranks (id, rank_name, level, badge, prefix, prefix_color, log_commands)
    VALUES (1, 'User', 1, '', '', '', '0');
INSERT INTO guilds (id, user_id, name, room_id, rights, badge, date_created)
    VALUES (1, 1, 'The Lab', 0, '1', 'b01', 0), (2, 1, 'Collaboration', 0, '1', 'b02', 0);
INSERT INTO rooms (id, owner_id, owner_name, name, description, state, users, category, score, tags,
        is_public, guild_id, is_staff_picked)
    VALUES (1, 1, 'Ada', 'Wired lab', 'a_b', 'open', 0, 1, 3, 'fun;Trade', '0', 1, '0'),
        (2, 2, 'lab', 'Collaboration', '50% off', 'open', 0, 1, 1, 'lab', '0', 2, '0'),
        (3, 2, 'lab', '(Café)', 'axb', 'invisible', 2, 2, 0, '', '0', 9, '0'),
        (4, 3, 'Bo-b', 'lab.2', '50 off', 'locked', 3, 2, 9, 'a_b;50%', '0', 0, '1'),
        (5, 4, 'ÉCOLE', 'ÉCOLE', 'nothing', 'friends_only', 0, 1, 0, ';x;', '1', 0, '0'),
        (6, 3, 'Bo-b', 'aXb LABS', 'back\\\\slash', 'password', 0, 1, 0, 'axb', '0', 0, '0'),
        (7, 4, 'ÉCOLE', 'a.b', '', 'open', 0, 1, 0, 'école', '0', 0, '0');
INSERT INTO room_promotions (room_id, title, description, end_timestamp)
    VALUES (6, 'Big', 'Party', 2000000600), (7, 'Old', 'Party', 1999999999);
";

fn seeker(user: i32) -> Seeker {
    Seeker {
        user,
        now: NOW,
        crowds: HashMap::from([(3, 2), (4, 3)]),
        ..Seeker::default()
    }
}

fn on(hotel: &Fixture, shelf: &Shelf, seeker: &Seeker) -> Vec<i32> {
    let rooms = hotel.store.shelf(shelf, seeker).unwrap();
    rooms.iter().map(|room| room.id).collect()
}

fn count(hotel: &Fixture, rows: &str) -> String {
    hotel.ask(&format!("SELECT COUNT(*) FROM {rows}"))
}

fn navigator_of(hotel: &Fixture, ticket: &str) -> Personal {
    let ticket = octane_session::ticket::validate(ticket).unwrap();
    let caller = Caller {
        address: "203.0.113.7".parse().unwrap(),
        machine: String::new(),
    };
    match hotel.store.redeem(&ticket, &caller, NOW).unwrap() {
        Login::Known(account) => account.navigator,
        login => panic!("they are not let in: {login:?}"),
    }
}

fn sorted(mut ids: Vec<i32>) -> Vec<i32> {
    ids.sort_unstable();
    ids
}

fn everything() -> Shelf {
    Shelf::These((1..=7).collect())
}

#[test]
fn a_room_is_listed_whole() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(ROOMS);
    let rooms = hotel.store.shelf(&everything(), &seeker(1)).unwrap();
    let find = |id| -> &Listing { rooms.iter().find(|room| room.id == id).unwrap() };

    let one = find(1);
    assert_eq!((one.owner_id, one.owner_name.as_str()), (1, "Ada"));
    assert_eq!(
        (one.access, one.people, one.max_users),
        (Access::Open, 0, 25)
    );
    assert_eq!((one.score, one.category, one.is_public), (3, 1, false));
    assert_eq!(one.tags, ["fun", "Trade"]);
    let group = one.group.as_ref().unwrap();
    assert_eq!(
        (group.id, group.name.as_str(), group.badge.as_str()),
        (1, "The Lab", "b01")
    );
    assert_eq!(one.event, None);

    // Its group is gone, and how many people are in it is for the hotel to say.
    let three = find(3);
    assert_eq!(three.group.as_ref().unwrap().id, 0);
    assert_eq!(three.people, 2);
    assert_eq!(find(4).group, None);
    let event = find(6).event.as_ref().unwrap();
    assert_eq!((event.title.as_str(), event.until), ("Big", NOW + 600));
    assert_eq!(find(7).event, None, "that is over");
}

#[test]
fn rooms_are_found_by_what_somebody_has_to_do_with_them() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(ROOMS);
    hotel.run(
        "
INSERT INTO users_favorite_rooms (user_id, room_id) VALUES (1, 2), (1, 3), (2, 3);
INSERT INTO room_rights (room_id, user_id) VALUES (4, 1), (7, 1), (4, 2);
INSERT INTO guilds_members (guild_id, user_id, level_id, member_since)
    VALUES (1, 2, 2, 0), (2, 2, 3, 0);
INSERT INTO messenger_friendships (user_one_id, user_two_id) VALUES (1, 2), (3, 1), (2, 4);
INSERT INTO room_enter_log (room_id, user_id, timestamp, exit_timestamp)
    VALUES (2, 1, 1999999000, 0), (4, 1, 1999999500, 0), (2, 1, 1999999400, 0),
        (1, 1, 1999999900, 0), (6, 1, 1999000000, 0), (7, 2, 1999999900, 0);
",
    );
    let one = seeker(1);
    let ids = |shelf: Shelf| on(&hotel, &shelf, &one);

    // The hotel's own, where people are, where something is on, and those of Ada, who is in.
    assert_eq!(sorted(ids(Shelf::AtHand)), [1, 3, 4, 5, 6]);
    assert_eq!(sorted(ids(Shelf::Crowded)), [3, 4]);
    assert_eq!(ids(Shelf::Public), [5]);
    assert_eq!(ids(Shelf::WithEvents), [6]);
    assert_eq!(ids(Shelf::Own), [1]);
    assert_eq!(ids(Shelf::Visited(10)), [4, 2]);
    assert_eq!(ids(Shelf::WithRights), [7, 4]);
    let liked = |with_hidden| ids(Shelf::BestLiked { with_hidden });
    assert_eq!(liked(true)[..3], [4, 1, 2]);
    assert!(liked(true).contains(&3) && !liked(false).contains(&3));
    assert_eq!(ids(Shelf::These(Vec::new())), [0; 0]);

    // Room 3 is hidden from all but its owner and those to whom every room is theirs.
    assert_eq!(ids(Shelf::Favourites), [2]);
    assert_eq!(on(&hotel, &Shelf::Favourites, &seeker(2)), [3]);
    let staff = Seeker {
        owns_any: true,
        ..seeker(1)
    };
    assert_eq!(sorted(on(&hotel, &Shelf::Favourites, &staff)), [2, 3]);
    let inside = Seeker {
        at_home_in: Some(3),
        ..seeker(1)
    };
    assert_eq!(sorted(on(&hotel, &Shelf::Favourites, &inside)), [2, 3]);

    // To the other group they have only asked to belong.
    assert_eq!(on(&hotel, &Shelf::OfGroups, &seeker(2)), [1]);

    let whereabouts = HashMap::from([(2, 4), (3, 6), (4, 1)]);
    let with_friends = Seeker {
        whereabouts,
        ..seeker(1)
    };
    assert_eq!(on(&hotel, &Shelf::WithFriends, &with_friends), [4]);

    let nobody_is_in = Seeker {
        crowds: HashMap::new(),
        ..seeker(1)
    };
    assert_eq!(on(&hotel, &Shelf::Crowded, &nobody_is_in), [0; 0]);
}

#[test]
fn the_database_finds_what_the_hotel_does() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(ROOMS);
    // In an old hotel, and so in the emulator over it, a room is found by its owner only when their name
    // is typed with the same capitals.
    hotel.run(
        "ALTER TABLE users MODIFY username VARCHAR(25) COLLATE utf8mb4_unicode_ci NOT NULL;\n",
    );
    let one = seeker(1);
    let mut rooms = hotel.store.shelf(&everything(), &one).unwrap();
    let texts = [
        "lab",
        "LAB",
        "labs",
        "(",
        "(café",
        "ÉCOLE",
        "école",
        "a.b",
        "a_b",
        "axb",
        "50%",
        "50",
        "%",
        "_",
        "\\",
        "back\\",
        "party",
        "big party",
        "ada",
        "bo-b",
        "b",
        "x",
        "",
        "collab",
        ".2",
        "[",
        "nothing",
        "the",
        "'; --",
        "trade",
        ";",
    ];
    let mut found_any = 0;
    for prefix in [
        "",
        "owner:",
        "roomname:",
        "tag:",
        "group:",
        "desc:",
        "promo:",
    ] {
        for text in texts {
            let search = Search::parse(&format!("{prefix}{text}"));
            if search.text.is_empty() {
                continue;
            }
            for (with_hidden, category) in [(true, None), (false, None), (true, Some(1))] {
                // Who comes first is the owner, and then the busiest, which here is as it is written.
                rooms.sort_by_key(|room| {
                    let is_owner = search.field == Field::Anything && search.names_owner(room);
                    (!is_owner, -room.people, room.id)
                });
                let ours: Vec<i32> = rooms
                    .iter()
                    .filter(|room| search.finds(room))
                    .filter(|room| with_hidden || room.access != Access::Invisible)
                    .filter(|room| category.is_none_or(|category| category == room.category))
                    .map(|room| room.id)
                    .collect();
                found_any += ours.len();
                let shelf = Shelf::Found {
                    search: search.clone(),
                    with_hidden,
                    category,
                    limit: 101,
                };
                assert_eq!(
                    on(&hotel, &shelf, &one),
                    ours,
                    "{search:?} {with_hidden} {category:?}"
                );
            }
        }
    }
    assert!(found_any > 100, "only {found_any} found");

    let shelf = Shelf::Found {
        search: Search::parse("lab"),
        with_hidden: true,
        category: None,
        limit: 2,
    };
    assert_eq!(on(&hotel, &shelf, &one), [3, 2]);
}

#[test]
fn a_room_to_meet_in_is_open_and_not_closed_to_them() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(ROOMS);
    hotel.run("INSERT INTO room_bans (room_id, user_id, ends) VALUES (1, 7, 2000000100);");
    let find = |rooms: &[i32], categories: &[i32], user| {
        hotel.store.welcoming(rooms, categories, user, NOW).unwrap()
    };
    assert_eq!(find(&[1, 3, 4, 6], &[1, 2], 8), Some(1));
    assert_eq!(find(&[1, 3, 4, 6], &[1, 2], 7), None);
    assert_eq!(find(&[1], &[2], 8), None);
    assert_eq!(find(&[], &[], 8), None);

    hotel.run("UPDATE rooms SET state = 'open' WHERE id = 5;");
    assert_eq!(find(&[5], &[], 8), Some(5), "the hotel's own are for all");
    hotel.run("UPDATE rooms SET builders_club_trial_locked = 1 WHERE id = 5;");
    assert_eq!(find(&[5], &[], 8), None);
}

#[test]
fn the_hotel_says_how_it_sorts_its_rooms() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(ROOMS);
    hotel.run(
        "
INSERT INTO navigator_flatcats (id, min_rank, caption_save, caption, max_user_count, order_num)
    VALUES (2, 5, 'staff', 'Staff', 50, 1), (1, 1, 'chat', 'Chat', 100, 2);
INSERT INTO navigator_publiccats (id, name, image, visible, order_num)
    VALUES (1, 'Staff picks', '1', '1', 3), (2, 'Gone', '0', '0', 1), (3, 'Games', '0', '1', 2);
INSERT INTO navigator_publics (public_cat_id, room_id, visible)
    VALUES (3, 5, '1'), (3, 1, '0'), (2, 1, '1');
INSERT INTO navigator_lifted_rooms (room_id, area_id, image, caption, order_num, visible)
    VALUES (1, 0, 'a.png', '', 2, '1'), (5, 3, '', 'Come', 1, '1'), (2, 0, '', '', 0, '0'),
        (99, 0, '', 'Nowhere', 0, '1');
",
    );
    let directory = hotel.store.directory().unwrap();
    let names: Vec<_> = directory
        .categories
        .iter()
        .map(|category| (category.id, category.saved_as.as_str(), category.min_rank))
        .collect();
    assert_eq!(names, [(1, "chat", 1), (2, "staff", 5)]);
    assert_eq!(directory.picks, [4]);
    let lifted: Vec<_> = directory
        .lifted
        .iter()
        .map(|lifted| (lifted.room, lifted.caption.as_str()))
        .collect();
    assert_eq!(lifted, [(5, "Come"), (1, "Wired lab")]);

    let directory = directory.with_picks_under(1);
    let publics: Vec<_> = directory
        .publics
        .iter()
        .map(|public| (public.id, public.mode, public.rooms.as_slice()))
        .collect();
    assert_eq!(
        publics,
        [
            (1, ListMode::Thumbnails, &[4][..]),
            (3, ListMode::List, &[5][..])
        ]
    );
}

#[test]
fn a_navigator_is_kept_as_somebody_leaves_it() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(ROOMS);
    hotel.run("UPDATE users SET auth_ticket = 'a-ticket' WHERE id = 1;");
    let store = &hotel.store;
    let mut window = Window {
        x: 1,
        y: -2,
        width: 3,
        height: 4,
        shows_searches: true,
    };
    store.keep_window(1, &window).unwrap();
    store.keep_window(1, &window).unwrap();
    window.x = 9;
    store.keep_window(1, &window).unwrap();
    assert_eq!(count(&hotel, "user_window_settings"), "1");

    let pictures = Shown {
        mode: ListMode::Thumbnails,
        is_closed: false,
    };
    let closed = Shown {
        mode: ListMode::List,
        is_closed: true,
    };
    store.keep_block(1, "popular", pictures).unwrap();
    store.keep_block(1, "popular", closed).unwrap();
    store.keep_block(1, "my", pictures).unwrap();

    let first = store.keep_search(1, "hotel_view", "ada").unwrap();
    let second = store.keep_search(1, "official_view", "").unwrap();
    store.forget_search(2, second).unwrap();
    store.forget_search(1, first).unwrap();

    let Personal {
        window: kept,
        blocks,
        searches,
        lacks_first,
    } = navigator_of(&hotel, "a-ticket");
    assert!(lacks_first, "nobody has given them any");
    assert_eq!(kept, window);
    let blocks: Vec<_> = blocks.into_iter().collect();
    assert_eq!(
        blocks,
        [("my".to_owned(), pictures), ("popular".to_owned(), closed)]
    );
    let searches: Vec<_> = searches.iter().map(|s| (s.id, s.view.as_str())).collect();
    assert_eq!(searches, [(second, "official_view")]);

    let given = store.give_first_searches(1).unwrap();
    let views: Vec<_> = given.iter().map(|search| search.view.as_str()).collect();
    assert_eq!(views, ["official-root", "my", "favorites"]);
    hotel.run("UPDATE users SET auth_ticket = 'another' WHERE id = 1;");
    let theirs = navigator_of(&hotel, "another");
    assert!(!theirs.lacks_first);
    assert_eq!(theirs.searches[1..], given);
}

#[test]
fn how_many_people_are_in_a_room_is_forgotten_when_the_hotel_opens() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(ROOMS);
    hotel.store.count_people(1, 12).unwrap();
    assert_eq!(count(&hotel, "rooms WHERE users = 12 AND id = 1"), "1");
    hotel.store.begin_anew(0).unwrap();
    assert_eq!(count(&hotel, "rooms WHERE users > 0"), "0");
}
