//! The hotel's own tables: that they keep to the rules in `docs/DATABASE.md`, and that what an old hotel
//! has finds its place in them.

use std::path::{Path, PathBuf};

use octane_persistence::Migration;

use super::fixture::Fixture;

const IMPORT: &str = include_str!("../../../../database/import/from_the_emulator.sql");

/// The files with the tables, oldest first, each of which is named as a migration.
fn files() -> Vec<PathBuf> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../database/tables");
    let entries = std::fs::read_dir(folder).unwrap();
    let mut files: Vec<_> = entries.map(|entry| entry.unwrap().path()).collect();
    files.sort_by_key(|path| {
        let name = path.file_name().unwrap().to_str().unwrap();
        let text = std::fs::read_to_string(path).unwrap();
        Migration::new(name, &text).unwrap().version()
    });
    files
}

fn new_hotel() -> Option<Fixture> {
    let hotel = Fixture::empty()?;
    for file in files() {
        hotel.run(&std::fs::read_to_string(file).unwrap());
    }
    Some(hotel)
}

/// Asserts that there is nothing in the catalogue of the database that this finds.
#[track_caller]
fn none(hotel: &Fixture, what: &str, from: &str) {
    let found = hotel.ask(&format!(
        "SELECT COALESCE(GROUP_CONCAT({what} SEPARATOR ', '), '') FROM information_schema.{from}"
    ));
    assert_eq!(found, "");
}

#[test]
fn the_tables_keep_to_the_rules() {
    let Some(hotel) = new_hotel() else { return };
    let column = "CONCAT(c.table_name, '.', c.column_name)";
    let with = |rule: &str| format!("columns c WHERE c.table_schema = DATABASE() AND {rule}");

    // Every table has a key, and all are of one sort.
    none(
        &hotel,
        "t.table_name",
        "tables t WHERE t.table_schema = DATABASE() AND (t.engine <> 'InnoDB' \
             OR t.table_collation <> 'utf8mb4_unicode_ci' OR NOT EXISTS ( \
                 SELECT 1 FROM information_schema.statistics s WHERE s.table_schema = DATABASE() \
                 AND s.table_name = t.table_name AND s.index_name = 'PRIMARY'))",
    );
    none(
        &hotel,
        column,
        &with("BINARY CONCAT(c.table_name, c.column_name) REGEXP '[^a-z_]'"),
    );

    // Whatever is named after a row elsewhere has one there.
    none(
        &hotel,
        column,
        &with(
            "c.column_name LIKE '%\\_id' AND NOT EXISTS ( \
                 SELECT 1 FROM information_schema.key_column_usage k \
                 WHERE k.table_schema = DATABASE() AND k.table_name = c.table_name \
                 AND k.column_name = c.column_name AND k.referenced_table_name IS NOT NULL)",
        ),
    );

    // A time is a time and is named as one, and yes and no are not words.
    none(
        &hotel,
        column,
        &with(
            "(c.data_type = 'datetime') <> \
                 (c.column_name REGEXP '(_at|_until)$' OR c.column_name = 'since')",
        ),
    );
    none(&hotel, column, &with("c.data_type = 'timestamp'"));
    none(&hotel, column, &with("c.column_type LIKE 'enum(''0''%'"));
    none(
        &hotel,
        column,
        &with(
            "c.column_name REGEXP '^(is|has|can|may|allows|hides|blocks|ignores)_' \
                 AND c.column_type <> 'tinyint(1)'",
        ),
    );
}

/// A small hotel that has seen some years.
const OLD_HOTEL: &str = "
INSERT INTO emulator_settings (`key`, value, comment) VALUES ('hotel.name', 'Prova', NULL);
INSERT INTO permission_ranks (id, rank_name, level) VALUES (1, 'Member', 1), (7, 'Boss', 7);
INSERT INTO permission_definitions (permission_key, comment, rank_1, rank_7)
    VALUES ('acc_anywhere', '', 0, 1), ('acc_at_home', '', 2, 1), ('acc_nobody', '', 0, 0);
INSERT INTO special_enables (effect_id, min_rank) VALUES (102, 7), (103, 99);
INSERT INTO users (id, username, password, account_created, last_online, `rank`, gender, home_room,
        ip_register, ip_current, auth_ticket)
    VALUES (1, 'Ada', 'x', 1700000000, 1700000060, 7, 'F', 50, '', '', 'ticket'),
        (2, 'Bo', 'x', 1700000000, 0, 1, 'M', 99, '', '', 'ticket');
INSERT INTO users_settings (user_id, volume_trax, block_alerts, can_trade, chat_font_size, guild_id)
    VALUES (1, 30, '1', '0', 7, 5);
INSERT INTO user_nick_icons (id, user_id, icon_key, active) VALUES (1, 1, 'a', 0), (2, 1, 'b', 1),
    (3, 1, 'c', 1);
INSERT INTO messenger_friendships (user_one_id, user_two_id, relation, friends_since)
    VALUES (1, 2, 3, 1700000000), (1, 9, 0, 0);
INSERT INTO users_ignored (user_id, target_id) VALUES (2, 1), (2, 1), (2, 9);
INSERT INTO room_models (name, door_x, door_y, heightmap, public_items) VALUES ('model_a', 3, 5, 'x0', '');
INSERT INTO rooms (id, owner_id, name, model, state, password, guild_id, tags, override_model, wall_height,
        idle_sleep_timeout_seconds, paper_wall)
    VALUES (50, 1, 'Home', 'model_a', 'friends_only', '', 5, 'one;;\\\"two\\\"', '1', -1, 60, '12.3'),
        (51, 9, 'Nobody''s', 'model_a', 'open', '', 0, '', '0', 0, 0, '0.0');
INSERT INTO room_models_custom (id, name, door_x, door_y, door_dir, heightmap) VALUES (50, 'c', 1, 2, 4, '00');
INSERT INTO room_bans (room_id, user_id, ends) VALUES (50, 2, 5), (50, 2, 2147483647);
INSERT INTO guilds (id, user_id, name, room_id, date_created) VALUES (5, 1, 'Club', 50, 1700000000);
INSERT INTO guilds_members (guild_id, user_id, level_id) VALUES (5, 1, 0), (5, 2, 3), (5, 2, 2);
INSERT INTO items_base (id, item_name, type, multiheight, interaction_modes_count)
    VALUES (1, 'crate', 's', '0.50;1.00;', 2), (2, 'poster', 'I', '0', 1), (3, 'effect', 'e', '0', 1);
INSERT INTO items (id, user_id, room_id, item_id, x, y, z, rot, wall_pos, wired_data, limited_data, expires)
    VALUES (1, 1, 50, 1, 4, 5, 1.5, 2, '', 'old', '50:3', -1),
        (2, 1, 50, 2, 4, 5, 0, 0, ':w=1,2 l=3,4 l', '', '0:0', 1700000000),
        (3, 1, 0, 1, 4, 5, 1.5, 2, '', '', '0:0', -1), (4, 1, 51, 1, 1, 1, 0, 0, '', '', 'x', -1),
        (5, 9, 50, 1, 0, 0, 0, 0, '', '', '0:0', -1);
INSERT INTO builders_club_items (item_id, user_id) VALUES (3, 1);
INSERT INTO bots (id, user_id, room_id, name, chat_lines) VALUES (1, 1, 50, 'Bo', 'one\rtwo; \\\"three\\\"\r\rfour\r');
INSERT INTO bot_serves (`keys`, item) VALUES ('Tea; cup of tea', 1), ('tea', 2);
INSERT INTO pet_actions (pet_type, pet_name, happy_actions) VALUES (4, 'Bear', 'jmp;;sit');
INSERT INTO pet_vocals (pet_id, type, message) VALUES (0, 'DISOBEY', 'No.'), (4, 'HUNGRY', 'Grr.');
INSERT INTO users_pets (id, user_id, room_id, name, race, type, color, created)
    VALUES (1, 1, 0, 'Rex', 1, 4, 'FFFFFF', 1700000000);
INSERT INTO wordfilter (`key`, replacement, hide) VALUES ('darn', 'bobba', '1');
INSERT INTO bans (user_id, user_staff_id, timestamp, ban_expire, type) VALUES (2, 9, 1700000000, 2147483647, 'super');
INSERT INTO chatlogs_room (room_id, user_from_id, user_to_id, message, timestamp)
    VALUES (50, 1, 2, 'hi', 1700000000), (51, 1, 0, 'ho', 1700000000);
";

/// What there is afterwards: in which table, what of it, and that.
const NEW_HOTEL: [(&str, &str, &str); 27] = [
    (
        "rank_permissions",
        "rank_id, permission, extent ORDER BY rank_id, permission",
        "1 acc_at_home own_rooms | 7 acc_anywhere everywhere | 7 acc_at_home everywhere",
    ),
    ("rank_effects", "effect, rank_id", "102 7"),
    (
        "users",
        "id, name, gender, joined_at, COALESCE(last_seen_at, 'never') ORDER BY id",
        "1 Ada female 2023-11-14 22:13:20 2023-11-14 22:14:20 | 2 Bo male 2023-11-14 22:13:20 never",
    ),
    // Whoever has no settings has the usual ones, and a size of letters there is not is none.
    (
        "user_preferences",
        "user_id, volume_music, blocks_alerts, COALESCE(chat_text_size, 'usual') ORDER BY user_id",
        "1 30 1 usual | 2 100 0 usual",
    ),
    (
        "user_icons",
        "user_id, icon, COALESCE(is_worn, '-') ORDER BY icon",
        "1 a - | 1 b 1 | 1 c -",
    ),
    (
        "user_friends",
        "user_id, friend_id, relation ORDER BY user_id",
        "1 2 3 | 2 1 0",
    ),
    ("user_ignores", "user_id, ignored_id", "2 1"),
    (
        "user_profiles",
        "user_id, COALESCE(home_room_id, '-'), COALESCE(guild_id, '-') ORDER BY user_id",
        "1 50 5 | 2 - -",
    ),
    (
        "rooms",
        "id, access, COALESCE(password, '-')",
        "50 friends -",
    ),
    (
        "room_tags",
        "room_id, position, tag ORDER BY position",
        "50 1 one | 50 3 \"two\"",
    ),
    ("room_plans", "room_id, door_x, squares", "50 1 00"),
    (
        "room_looks",
        "room_id, wallpaper, COALESCE(wall_height, '-')",
        "50 12.3 -",
    ),
    ("room_rules", "room_id, COALESCE(sleeps_after, '-')", "50 -"),
    (
        "room_bans",
        "room_id, user_id, ends_at",
        "50 2 2038-01-19 03:14:07",
    ),
    ("guilds", "id, room_id", "5 50"),
    (
        "guild_members",
        "user_id, standing ORDER BY user_id",
        "1 owner | 2 applicant",
    ),
    (
        "articles",
        "id, mount ORDER BY id",
        "1 floor | 2 wall | 3 none",
    ),
    (
        "article_heights",
        "state, height ORDER BY state",
        "0 0.50 | 1 1.00",
    ),
    (
        "items",
        "id, COALESCE(room_id, '-'), COALESCE(x, '-'), COALESCE(wall_place, '-'), is_club_loan, COALESCE(limited_number, '-'), COALESCE(limited_to, '-') ORDER BY id",
        "1 50 4 - 0 3 50 | 2 50 - :w=1,2 l=3,4 l 0 - - | 3 - - - 1 - - | 4 - - - 0 - -",
    ),
    ("item_wired", "item_id, setup", "1 old"),
    (
        "bot_lines",
        "position, text ORDER BY position",
        "1 one | 2 two; \"three\" | 4 four",
    ),
    (
        "bot_drinks",
        "word, hand_item ORDER BY word",
        "cup of tea 1 | tea 1",
    ),
    (
        "pet_gestures",
        "mood, position, gesture ORDER BY position",
        "happy 1 jmp | happy 3 sit",
    ),
    (
        "pet_lines",
        "COALESCE(kind_id, 'all'), occasion, text ORDER BY id",
        "all disobey No. | 4 hungry Grr.",
    ),
    ("pets", "name, kind_id, COALESCE(hair, '-')", "Rex 4 -"),
    (
        "bans",
        "kind, user_id, COALESCE(banned_by, '-'), ends_at",
        "all 2 - 2038-01-19 03:14:07",
    ),
    (
        "log_chat",
        "COALESCE(room_id, '-'), COALESCE(listener_id, '-'), text ORDER BY id",
        "50 2 hi | - - ho",
    ),
];

#[test]
fn what_an_old_hotel_has_finds_its_place() {
    let (Some(old), Some(new)) = (Fixture::plain(), new_hotel()) else {
        return;
    };
    old.run(OLD_HOTEL);
    new.run(
        &IMPORT
            .replace("`emulator`", &format!("`{}`", old.name))
            .replace("'emulator'", &format!("'{}'", old.name)),
    );
    for (table, what, expected) in NEW_HOTEL {
        let (what, order) = what.split_once(" ORDER BY ").unwrap_or((what, "1"));
        let found = new.ask(&format!(
            "SELECT GROUP_CONCAT(CONCAT_WS(' ', {what}) ORDER BY {order} SEPARATOR ' | ') FROM {table}"
        ));
        assert_eq!(found, expected, "{table}");
    }
}
