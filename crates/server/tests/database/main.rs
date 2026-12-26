//! The hotel's questions, asked of a real MariaDB with the emulator's own tables.
//!
//! These need a server, and are skipped when `POLARIS_TEST_DB_HOST` is unset. CI has one: see the
//! `database` job in `.github/workflows/ci.yml`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stderr
)]

mod fixture;

use std::sync::Barrier;

use polaris_game::IdleChoice;
use polaris_game::room::profile::{Gender, Group};
use polaris_server::account::Grant;
use polaris_server::room::{Access, GroupRank, Standing};
use polaris_server::store::{Caller, Login, Store, StoreError};
use polaris_session::{Ticket, ticket};

use fixture::Fixture;

const NOW: i64 = 1_000;

/// A user 7 with everything set to something, in a hotel with two ranks.
const PEOPLE: &str = "
INSERT INTO permission_ranks (id, rank_name, level, badge, prefix, prefix_color)
    VALUES (1, 'User', 1, '', '', ''), (2, 'Staff', 5, 'ADM', 'STF', '#ff0000');
INSERT INTO permission_definitions (permission_key, max_value, comment, rank_1, rank_2)
    VALUES ('acc_one', 1, '', 0, 1), ('acc_own', 2, '', 2, 2), ('acc_none', 1, '', 0, 0);
INSERT INTO guilds (id, user_id, name, room_id, rights, badge, date_created)
    VALUES (3, 1, 'The Group', 0, '1', 'b0101', 0);
INSERT INTO users (id, username, password, account_created, ip_register, ip_current, motto, look,
        gender, `rank`, home_room, auth_ticket, background_id, background_stand_id,
        background_overlay_id, background_card_id, background_border_id,
        profile_avatar_direction, profile_avatar_offset_x, profile_avatar_offset_y)
    VALUES (7, 'Séb', '', 0, '', '', 'héllo', 'hd-1', 'F', 2, 50, 'Ticket-7',
        1, 2, 3, 4, 5, 4, -6, 7);
INSERT INTO users_settings (user_id, achievement_score, respects_received, daily_respect_points,
        daily_pet_respect_points, daily_respect_replenishes, can_trade, perk_trade, nux,
        guild_id, club_expire_timestamp, volume_system, volume_wired, hide_online, chat_color,
        chat_font_size)
    VALUES (7, 90, 11, 2, 3, 1, '1', '0', '1', 3, 2000, 55, 66, '1', 23, 4);
INSERT INTO user_prefixes (user_id, text, color, icon, effect, font, active)
    VALUES (7, 'OLD', '', '', '', '', 0), (7, 'NEW', '#fff', 'star', 'glow', 'bold', 1);
INSERT INTO user_nick_icons (user_id, icon_key, active) VALUES (7, 'heart', 1);
INSERT INTO user_visual_settings (user_id, display_order) VALUES (7, 'name-icon-prefix');
";

fn caller() -> Caller {
    Caller {
        address: "203.0.113.7".parse().unwrap(),
        machine: "a-machine".to_owned(),
    }
}

fn ticket(text: &str) -> Ticket {
    ticket::validate(text).unwrap()
}

#[test]
fn an_account_is_read_whole() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);

    let Login::Known(account) = hotel
        .store
        .redeem(&ticket("Ticket-7"), &caller(), NOW)
        .unwrap()
    else {
        panic!("they are not known");
    };

    assert_eq!((account.id, account.name.as_str()), (7, "Séb"));
    assert_eq!(account.motto, "héllo");
    assert_eq!(account.figure, "hd-1");
    assert_eq!(account.gender, Gender::Female);
    assert_eq!(account.home_room, 50);
    assert!(account.has_seen_the_tour);
    let backdrop = account.backdrop;
    assert_eq!(
        [
            backdrop.background,
            backdrop.stand,
            backdrop.overlay,
            backdrop.card,
            backdrop.border
        ],
        [1, 2, 3, 4, 5]
    );
    let pose = account.pose;
    assert_eq!([pose.direction, pose.offset_x, pose.offset_y], [4, -6, 7]);
    let style = &account.name_style;
    assert_eq!(
        [
            &style.icon,
            &style.prefix,
            &style.prefix_colour,
            &style.prefix_icon,
            &style.prefix_effect,
            &style.prefix_font,
            &style.order,
        ],
        [
            "heart",
            "NEW",
            "#fff",
            "star",
            "glow",
            "bold",
            "name-icon-prefix"
        ]
    );
    assert_eq!(
        account.favourite_group,
        Some(Group {
            id: 3,
            name: "The Group".to_owned()
        })
    );
    assert_eq!(account.achievement_score, 90);
    let respect = account.respect;
    assert_eq!(
        [
            respect.received,
            respect.for_people,
            respect.for_pets,
            respect.replenishes_left
        ],
        [11, 2, 3, 1]
    );
    assert!(account.is_in_club(1999) && !account.is_in_club(2000));
    assert!(account.may_trade && !account.has_earned_trading);
    assert_eq!(account.preferences.volumes.system, 55);
    assert_eq!(account.preferences.volumes.wired, 66);
    assert!(account.preferences.privacy.hides_online);
    assert_eq!(account.preferences.chat_bubble, 23);
    assert_eq!(account.preferences.chat_text_size, Some(4));

    let rank = &account.rank;
    assert_eq!((rank.id, rank.level), (2, 5));
    assert_eq!(
        [&rank.name, &rank.badge, &rank.prefix, &rank.prefix_colour],
        ["Staff", "ADM", "STF", "#ff0000"]
    );
    let permissions: Vec<_> = rank
        .permissions
        .iter()
        .map(|(key, grant)| (key.as_str(), *grant))
        .collect();
    assert_eq!(
        permissions,
        [
            ("acc_none", Grant::Denied),
            ("acc_one", Grant::Held),
            ("acc_own", Grant::InOwnRooms),
        ]
    );
}

/// Websites leave the settings to the hotel.
#[test]
fn an_account_without_settings_gets_them() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    hotel.run("DELETE FROM users_settings;\n");
    let login = hotel.store.redeem(&ticket("Ticket-7"), &caller(), NOW);
    assert!(matches!(login, Ok(Login::Known(_))), "{login:?}");
    assert_eq!(hotel.ask("SELECT user_id FROM users_settings"), "7");
    if let Ok(Login::Known(account)) = login {
        assert_eq!(account.preferences.chat_text_size, None, "not chosen yet");
    }
}

/// The column takes `é` for `e` and `A` for `a`; the hotel does not.
#[test]
fn only_the_very_same_ticket_will_do_and_only_once() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    let redeem = |text| hotel.store.redeem(&ticket(text), &caller(), NOW).unwrap();

    for wrong in ["ticket-7", "TICKET-7", "Tickét-7", "Ticket-"] {
        assert_eq!(redeem(wrong), Login::UnknownTicket, "{wrong}");
    }
    assert!(matches!(redeem("Ticket-7"), Login::Known(_)));
    assert_eq!(redeem("Ticket-7"), Login::UnknownTicket);
}

#[test]
fn of_two_who_hold_the_same_ticket_one_gets_in() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    let together = Barrier::new(8);
    let got_in = std::thread::scope(|scope| {
        let clients: Vec<_> = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    together.wait();
                    let login = hotel.store.redeem(&ticket("Ticket-7"), &caller(), NOW);
                    matches!(login.unwrap(), Login::Known(_))
                })
            })
            .collect();
        clients
            .into_iter()
            .map(|client| client.join().unwrap())
            .filter(|got_in| *got_in)
            .count()
    });
    assert_eq!(got_in, 1);
}

#[test]
fn a_ticket_that_is_kept_is_good_again() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    let store = hotel.store.clone().keeping_tickets(true);
    for _ in 0..2 {
        let login = store.redeem(&ticket("Ticket-7"), &caller(), NOW).unwrap();
        assert!(matches!(login, Login::Known(_)));
    }
}

#[test]
fn a_ban_is_on_a_user_an_address_or_a_machine() {
    let Some(hotel) = Fixture::new() else { return };
    let ban = |values: &str| {
        hotel.run("DELETE FROM bans;\n");
        hotel.run(&format!(
            "INSERT INTO bans (user_id, ip, machine_id, user_staff_id, timestamp, ban_expire, \
             ban_reason, type) VALUES {values};\n"
        ));
        hotel
            .store
            .ban(7, &caller(), NOW)
            .unwrap()
            .map(|ban| (ban.user, ban.reason, ban.until))
    };
    let on_them = |reason: &str| Some((Some(7), reason.to_owned(), 2000));
    let on_place = |reason: &str| Some((None, reason.to_owned(), 2000));

    assert_eq!(ban("(7, '', '', 1, 0, 2000, 'a', 'account')"), on_them("a"));
    assert_eq!(ban("(7, '', '', 1, 0, 2000, 'a', 'super')"), on_them("a"));
    assert_eq!(
        ban("(9, '203.0.113.7', '', 1, 0, 2000, 'i', 'ip')"),
        on_place("i")
    );
    assert_eq!(
        ban("(9, '', 'a-machine', 1, 0, 2000, 'm', 'machine')"),
        on_place("m")
    );
    assert_eq!(
        ban(
            "(9, '203.0.113.7', '', 1, 0, 2000, 'i', 'ip'), (7, '', '', 1, 0, 2000, 'a', 'account')"
        ),
        on_them("a"),
        "the one there is a reason to give for"
    );

    // It is over, it is on somebody else, or it is not on what it says it is.
    assert_eq!(ban("(7, '', '', 1, 0, 999, 'a', 'account')"), None);
    assert_eq!(ban("(9, '', '', 1, 0, 2000, 'a', 'account')"), None);
    assert_eq!(
        ban("(9, '203.0.113.7', '', 1, 0, 2000, 'a', 'account')"),
        None
    );
    assert_eq!(ban("(9, '', '', 1, 0, 2000, 'm', 'machine')"), None);
}

/// Bans written without a machine do not catch everybody whose client has not said.
#[test]
fn no_machine_is_not_a_machine() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO bans (user_id, user_staff_id, timestamp, ban_expire, type) \
         VALUES (9, 1, 0, 2000, 'super');\n",
    );
    let unknown = Caller {
        machine: String::new(),
        ..caller()
    };
    assert_eq!(hotel.store.ban(7, &unknown, NOW).unwrap(), None);
}

#[test]
fn coming_and_going_is_written_down() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    let user = || {
        hotel.ask(
            "SELECT CONCAT_WS(' ', online, last_login, last_online, ip_current, machine_id) \
             FROM users WHERE id = 7",
        )
    };
    hotel.store.came_in(7, &caller(), 100).unwrap();
    assert_eq!(user(), "1 100 0 203.0.113.7 a-machine");

    let unknown = Caller {
        machine: String::new(),
        ..caller()
    };
    hotel.store.came_in(7, &unknown, 200).unwrap();
    assert_eq!(
        user(),
        "1 200 0 203.0.113.7 a-machine",
        "it is not forgotten"
    );
    hotel.store.is_on_machine(7, "another").unwrap();
    hotel.store.went_out(7, 300).unwrap();
    assert_eq!(user(), "0 200 300 203.0.113.7 another");

    hotel.store.came_in(7, &caller(), 400).unwrap();
    hotel.store.nobody_is_in().unwrap();
    assert_eq!(user(), "0 400 300 203.0.113.7 a-machine");
}

const ROOMS: &str = r"
INSERT INTO room_models (name, door_x, door_y, door_dir, heightmap, public_items)
    VALUES ('model_a', 3, 5, 2, 'xxx', '');
INSERT INTO room_models_custom (id, name, door_x, door_y, door_dir, heightmap)
    VALUES (1, 'custom_1', 0, 1, 4, '000'), (2, 'custom_2', 0, 0, 0, '111');
INSERT INTO rooms (id, owner_id, owner_name, name, description, model, override_model, state,
        password, users_max, guild_id, category, score, paper_floor, paper_wall, paper_landscape,
        thickness_wall, thickness_floor, wall_height, tags, is_public, is_staff_picked,
        allow_other_pets, allow_hidewall, trade_mode, chat_mode, chat_weight, chat_speed,
        chat_hearing_distance, chat_protection, who_can_mute, who_can_kick, who_can_ban,
        allow_walkthrough, move_diagonally, leave_on_door_tile, idle_sleep_enabled,
        idle_sleep_timeout_seconds, idle_autokick_enabled, idle_autokick_timeout_seconds)
    VALUES (1, 1, 'Owner', 'Ø', 'About', 'model_a', '1', 'friends_only',
        'Pass', 30, 3, 4, 5, '1.1', '2.2', '3.3',
        -1, 1, 6, 'a;b', '0', '1',
        '1', '1', 2, 1, 2, 3, 14, 0, 1, 2, 3,
        '0', '0', 0, 1, 60, 0, 90);
INSERT INTO rooms (id, owner_id, model) VALUES (2, 1, 'model_a'), (3, 1, 'nowhere');
";

#[test]
fn a_room_is_read_whole() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    hotel.run(ROOMS);
    let (room, _) = hotel.store.room(1, 7, NOW).unwrap().unwrap();

    assert_eq!((room.id, room.owner_id), (1, 1));
    assert_eq!(
        [&room.name, &room.description, &room.owner_name],
        ["Ø", "About", "Owner"]
    );
    assert_eq!(room.access, Access::Friends);
    assert_eq!(room.password, "Pass");
    assert_eq!([room.max_users, room.category, room.score], [30, 4, 5]);
    assert_eq!(room.tags, ["a", "b"]);
    assert!(!room.is_public && room.is_staff_pick && room.allows_pets && room.hides_walls);
    assert_eq!(room.trade_mode, 2);
    let papers = &room.papers;
    assert_eq!(
        [&papers.floor, &papers.wall, &papers.landscape],
        ["1.1", "2.2", "3.3"]
    );
    assert_eq!(
        [room.wall_thickness, room.floor_thickness, room.wall_height],
        [-1, 1, 6]
    );
    let chat = room.chat;
    assert_eq!(
        [
            chat.mode,
            chat.weight,
            chat.speed,
            chat.distance,
            chat.protection
        ],
        [1, 2, 3, 14, 0]
    );
    let moderation = room.moderation;
    assert_eq!(
        [moderation.mute, moderation.kick, moderation.ban],
        [1, 2, 3]
    );
    assert!(!room.allows_walkthrough && !room.allows_diagonals && !room.leaves_by_door);
    assert_eq!(
        room.idling,
        IdleChoice {
            sleep_after_seconds: Some(60),
            leave_after_seconds: None
        }
    );
    let group = room.group.unwrap();
    assert_eq!((group.id, group.badge.as_str()), (3, "b0101"));
    assert!(group.members_decorate);
    assert_eq!(room.model.name, "custom_1");
    assert_eq!(
        [
            room.model.door_x,
            room.model.door_y,
            room.model.door_direction
        ],
        [0, 1, 4]
    );
    assert_eq!(room.model.squares, "000");
}

#[test]
fn a_room_has_a_plan_of_its_own_only_when_it_says_so() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(ROOMS);
    let (room, _) = hotel.store.room(2, 7, NOW).unwrap().unwrap();
    assert_eq!(room.model.name, "model_a");
    assert_eq!(room.model.squares, "xxx");

    assert_eq!(hotel.store.room(3, 7, NOW).unwrap(), None, "it has no plan");
    assert_eq!(
        hotel.store.room(4, 7, NOW).unwrap(),
        None,
        "it is not there"
    );
}

#[test]
fn what_somebody_is_to_a_room_is_put_together() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    hotel.run(ROOMS);
    let standing = |user| hotel.store.room(1, user, NOW).unwrap().unwrap().1;
    assert_eq!(standing(7), Standing::default());
    assert!(standing(1).is_owner);

    hotel.run(
        "INSERT INTO room_rights VALUES (1, 7), (2, 8);
INSERT INTO room_bans VALUES (1, 7, 1001), (1, 8, 1000);
INSERT INTO users_blocked VALUES (1, 7), (8, 1);
INSERT INTO messenger_friendships (user_one_id, user_two_id) VALUES (7, 1), (1, 9);
INSERT INTO room_votes (room_id, user_id) VALUES (1, 7), (2, 8);
INSERT INTO guilds_members (guild_id, user_id, level_id)
    VALUES (3, 7, 1), (3, 8, 3), (3, 9, 2), (4, 10, 0), (3, 11, 0), (3, 12, 4);
",
    );
    assert_eq!(
        standing(7),
        Standing {
            is_owner: false,
            has_rights: true,
            group: Some(GroupRank::Admin),
            is_banned: true,
            is_blocked: true,
            is_friend: true,
            has_voted: true,
        }
    );
    assert_eq!(standing(8), Standing::default(), "all of it is elsewhere");
    assert_eq!(standing(9).group, Some(GroupRank::Member));
    assert!(standing(9).is_friend);
    assert_eq!(standing(10).group, None, "another group");
    assert_eq!(standing(11).group, Some(GroupRank::Owner));
    assert_eq!(standing(12).group, None, "not in it any more");
}

#[test]
fn the_settings_are_read_by_name() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run("INSERT INTO emulator_settings (`key`, `value`) VALUES ('a', '1'), ('b', '');\n");
    let settings = hotel.store.settings().unwrap();
    assert_eq!(settings.len(), 2);
    assert_eq!(settings.get("a").map(String::as_str), Some("1"));
}

/// A database that is not up to date says what is missing.
#[test]
fn a_missing_column_is_named() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(ROOMS);
    hotel.run("ALTER TABLE rooms DROP COLUMN chat_mode;\n");
    let error = hotel.store.room(1, 7, NOW).unwrap_err();
    assert!(
        matches!(
            error,
            StoreError::Column {
                column: "chat_mode",
                ..
            }
        ),
        "{error}"
    );
}
