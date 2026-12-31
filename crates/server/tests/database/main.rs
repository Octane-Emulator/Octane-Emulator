//! The hotel's questions, asked of a real MariaDB with the emulator's own tables.
//!
//! These need a server, and are skipped when `OCTANE_TEST_DB_HOST` is unset. CI has one: see the
//! `database` job in `.github/workflows/ci.yml`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::print_stderr
)]

mod achievements;
mod bots;
mod bundles;
mod buying;
mod calendar;
mod camera;
mod chests;
mod clothing;
mod club;
mod collectibles;
mod collectibles_golden;
mod composing;
mod contests;
mod cracking;
mod crafting;
mod drawing;
mod earnings;
mod effects;
mod emblem;
mod estate;
mod events;
mod finery;
mod fixture;
mod friends;
mod front;
mod games;
mod gauges;
mod guides;
mod guilds;
mod habbicon_albums;
mod habbicons;
mod handouts;
mod housekeeping;
mod insignia;
mod lending;
mod letters;
mod letting;
mod likeness;
mod livecam;
mod looks;
mod mannequins;
mod market;
mod mentions;
mod moderation;
mod money;
mod music;
mod naming;
mod navigator;
mod newcomers;
mod nursery;
mod older;
mod papers;
mod permissions;
mod pets;
mod plants;
mod polls;
mod prizes;
mod profile;
mod programs;
mod promises;
mod provisions;
mod quests;
mod raids;
mod rcon;
mod reception;
mod recycler;
mod refit;
mod refit_golden;
mod regime;
mod renting;
mod replicas;
mod respect;
mod returning;
mod settings;
mod shop;
mod soundboard;
mod soundboard_golden;
mod studio;
mod studio_golden;
mod sundry;
mod tables;
mod talents;
mod tasks;
mod tracks;
mod trading;
mod treasure;
mod upgrade;
mod website;
mod wheel;
mod wired;
mod words;

use std::sync::Barrier;

use octane_game::furniture::{
    Kind, Lights, Limited, Mount, Record, Service, Shuffle, Spot, WallPlace,
};
use octane_game::room::profile::{Gender, Group};
use octane_game::{Direction, ItemId, Position};
use octane_server::account::Grant;
use octane_server::chat::{Bubble, ChatRecord, Entry, Word};
use octane_server::command;
use octane_server::effect::Owned;
use octane_server::furniture::{Catalogue, Place, StoredItem};
use octane_server::room::{Access, GroupRank, Idling, Standing};
use octane_server::sample;
use octane_server::store::{Caller, Login, Store, StoreError};
use octane_session::{Ticket, ticket};

use fixture::Fixture;

const NOW: i64 = 1_000;

/// A user 7 with everything set to something, in a hotel with two ranks.
const PEOPLE: &str = "
INSERT INTO permission_ranks (id, rank_name, level, badge, prefix, prefix_color, log_commands)
    VALUES (1, 'User', 1, '', '', '', '0'), (2, 'Staff', 5, 'ADM', 'STF', '#ff0000', '1');
INSERT INTO permission_definitions (permission_key, max_value, comment, rank_1, rank_2)
    VALUES ('acc_one', 1, '', 0, 1), ('acc_own', 2, '', 2, 2), ('acc_none', 1, '', 0, 0);
INSERT INTO guilds (id, user_id, name, room_id, rights, badge, date_created)
    VALUES (3, 1, 'The Group', 0, '1', 'b0101', 0);
INSERT INTO users (id, username, password, account_created, ip_register, ip_current, motto, look,
        gender, `rank`, home_room, auth_ticket, background_id, background_stand_id,
        background_overlay_id, background_card_id, background_border_id,
        profile_avatar_direction, profile_avatar_offset_x, profile_avatar_offset_y, last_online)
    VALUES (7, 'Séb', '', 400, '', '', 'héllo', 'hd-1', 'F', 2, 50, 'Ticket-7',
        1, 2, 3, 4, 5, 4, -6, 7, 900);
INSERT INTO users_settings (user_id, achievement_score, respects_received, daily_respect_points,
        daily_pet_respect_points, daily_respect_replenishes, can_trade, perk_trade, nux,
        guild_id, club_expire_timestamp, volume_system, volume_wired, hide_online, chat_color,
        chat_font_size, block_alerts, ignore_bots, ignore_pets, tags)
    VALUES (7, 90, 11, 2, 3, 1, '1', '0', '1', 3, 9999, 55, 66, '1', 23, 4, '1', '1', '1', 'vip;due parole');
INSERT INTO users_subscriptions (user_id, subscription_type, timestamp_start, duration, active)
    VALUES (7, 'HABBO_CLUB', 500, 700, 1), (7, 'HABBO_CLUB', 500, 1500, 1),
        (7, 'HABBO_CLUB', 500, 5000, 0), (7, 'BUILDERS_CLUB', 500, 6000, 1),
        (8, 'HABBO_CLUB', 500, 7000, 1);
INSERT INTO user_prefixes (user_id, text, color, icon, effect, font, active)
    VALUES (7, 'OLD', '', '', '', '', 0), (7, 'NEW', '#fff', 'star', 'glow', 'bold', 1);
INSERT INTO user_nick_icons (user_id, icon_key, active) VALUES (7, 'heart', 1);
INSERT INTO user_visual_settings (user_id, display_order) VALUES (7, 'name-icon-prefix');
";

const IN_THE_GROUP: &str =
    "INSERT INTO guilds_members (guild_id, user_id, level_id) VALUES (3, 7, 2)";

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
    hotel.run(&[PEOPLE, IN_THE_GROUP].concat());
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
    assert!(account.tour.is_over);
    assert_eq!((account.joined, account.last_here), (400, 900));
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
            name: "The Group".to_owned(),
            badge: "b0101".to_owned(),
            state: 0,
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
    assert_eq!(account.club.until, 2000, "the longest that still runs");
    assert!(account.may_trade && !account.has_earned_trading);
    assert_eq!(account.preferences.volumes.system, 55);
    assert_eq!(account.preferences.volumes.wired, 66);
    assert!(account.preferences.privacy.hides_online);
    assert_eq!(account.preferences.chat_bubble, 23);
    assert_eq!(account.preferences.chat_text_size, Some(4));

    assert!(account.preferences.blocks_alerts);
    assert!(account.preferences.ignores_bots);
    assert!(account.preferences.ignores_pets);

    let rank = &account.rank;
    assert_eq!((rank.id, rank.level), (2, 5));
    assert!(rank.logs_commands);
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
fn an_account_has_the_recipes_somebody_has_found() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    hotel.run("INSERT INTO users_recipes (user_id, recipe) VALUES (7, 12), (8, 3), (7, 4);\n");
    let ticket = ticket("Ticket-7");
    let Login::Known(account) = hotel.store.redeem(&ticket, &caller(), NOW).unwrap() else {
        panic!("they are not known");
    };
    assert_eq!(account.recipes, [4, 12]);
}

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

#[test]
fn an_account_has_its_effects_and_that_of_its_rank() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    hotel.run(
        "UPDATE permission_ranks SET room_effect = 102 WHERE id = 2;
INSERT INTO users_effects (user_id, effect, duration, activation_timestamp, total)
    VALUES (7, 5, 0, -1, 1), (7, 4, 50, 1000, 2), (8, 9, 0, -1, 1);
",
    );
    let login = hotel.store.redeem(&ticket("Ticket-7"), &caller(), NOW);
    let Ok(Login::Known(account)) = login else {
        panic!("they are not known: {login:?}");
    };
    assert_eq!(account.rank.effect, 102);
    let one = |effect, lasts, since, total| Owned {
        effect,
        lasts,
        since,
        total,
    };
    assert_eq!(account.effects, [one(4, 50, 1_000, 2), one(5, 0, -1, 1)]);
}

/// An old hotel has columns with nothing in them, where a new one always has something.
#[test]
fn what_an_old_hotel_leaves_open_is_nothing_out_of_the_ordinary() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    hotel.run(
        "ALTER TABLE users MODIFY account_created INT NULL;
ALTER TABLE items MODIFY wired_data VARCHAR(4096) NULL;
UPDATE users SET account_created = NULL;
INSERT INTO items (id, user_id, room_id, item_id, wired_data) VALUES (1, 7, 1, 1, NULL);
",
    );
    let login = hotel.store.redeem(&ticket("Ticket-7"), &caller(), NOW);
    let Ok(Login::Known(account)) = login else {
        panic!("they are not let in: {login:?}");
    };
    assert_eq!(account.joined, 0);
    let furniture = hotel.store.furniture_in(1).unwrap();
    assert_eq!(furniture.len(), 1);
    assert_eq!(furniture[0].setup, "");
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
fn an_account_has_the_groups_somebody_is_in() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    hotel.run(
        "INSERT INTO guilds_members (guild_id, user_id, level_id)
    VALUES (9, 7, 2), (3, 7, 0), (4, 7, 3), (5, 8, 1), (9, 7, 1);",
    );
    let ticket = ticket("Ticket-7");
    let Login::Known(account) = hotel.store.redeem(&ticket, &caller(), NOW).unwrap() else {
        panic!("they are not known");
    };
    // They have only asked to be in the fourth, and somebody else is in the fifth.
    assert_eq!(account.guilds, [3, 9]);
}

/// Whoever was put out of a group by the emulator while they were away still has it written down that they show it.
#[test]
fn a_group_somebody_is_not_in_is_not_shown() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    // They asked to come back to one, and may not come back to it either.
    hotel.run(
        "INSERT INTO guilds_members (guild_id, user_id, level_id) VALUES (3, 7, 3), (3, 7, 4), (3, 8, 2)",
    );
    let ticket = ticket("Ticket-7");
    let Login::Known(account) = hotel.store.redeem(&ticket, &caller(), NOW).unwrap() else {
        panic!("they are not known");
    };
    assert_eq!(account.favourite_group, None);

    // A group is its owner's, whatever is written down about who is in it.
    hotel.run("UPDATE guilds SET user_id = 7; UPDATE users SET auth_ticket = 'Ticket-7'");
    let Login::Known(account) = hotel.store.redeem(&ticket, &caller(), NOW).unwrap() else {
        panic!("they are not known");
    };
    assert_eq!(account.shown_guild(), 3);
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
    assert_eq!(user(), "1 100 900 203.0.113.7 a-machine");

    let unknown = Caller {
        machine: String::new(),
        ..caller()
    };
    hotel.store.came_in(7, &unknown, 200).unwrap();
    assert_eq!(
        user(),
        "1 200 900 203.0.113.7 a-machine",
        "it is not forgotten"
    );
    hotel.store.is_on_machine(7, "another").unwrap();
    hotel.store.went_out(7, 90, 300).unwrap();
    assert_eq!(user(), "0 200 300 203.0.113.7 another");
    let settings = "SELECT CONCAT_WS(' ', online_time, login_streak) \
         FROM users_settings WHERE user_id = 7";
    hotel.store.went_out(7, 30, 300).unwrap();
    hotel.store.keep_days(7, 4).unwrap();
    assert_eq!(hotel.ask(settings), "120 4");

    hotel.store.came_in(7, &caller(), 400).unwrap();
    hotel.store.begin_anew(0).unwrap();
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
        idle_sleep_timeout_seconds, idle_autokick_enabled, idle_autokick_timeout_seconds,
        allow_underpass, mute_all_pets)
    VALUES (1, 1, 'Owner', 'Ø', 'About', 'model_a', '1', 'friends_only',
        'Pass', 30, 3, 4, 5, '1.1', '2.2', '3.3',
        -1, 1, 6, 'a;b', '0', '1',
        '1', '1', 2, 1, 2, 3, 14, 0, 1, 2, 3,
        '0', '0', 0, 1, 60, 0, 90, '1', 1);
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
    assert!(room.silences_pets);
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
    assert!(room.allows_underpass);
    assert_eq!(
        room.idling,
        Idling {
            sleeps: true,
            sleeps_after: 60,
            leaves: false,
            leaves_after: 90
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
        "INSERT INTO room_rights (room_id, user_id) VALUES (1, 7), (2, 8);
INSERT INTO room_bans (room_id, user_id, ends) VALUES (1, 7, 1001), (1, 8, 1000);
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
            has_answered: false,
        }
    );
    assert_eq!(standing(8), Standing::default(), "all of it is elsewhere");
    assert_eq!(standing(9).group, Some(GroupRank::Member));
    assert!(standing(9).is_friend);
    assert_eq!(standing(10).group, None, "another group");
    assert_eq!(standing(11).group, Some(GroupRank::Owner));
    assert_eq!(standing(12).group, None, "not in it any more");
}

const FURNITURE: &str = "
INSERT INTO items_base (id, sprite_id, public_name, item_name, type, width, length, stack_height,
        allow_stack, allow_sit, allow_lay, allow_walk, allow_trade, allow_recycle,
        allow_marketplace_sell, allow_inventory_stack, interaction_type, interaction_modes_count,
        multiheight, customparams, vending_ids, effect_id_male, effect_id_female)
    VALUES (1, 70, 'A lift', 'lift', 's', 2, 3, 1.50, '1', '0', '1', '0', '1', '0', '1', '0', 'multiheight', 3,
            '0.5;1;2', 'states=5,delay=500', '3, 4', 8, 9),
        (2, 71, 'A lamp', 'lamp', 'i', 1, 1, 0, '0', '1', '0', '1', '0', '1', '0', '1', 'default', 2, '0', '', '0', 0, 0);
INSERT INTO items (id, user_id, room_id, item_id, wall_pos, x, y, z, rot, extra_data, limited_data,
        expires, allow_underpass)
    VALUES (10, 7, 1, 1, '', 3, 4, 1.25, 2, '1', '50:3', 5000, 1),
        (11, 8, 1, 2, ':w=1,2 l=3,4 l', 0, 0, 0, 0, '', '0:0', -1, 0),
        (12, 7, 0, 1, '', 0, 0, 0, 0, '', '', -1, 0),
        (13, 7, 0, 1, '', 0, 0, 0, 0, '', '', -1, 0),
        (14, 7, 2, 1, '', 0, 0, 0, 0, '', '', -1, 0);
INSERT INTO builders_club_items (item_id, user_id) VALUES (13, 7);
";

#[test]
fn the_catalogue_is_read_whole() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(FURNITURE);
    let catalogue: Catalogue = hotel.store.catalogue().unwrap().into_iter().collect();
    assert_eq!(catalogue.len(), 2);

    let lift = catalogue.article(1).unwrap();
    let definition = &lift.definition;
    assert_eq!((definition.id, definition.sprite), (1, 70));
    assert_eq!(definition.name, "lift");
    assert_eq!(definition.mount, Mount::Floor);
    assert_eq!((definition.width, definition.length), (2, 3));
    assert!((definition.height - 1.5).abs() < f64::EPSILON);
    assert_eq!(definition.heights, [0.5, 1.0, 2.0]);
    assert!(definition.allows_stacking && definition.allows_lying);
    assert!(!definition.allows_sitting && !definition.allows_walking);
    assert_eq!(definition.states, 3);
    assert_eq!(definition.kind, Kind::named("multiheight"));
    let service = &definition.service;
    assert_eq!(service.hands_out, [3, 4]);
    assert_eq!((service.effect_on_men, service.effect_on_women), (8, 9));
    let shuffle = Shuffle {
        states: 5,
        takes: 500,
    };
    assert_eq!(service.shuffle, Some(shuffle));
    assert!(lift.is_tradable && lift.is_sellable);
    assert!(!lift.is_recyclable && !lift.is_stackable);

    let lamp = catalogue.article(2).unwrap();
    let definition = &lamp.definition;
    assert_eq!(definition.mount, Mount::Wall);
    assert!(definition.height > 0.0 && definition.height < 0.001);
    assert_eq!(definition.heights, [0.0; 0]);
    assert_eq!(definition.service, Service::default());
    assert!(!definition.allows_stacking && !definition.allows_lying);
    assert!(definition.allows_sitting && definition.allows_walking);
    assert!(!lamp.is_tradable && !lamp.is_sellable);
    assert!(lamp.is_recyclable && lamp.is_stackable);
}

#[test]
fn copies_are_found_where_they_are() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    hotel.run(FURNITURE);
    let mut in_room = hotel.store.furniture_in(1).unwrap();
    in_room.sort_by_key(|item| item.id);

    let lift = StoredItem {
        borrower: None,
        id: 10,
        article: 1,
        owner: 7,
        owner_name: "Séb".to_owned(),
        place: Place {
            room: 1,
            x: 3,
            y: 4,
            z: 1.25,
            rotation: 2,
            wall: String::new(),
        },
        state: "1".to_owned(),
        leads_to: None,
        crest: None,
        chest: None,
        scores: None,
        setup: String::new(),
        limited: Some(Limited { number: 3, of: 50 }),
        rented_until: Some(5000),
        allows_underpass: true,
    };
    let lamp = StoredItem {
        article: 2,
        // There is no such user any more.
        owner_name: String::new(),
        place: Place {
            room: 1,
            wall: ":w=1,2 l=3,4 l".to_owned(),
            ..sample::stored(11, 8).place
        },
        state: String::new(),
        ..sample::stored(11, 8)
    };
    assert_eq!(in_room, [lift, lamp]);

    let theirs = hotel.store.furniture_of(7).unwrap();
    let theirs: Vec<i32> = theirs.iter().map(|item| item.id).collect();
    assert_eq!(theirs, [12], "the rest is in rooms, or on loan");
}

#[test]
fn teleporters_lead_to_each_other() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    hotel.run(FURNITURE);
    // One of a pair is gone, which leaves the other leading nowhere.
    hotel.run(
        "INSERT INTO items_teleports (teleport_one_id, teleport_two_id)
             VALUES (10, 14), (12, 11), (13, 99);",
    );
    let leads = |id| hotel.store.leads_to(ItemId::new(id)).unwrap();
    assert_eq!(leads(10), Some((2, ItemId::new(14))));
    assert_eq!(leads(14), Some((1, ItemId::new(10))));
    assert_eq!(leads(11), None, "the other is in no room");
    assert_eq!(leads(13), None);
    let kept = |items: Vec<StoredItem>| {
        let mut all: Vec<_> = items.iter().map(|item| (item.id, item.leads_to)).collect();
        all.sort_unstable();
        all
    };
    let in_room = hotel.store.furniture_in(1).unwrap();
    assert_eq!(kept(in_room), [(10, Some(14)), (11, Some(12))]);
    let theirs = hotel.store.furniture_of(7).unwrap();
    assert_eq!(kept(theirs), [(12, Some(11))]);

    let left = hotel
        .store
        .relink(ItemId::new(10), ItemId::new(11))
        .unwrap();
    let mut left: Vec<i32> = left.into_iter().map(ItemId::get).collect();
    left.sort_unstable();
    assert_eq!(left, [12, 14]);
    assert_eq!(leads(10), Some((1, ItemId::new(11))));
    assert_eq!(leads(14), None);
    let pairs = "SELECT GROUP_CONCAT(teleport_one_id, ' ', teleport_two_id ORDER BY 1) \
         FROM items_teleports";
    assert_eq!(hotel.ask(pairs), "10 11,13 99");
}

#[test]
fn a_hopper_leads_to_any_other_in_a_room_open_to_everybody() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    hotel.run(FURNITURE);
    hotel.run("INSERT INTO rooms (id, owner_id, state) VALUES (1, 1, 'open'), (2, 1, 'open');");
    let to = |id, kind| {
        let to = hotel.store.another_hopper(ItemId::new(id), kind).unwrap();
        to.map(|(room, item)| (room, item.get()))
    };
    assert_eq!(to(10, 1), None);
    // One is put away, one is of another kind, and one is gone.
    hotel.run(
        "INSERT INTO items_hoppers (item_id, base_item) \
             VALUES (10, 1), (12, 1), (14, 1), (11, 2), (99, 1);",
    );
    assert_eq!(to(10, 1), Some((2, 14)));
    assert_eq!(to(14, 1), Some((1, 10)));
    assert_eq!(to(11, 2), None);
    assert!([Some((1, 10)), Some((2, 14))].contains(&to(12, 1)));
    for state in ["locked", "password", "invisible"] {
        hotel.run(&format!("UPDATE rooms SET state = '{state}' WHERE id = 2"));
        assert_eq!(to(10, 1), None, "{state}");
    }
}

#[test]
fn where_furniture_is_is_written_down() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(FURNITURE);
    let item = |id: i32| {
        hotel.ask(&format!(
            "SELECT CONCAT_WS(' ', user_id, room_id, x, y, z, rot, extra_data, limited_data, \
                 expires, allow_underpass, wall_pos) FROM items WHERE id = {id}"
        ))
    };
    let record = |id, spot| Record {
        id: ItemId::new(id),
        owner: 7,
        spot,
        state: "2".to_owned(),
        allows_underpass: true,
    };

    let floor = Spot::Floor {
        position: Position::new(5, 6),
        rotation: Direction::West,
        z: 0.1 + 0.2,
    };
    hotel.store.put(9, &record(12, floor)).unwrap();
    assert_eq!(item(12), "7 9 5 6 0.300000 6 2  -1 1 ");

    let wall = Spot::Wall(WallPlace::stored(":w=9,9 l=9,9 r"));
    hotel.store.put(9, &record(10, wall)).unwrap();
    assert_eq!(
        item(10),
        "7 9 3 4 1.250000 2 2 50:3 5000 1 :w=9,9 l=9,9 r",
        "what is not said stays"
    );

    let mut away = sample::item(12, 8);
    away.state = "1".to_owned();
    hotel.store.put_away(&away).unwrap();
    assert_eq!(item(12), "8 0 5 6 0.300000 6 1  -1 1 ");

    away.colour = Some([1, 2, 3]);
    hotel.store.put_away(&away).unwrap();
    assert!(item(12).contains(" 1|1,2,3 "), "{}", item(12));

    hotel.store.discard(ItemId::new(12)).unwrap();
    let left = |id: i32| hotel.ask(&format!("SELECT COUNT(*) FROM items WHERE id = {id}"));
    assert_eq!(
        (&*left(12), &*left(10)),
        ("0", "1"),
        "only that one is gone"
    );
}

#[test]
fn how_a_room_is_lit_is_kept() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO rooms (id, owner_id, owner_name, name) VALUES (5, 7, 'Ada', 'Five'), (6, 7, 'Ada', 'Six');",
    );
    let new = "2,1,1,#000000,255;2,2,2,#000000,255;2,3,1,#000000,255;";
    assert_eq!(hotel.store.lights(5).unwrap().to_string(), new);
    let lit = "1,1,2,#74F5F5,100;2,2,1,#0053F7,76,1;1,3,1,#E759DE,200;";
    hotel.store.light(5, &Lights::read(lit)).unwrap();
    assert_eq!(hotel.store.lights(5).unwrap().to_string(), lit);
    assert_eq!(hotel.store.lights(6).unwrap().to_string(), new);
    let none = hotel.store.lights(9).unwrap();
    assert_eq!(none, Lights::default(), "there is no such room");
}

#[test]
fn how_somebody_takes_part_in_chat_is_read_with_them() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    hotel.run(
        "INSERT INTO users_ignored (user_id, target_id) VALUES (7, 9), (7, 3), (8, 4);
         INSERT INTO users_blocked (user_id, target_id) VALUES (7, 5), (6, 7);
         INSERT INTO users_wordfilter (user_id, word) VALUES (7, ' WÖRD '), (7, ' '), (8, 'no');
         INSERT INTO users_chat_styles (user_id, style_id) VALUES (7, 1028), (8, 2);
         UPDATE users_settings SET mute_end_timestamp = 1234 WHERE user_id = 7;\n",
    );
    let login = hotel.store.redeem(&ticket("Ticket-7"), &caller(), NOW);
    let Ok(Login::Known(account)) = login else {
        panic!("they are not known: {login:?}");
    };
    let mut chat = account.chat;
    // The table has no order of its own.
    chat.ignored.sort_unstable();
    assert_eq!(
        chat,
        ChatRecord {
            muted_until: 1234,
            ignored: vec![3, 9],
            blocked: [5].into(),
            masked_words: vec!["wörd".to_owned()],
            owned_bubbles: [1028].into(),
        }
    );
}

#[test]
fn what_somebody_changes_of_their_chat_is_written_down() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    let settings = || {
        hotel.ask(
            "SELECT CONCAT_WS(' ', mute_end_timestamp, chat_color, chat_font_size) \
             FROM users_settings WHERE user_id = 7",
        )
    };
    hotel.store.mute(7, 5000).unwrap();
    hotel.store.choose_bubble(7, 9, Some(2)).unwrap();
    assert_eq!(settings(), "5000 9 2");
    hotel.store.choose_bubble(7, 10, None).unwrap();
    assert_eq!(settings(), "5000 10 2", "the size is as it was");

    let ignored = || {
        hotel.ask(
            "SELECT COALESCE(GROUP_CONCAT(user_id, ':', target_id ORDER BY user_id, target_id), '') \
             FROM users_ignored",
        )
    };
    for (user, other) in [(7, 1), (7, 2), (8, 1)] {
        hotel.store.ignore(user, other, None).unwrap();
    }
    hotel.store.ignore(7, 3, Some(1)).unwrap();
    assert_eq!(ignored(), "7:2,7:3,8:1");
    hotel.store.stop_ignoring(7, 2).unwrap();
    assert_eq!(ignored(), "7:3,8:1");
}

#[test]
fn what_is_said_is_written_down() {
    let Some(hotel) = Fixture::new() else { return };
    let mut entry = Entry {
        room: 50,
        from: 7,
        to: None,
        text: "ciao 😀".to_owned(),
        at: 1234,
    };
    let last = || {
        hotel.ask(
            "SELECT CONCAT_WS(' ', room_id, user_from_id, user_to_id, timestamp, message) \
             FROM chatlogs_room ORDER BY id DESC LIMIT 1",
        )
    };
    hotel.store.log(&entry).unwrap();
    assert_eq!(last(), "50 7 0 1234 ciao 😀");

    entry.to = Some(8);
    entry.text = "é".repeat(300);
    hotel.store.log(&entry).unwrap();
    assert_eq!(last(), format!("50 7 8 1234 {}", "é".repeat(255)));
}

#[test]
fn words_bubbles_and_texts_are_read() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO wordfilter (`key`, replacement, hide, report, prefix_only)
             VALUES ('a', 'b', '1', '0', '0'), ('c', 'd', '0', '1', '0'), ('e', 'f', '0', '0', '1');
         INSERT INTO chat_bubbles (type, name, permission, catalog_item_id, triggers_talking_furniture, overridable)
             VALUES (200, 'RED', '', 0, 1, 0), (1028, 'GOLD', 'acc_gold', 20569, 0, 1);
         INSERT INTO room_wordfilter (room_id, word) VALUES (50, 'cheese'), (51, 'wine');
         INSERT INTO emulator_texts (`key`, value) VALUES ('hello', 'Hello, %name%!');\n",
    );
    let word = |text: &str, replacement: &str, hides| Word {
        text: text.to_owned(),
        replacement: replacement.to_owned(),
        hides,
        is_reported: !hides,
        mute_for: 0,
    };
    let mut words = hotel.store.words().unwrap();
    words.sort_by(|a, b| a.text.cmp(&b.text));
    assert_eq!(words, [word("a", "b", true), word("c", "d", false)]);

    let bubble = |number, permission: &str, sold_by| Bubble {
        number,
        permission: permission.to_owned(),
        sold_by,
        stirs_furniture: sold_by == 0,
        gives_way: sold_by != 0,
    };
    let mut bubbles = hotel.store.bubbles().unwrap();
    bubbles.sort_by_key(|bubble| bubble.number);
    assert_eq!(
        bubbles,
        [bubble(200, "", 0), bubble(1028, "acc_gold", 20569)]
    );

    assert_eq!(hotel.store.banned_words(50).unwrap(), ["cheese"]);
    assert_eq!(hotel.store.banned_words(52).unwrap(), [""; 0]);
    let texts = hotel.store.texts().unwrap();
    assert_eq!(
        texts.get("hello").map(String::as_str),
        Some("Hello, %name%!")
    );
}

#[test]
fn the_ranks_are_read_with_what_they_may() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    hotel.run("INSERT INTO special_enables (effect_id, min_rank) VALUES (102, 2);");
    let ranks = hotel.store.ranks().unwrap();

    let [user, staff] = [1, 2].map(|id| ranks.find(id).unwrap());
    assert_eq!((user.name.as_str(), user.logs_commands), ("User", false));
    assert_eq!((staff.name.as_str(), staff.logs_commands), ("Staff", true));
    assert_eq!(user.permissions.get("acc_one"), Some(&Grant::Denied));
    assert_eq!(staff.permissions.get("acc_one"), Some(&Grant::Held));
    assert_eq!(user.permissions.get("acc_own"), Some(&Grant::InOwnRooms));
    assert!(ranks.find(3).is_none());

    assert!(!ranks.may_wear(102, 1) && ranks.may_wear(102, 2));
    assert!(ranks.may_wear(101, 1));
}

#[test]
fn what_is_typed_is_written_down() {
    let Some(hotel) = Fixture::new() else { return };
    let mut entry = command::Entry {
        user: 7,
        command: "SitCommand",
        line: "sit 😀".to_owned(),
        is_done: true,
        at: 1234,
    };
    let last = || {
        hotel.ask(
            "SELECT CONCAT_WS(' ', user_id, timestamp, command, succes, params) \
             FROM commandlogs ORDER BY id DESC LIMIT 1",
        )
    };
    hotel.store.log_command(&entry).unwrap();
    assert_eq!(last(), "7 1234 SitCommand yes sit 😀");

    entry.is_done = false;
    entry.line = "é".repeat(300);
    hotel.store.log_command(&entry).unwrap();
    let cut = "é".repeat(256);
    assert_eq!(last(), format!("7 1234 SitCommand no {cut}"));
}

#[test]
fn the_tags_somebody_has_are_kept_and_come_back() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    let known = || {
        let login = hotel.store.redeem(&ticket("Ticket-7"), &caller(), NOW);
        let Ok(Login::Known(account)) = login else {
            panic!("they are not known");
        };
        hotel.run("UPDATE users SET auth_ticket = 'Ticket-7' WHERE id = 7");
        account.tags
    };
    assert_eq!(known(), ["vip", "due parole"]);

    let tags = || hotel.ask("SELECT tags FROM users_settings WHERE user_id = 7");
    let all = ["one", "due parole", "è 🙂"].map(str::to_owned);
    hotel.store.keep_tags(7, &all).unwrap();
    assert_eq!(tags(), "one;due parole;è 🙂");
    assert_eq!(known(), all);
    hotel.store.keep_tags(7, &[]).unwrap();
    assert_eq!(tags(), "");
    assert_eq!(known().concat(), "");
}

#[test]
fn what_commands_change_is_written_down() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    hotel.run("INSERT INTO rooms (id, name) VALUES (50, 'a'), (51, 'b');");

    let blocks = || hotel.ask("SELECT block_alerts FROM users_settings WHERE user_id = 7");
    hotel.store.block_alerts(7, false).unwrap();
    assert_eq!(blocks(), "0");
    hotel.store.block_alerts(7, true).unwrap();
    assert_eq!(blocks(), "1");

    let ignores = || hotel.ask("SELECT ignore_bots FROM users_settings WHERE user_id = 7");
    hotel.store.ignore_bots(7, false).unwrap();
    assert_eq!(ignores(), "0");
    hotel.store.ignore_bots(7, true).unwrap();
    assert_eq!(ignores(), "1");

    let ignores = || hotel.ask("SELECT ignore_pets FROM users_settings WHERE user_id = 7");
    hotel.store.ignore_pets(7, false).unwrap();
    assert_eq!(ignores(), "0");
    hotel.store.ignore_pets(7, true).unwrap();
    assert_eq!(ignores(), "1");

    hotel.store.keep_pet_respects(7, 1).unwrap();
    let left = "SELECT daily_pet_respect_points FROM users_settings WHERE user_id = 7";
    assert_eq!(hotel.ask(left), "1");

    let rooms = || {
        hotel.ask(
            "SELECT GROUP_CONCAT(users_max, ':', move_diagonally, ':', roller_speed ORDER BY id) \
             FROM rooms WHERE id IN (50, 51)",
        )
    };
    assert_eq!(rooms(), "25:1:4,25:1:4");
    hotel.store.set_max_users(50, 40).unwrap();
    hotel.store.hide_wired(51, true).unwrap();
    let hidden = "SELECT GROUP_CONCAT(id) FROM rooms WHERE hidewired = '1'";
    assert_eq!(hotel.ask(hidden), "51");
    hotel.store.allow_diagonals(51, false).unwrap();
    assert_eq!(rooms(), "40:1:4,25:0:4");
    hotel.store.allow_diagonals(51, true).unwrap();
    hotel.store.set_roller_speed(50, -1).unwrap();
    assert_eq!(rooms(), "40:1:-1,25:1:4");
}

#[test]
fn the_settings_are_read_by_name() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO emulator_settings (`key`, `value`) VALUES \
         ('a', '1'), ('b', ''), ('wired.x', '1'), ('hotel.wired.y', '1');\n",
    );
    hotel.run(
        "INSERT INTO wired_emulator_settings (`key`, `value`, `comment`) VALUES \
         ('a', '2', ''), ('c', '2', ''), ('wired.x', '2', ''), ('hotel.wired.z', '2', '');\n",
    );
    let settings = hotel.store.settings().unwrap();
    let mut settings: Vec<(&str, &str)> = settings
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    settings.sort_unstable();
    let right = [
        ("a", "1"),
        ("b", ""),
        ("hotel.wired.y", "1"),
        ("hotel.wired.z", "2"),
        ("wired.x", "2"),
    ];
    assert_eq!(settings, right, "those of wired are apart, and only those");
    // A hotel need not have that table.
    hotel.run("DROP TABLE wired_emulator_settings;\n");
    assert_eq!(hotel.store.settings().unwrap().len(), 4);
}

#[test]
fn settings_of_wired_are_in_a_table_of_their_own() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO emulator_settings (`key`, `value`) VALUES
             ('hotel.wired.max_delay', '1'), ('wired.place.under', '1'), ('hotel.name', 'here');
         INSERT INTO wired_emulator_settings (`key`, `value`, `comment`) VALUES
             ('hotel.wired.max_delay', '40', ''), ('hotel.name', 'there', ''), ('wired.link.max_hops', '3', '');\n",
    );
    let settings = hotel.store.settings().unwrap();
    let said = |name: &str| settings.get(name).map(String::as_str);
    assert_eq!(said("hotel.wired.max_delay"), Some("40"));
    assert_eq!(said("wired.link.max_hops"), Some("3"));
    assert_eq!(said("wired.place.under"), Some("1"), "it is not there");
    assert_eq!(said("hotel.name"), Some("here"), "it is not about wired");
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

#[test]
fn a_piece_that_cannot_be_put_away_leaves_the_others_where_they_belong() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO items_base (id, item_name) VALUES (1, 'chair');\n \
         INSERT INTO items (id, user_id, room_id, item_id) SELECT seq, 7, 5, 1 FROM seq_1_to_1100;",
    );
    let count = |of: &str| hotel.ask(&format!("SELECT COUNT(*) FROM items WHERE {of}"));
    let mut items: Vec<_> = (1..=1_100).map(|id| sample::item(id, 8)).collect();
    items[700].state = "x".repeat(5_000);

    let (away, outcome) = hotel.store.put_all_away(items.clone());
    assert!(outcome.is_err(), "it says that not all of them are");
    assert_eq!(away.len(), 1_099);
    assert!(away.iter().all(|item| item.id != ItemId::new(701)));
    assert_eq!(count("room_id = 0 AND user_id = 8"), "1099");
    assert_eq!(count("room_id = 5 AND user_id = 7 AND id = 701"), "1");

    items[700].state.clear();
    let (away, outcome) = hotel.store.put_all_away(items);
    outcome.unwrap();
    assert_eq!((away.len(), &*count("room_id = 5")), (1_100, "0"));

    // What is in a room by now is not done away with.
    hotel.run("UPDATE items SET room_id = 6 WHERE id = 900;");
    let all: Vec<_> = (1..=1_100).map(ItemId::new).collect();
    hotel.store.delete_furniture(&all).unwrap();
    assert_eq!((&*count("1"), &*count("id = 900")), ("1", "1"));
}
