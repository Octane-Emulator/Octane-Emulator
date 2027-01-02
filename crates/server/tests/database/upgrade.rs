//! Bringing a database up to date, as the emulator does. The two were run over the same databases, and left the same in them.

use std::collections::BTreeSet;
use std::path::PathBuf;

use octane_server::upgrade::{
    self, Audit, Backup, OldRanks, REPORT, Strictness, UpgradeError, Upgraded,
};

use crate::fixture::{Fixture, OLD_SCHEMA, SCHEMA};

/// How many there are, and the first of them, which makes a new database.
const COUNT: usize = 309;

const HISTORY: &str = "SELECT COUNT(*) FROM flyway_schema_history";

fn bring(hotel: &Fixture) -> Result<Upgraded, UpgradeError> {
    upgrade::bring_up_to_date(&hotel.access(), None)
}

fn versions(upgraded: &Upgraded) -> Vec<String> {
    upgraded.run.iter().map(ToString::to_string).collect()
}

/// Has the history say nothing of these.
fn forget(hotel: &Fixture, versions: &str) {
    hotel.run(&format!(
        "DELETE FROM flyway_schema_history WHERE version IN ({versions});\n"
    ));
}

/// Each column of the tables the hotel's own tests go over.
fn columns(hotel: &Fixture) -> BTreeSet<Vec<String>> {
    let tables = SCHEMA.lines().filter_map(|line| {
        let name = line.strip_prefix("CREATE TABLE `")?;
        name.split('`').next().map(|name| format!("'{name}'"))
    });
    let tables = tables.collect::<Vec<_>>().join(", ");
    let rows = hotel.rows(&format!(
        "SELECT TABLE_NAME, COLUMN_NAME, COLUMN_TYPE, IS_NULLABLE FROM information_schema.COLUMNS \
         WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME IN ({tables})"
    ));
    rows.into_iter().collect()
}

/// Rows that belong to nobody and rows that are there twice are found, said and written down, and keep only a strict hotel shut.
fn what_does_not_go_together(hotel: &Fixture) {
    let folder = std::env::temp_dir().join(format!("octane-audit-{}", std::process::id()));
    let file = folder.join(REPORT);
    let audit = |strictness| {
        let audit = Audit {
            strictness,
            ..Audit::default()
        };
        upgrade::audit(&hotel.access(), &audit, &folder)
    };
    audit(Strictness::Strict).unwrap();
    assert!(!file.exists());

    hotel.run(
        "SET FOREIGN_KEY_CHECKS = 0;\n\
         INSERT INTO users_favorite_rooms (user_id, room_id) VALUES (987654, 876543);\n\
         SET FOREIGN_KEY_CHECKS = 1;\n",
    );
    let report = upgrade::look_through(&hotel.access(), &Audit::default()).unwrap();
    assert!(!report.is_clean());
    let lines = report.lines();
    assert!(
        lines.iter().any(|line| line.contains("room_id=876543")),
        "{lines:?}"
    );
    audit(Strictness::Off).unwrap();
    assert!(!file.exists());
    audit(Strictness::Warn).unwrap();
    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(
        written["findings"].as_array().unwrap().len(),
        lines.len(),
        "{written}"
    );
    let shut = audit(Strictness::Strict).unwrap_err();
    assert!(matches!(shut, UpgradeError::Untidy { errors: 0, .. }));
    assert!(shut.advice().contains("--integrity=warn"));

    hotel.run("DELETE FROM users_favorite_rooms WHERE user_id = 987654;\n");
    audit(Strictness::Strict).unwrap();
    assert!(!file.exists(), "one of an earlier time is thrown away");
    std::fs::remove_dir_all(&folder).unwrap();
}

/// What the hotel itself leaves behind when it works as it should is not taken for wrong, and what only looks like it still is.
fn what_is_as_it_should_be(hotel: &Fixture) {
    let found = || {
        let report = upgrade::look_through(&hotel.access(), &Audit::default()).unwrap();
        let lines = report.lines().into_iter();
        let lines = lines.map(|line| line.split(" - ").next().unwrap_or_default().to_owned());
        let lines = lines.map(|line| line.split("] ").last().unwrap_or_default().to_owned());
        lines.collect::<Vec<_>>()
    };
    assert_eq!(found(), [""; 0]);
    hotel.run(
        "INSERT INTO users (id, username, password, account_created, ip_register, ip_current)
    VALUES (987601, 'trader', '', 0, '', '');
INSERT INTO items_base (id, item_name) VALUES (987600, 'chair');
INSERT INTO items (id, user_id, room_id, item_id) VALUES
    (987601, -1, 0, 987600), (987602, -1, 0, 987600), (987603, 987601, 0, 987600),
    (987604, 987601, 0, 987600), (987605, 987601, -1, 987600);
INSERT INTO trax_playlist (trax_item_id, item_id) VALUES (987604, 987605);
INSERT INTO marketplace_items (item_id, user_id, price, timestamp, state) VALUES
    (987601, 987601, 5, 1, 1), (987602, 987601, 5, 1, 3),
    (987603, 987601, 5, 1, 2), (987603, 987601, 5, 2, 2), (987601, 987601, 5, 1, 2),
    (987699, 987601, 5, 1, 2), (987603, 987698, 5, 1, 2);
",
    );
    assert_eq!(found(), [""; 0]);
    hotel.run(
        "INSERT INTO items (id, user_id, room_id, item_id) VALUES
    (987606, -1, 0, 987600), (987607, 987601, -1, 987600), (987608, 987697, 0, 987600);
INSERT INTO marketplace_items (item_id, user_id, price, timestamp, state) VALUES
    (987606, 987601, 5, 1, 2), (987608, 987601, 5, 1, 1),
    (987601, 987601, 5, 1, 1), (987696, 987601, 5, 1, 1), (987602, 987698, 5, 1, 1);
",
    );
    assert_eq!(
        found(),
        [
            "items.owner (orphan): 2 rows",
            "items.room (orphan): 1 rows",
            "marketplace.item (orphan): 1 rows",
            "marketplace.user (orphan): 1 rows",
            "duplicates.marketplace-item (duplicate): 2 rows",
        ]
    );
    hotel.run(
        "DELETE FROM marketplace_items WHERE item_id BETWEEN 987601 AND 987699;
DELETE FROM trax_playlist WHERE item_id = 987605;
DELETE FROM items WHERE id BETWEEN 987601 AND 987608;
DELETE FROM items_base WHERE id = 987600;
DELETE FROM users WHERE id = 987601;
",
    );
}

/// An index that is not there is missed, and one that another does the work of is not.
fn an_index_that_is_gone(hotel: &Fixture) {
    let look = || upgrade::look_at_indexes(&hotel.access()).unwrap();
    let before = look();
    assert_eq!(before.missing, [""; 0]);
    assert!(before.wanted > 0);
    hotel.run("ALTER TABLE room_mutes DROP INDEX idx_room_mutes_ends;\n");
    let missing = look().missing;
    assert_eq!(missing, ["room_mutes.idx_room_mutes_ends(ends)"]);
    hotel.run("ALTER TABLE room_mutes ADD INDEX another (ends, user_id);\n");
    assert_eq!(look().missing, [""; 0]);
    hotel.run("ALTER TABLE room_mutes DROP INDEX another, ADD INDEX idx_room_mutes_ends (ends);\n");
}

#[test]
fn somebodys_furniture_is_not_looked_for_among_that_of_everybody() {
    let Some(hotel) = Fixture::new() else { return };
    let add = || upgrade::add_indexes(&hotel.access()).unwrap();
    let missing = || upgrade::look_at_indexes(&hotel.access()).unwrap().missing;
    let is_missed = || missing().iter().any(|it| it.starts_with("items."));
    // The hotel that has run for years is without, and a new one is not.
    assert_eq!(is_missed(), Fixture::is_old());
    if !Fixture::is_old() {
        assert_eq!(add(), [""; 0]);
        hotel.run("ALTER TABLE items DROP INDEX room_id;\n");
        assert!(is_missed());
    }
    assert_eq!(add(), ["idx_items_user_room"]);
    assert!(!is_missed());
    assert_eq!(add(), [""; 0], "it is there");

    // One that does as well is left as it is.
    hotel.run(
        "ALTER TABLE items DROP INDEX idx_items_user_room, ADD INDEX own (user_id, room_id, item_id);\n",
    );
    assert_eq!(add(), [""; 0]);

    // A name that something else has is no reason to change that.
    hotel.run("ALTER TABLE items DROP INDEX own, ADD INDEX idx_items_user_room (x);\n");
    assert!(upgrade::add_indexes(&hotel.access()).is_err());
    assert!(is_missed());
}

/// The old table of ranks, in a hotel that has the new ones as well, with somebody of the fifth rank.
fn with_old_ranks() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    if !hotel.has_column("permissions", "id") {
        hotel.run("CREATE TABLE permissions LIKE permission_ranks;\n");
    }
    // As a website that has been running for years may have it.
    hotel.run(
        "ALTER TABLE permissions CONVERT TO CHARACTER SET utf8mb4 COLLATE utf8mb4_general_ci;
DELETE FROM permissions;
DELETE FROM permission_ranks;
DELETE FROM permission_definitions;
INSERT INTO permission_ranks (id, rank_name, badge, staff_color, job_description) VALUES
    (1, 'Player', 'A', '#327fa8', 'Here to help'), (5, 'Guard', 'B', '#111111', 'Here to help'),
    (6, 'Chief', 'C', '#327fa8', 'Leads');
INSERT INTO permissions (id, rank_name, badge, staff_color, job_description, hidden_rank, prefix, prefix_color) VALUES
    (1, 'Old', 'X', '#327fa8', 'Here to help', 0, '', ''), (5, 'Old', 'X', '#222222', 'Guards', 1, '', ''),
    (6, 'Old', 'X', '#333333', 'Here to help', 0, '', ''), (9, 'Nobody has it', '', '', '', 0, '', '');
INSERT INTO permission_definitions (permission_key, comment) VALUES ('acc_a', '');
INSERT INTO users (id, username, password, account_created, ip_register, ip_current, `rank`)
    VALUES (501, 'guard', '', 0, '', '', 5);
",
    );
    Some(hotel)
}

#[test]
fn the_old_ranks_go_once_what_is_in_them_is_with_the_new() {
    let Some(hotel) = with_old_ranks() else {
        return;
    };
    let drop = || upgrade::drop_old_ranks(&hotel.access(), None).unwrap();
    assert_eq!(drop(), OldRanks::Dropped);
    assert_eq!(drop(), OldRanks::Gone);
    let ranks = "SELECT id, rank_name, badge, staff_color, job_description, hidden_rank, staff_background \
                 FROM permission_ranks ORDER BY id";
    assert_eq!(
        hotel.rows(ranks),
        [
            [
                "1",
                "Player",
                "A",
                "#327fa8",
                "Here to help",
                "0",
                "staff-bg.png"
            ],
            ["5", "Guard", "B", "#111111", "Guards", "1", "staff-bg.png"],
            ["6", "Chief", "C", "#333333", "Leads", "0", "staff-bg.png"],
        ],
        "what somebody said of a rank in the new table counts, and what the hotel shows of it stays"
    );
}

#[test]
fn the_old_ranks_stay_as_long_as_somebody_needs_them() {
    let Some(hotel) = with_old_ranks() else {
        return;
    };
    let drop = || upgrade::drop_old_ranks(&hotel.access(), None).unwrap();
    let is_kept = |why: &str| {
        let OldRanks::Kept(reason) = drop() else {
            panic!("they are gone");
        };
        assert!(reason.contains(why), "{reason}");
        assert!(hotel.has_column("permissions", "rank_name"));
    };
    hotel.run("UPDATE users SET `rank` = 9 WHERE id = 501;\n");
    is_kept("[9]");
    hotel.run("DELETE FROM permission_definitions;\n");
    is_kept("permission_definitions");
    hotel.run(
        "UPDATE users SET `rank` = 5 WHERE id = 501;
INSERT INTO permission_definitions (permission_key, comment) VALUES ('acc_a', '');
CREATE TABLE octane_cms_migrations (id INT UNSIGNED NOT NULL PRIMARY KEY, name VARCHAR(255) NOT NULL);
INSERT INTO octane_cms_migrations VALUES (83, 'furni icons');
",
    );
    is_kept("Octane-CMS");

    // Without the copy that was asked for they stay as well.
    hotel.run("INSERT INTO octane_cms_migrations VALUES (84, 'ranks');\n");
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("copies-{}", hotel.name));
    let backup = Backup {
        folder: folder.clone(),
        program: "no-such-program".to_owned(),
        ..Backup::default()
    };
    let error = upgrade::drop_old_ranks(&hotel.access(), Some(&backup)).unwrap_err();
    assert!(matches!(error, UpgradeError::Backup(_)));
    assert!(hotel.has_column("permissions", "rank_name"));
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(drop(), OldRanks::Dropped);
}

#[test]
fn a_table_of_that_name_that_is_something_else_is_left_alone() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "DROP TABLE IF EXISTS permissions;
CREATE TABLE permissions (name VARCHAR(64) NOT NULL PRIMARY KEY, meaning TEXT);
",
    );
    let drop = || upgrade::drop_old_ranks(&hotel.access(), None).unwrap();
    assert_eq!(drop(), OldRanks::Gone);
    assert!(hotel.has_column("permissions", "meaning"));
    hotel.run(
        "DROP TABLE permissions;\nCREATE VIEW permissions AS SELECT * FROM permission_ranks;\n",
    );
    assert_eq!(drop(), OldRanks::Gone);
    assert!(hotel.has_column("permissions", "rank_name"));
}

/// One after the other in one database, as it takes a while to make it.
#[test]
fn a_new_database_is_made_and_kept_up() {
    if Fixture::is_old() {
        return;
    }
    let Some(hotel) = Fixture::empty() else {
        return;
    };
    let status = upgrade::status(&hotel.access()).unwrap();
    assert_eq!(status, "Schema state: EMPTY\nPending migrations: 309\n");
    let upgraded = bring(&hotel).unwrap();
    assert_eq!((upgraded.taken_over, upgraded.run.len()), (None, COUNT));
    assert_eq!(hotel.ask(HISTORY), COUNT.to_string());
    assert_eq!(bring(&hotel).unwrap(), Upgraded::default());
    let status = upgrade::status(&hotel.access()).unwrap();
    assert!(
        status.ends_with("Pending migrations: 0\nRuntime schema: compatible\n"),
        "{status}"
    );

    let ours = Fixture::new().unwrap();
    let (made, tested) = (columns(&hotel), columns(&ours));
    let only = |one: &BTreeSet<_>, other| one.difference(other).cloned().collect::<Vec<_>>();
    assert_eq!(only(&made, &tested), Vec::<Vec<String>>::new());
    assert_eq!(only(&tested, &made), Vec::<Vec<String>>::new());

    what_does_not_go_together(&hotel);
    what_is_as_it_should_be(&hotel);
    an_index_that_is_gone(&hotel);
    a_history_that_lags_behind(&hotel);
    one_that_is_not_known(&hotel);
    no_copy_no_change(&hotel);
    chests_and_boxes(&hotel);
    ranks(&hotel);
    the_old_ranks_go(&hotel);
    larger_photos(&hotel);
    something_that_is_gone(&hotel);
}

fn larger_photos(hotel: &Fixture) {
    let names = ["planes", "sprites", "plane_texture_pixels"];
    for (had, has) in [
        (["64", "1024", "1048576"], "512,2048,4194304"),
        (["65", "99", "1048577"], "65,99,1048577"),
    ] {
        for (name, value) in names.iter().zip(had) {
            hotel.run(&format!(
                "REPLACE INTO emulator_settings (`key`, `value`) VALUES ('camera.render.limits.{name}', '{value}');\n"
            ));
        }
        // The one after it makes a table, which would show that all before it have been run.
        hotel.run("DROP TABLE users_reserved_names;\n");
        forget(
            hotel,
            "'20270101100000', '20270101110000', '20270102100000', '20270102110000'",
        );
        bring(hotel).unwrap();
        let limits = "SELECT GROUP_CONCAT(`value` ORDER BY FIELD(`key`, 'camera.render.limits.planes', \
                      'camera.render.limits.sprites', 'camera.render.limits.plane_texture_pixels')) \
                      FROM emulator_settings WHERE `key` IN ('camera.render.limits.planes', \
                      'camera.render.limits.sprites', 'camera.render.limits.plane_texture_pixels')";
        assert_eq!(hotel.ask(limits), has, "only what nobody chose moves");
    }
}

fn a_history_that_lags_behind(hotel: &Fixture) {
    // It makes a table that is there.
    forget(hotel, "'20260802090000'");
    let error = bring(hotel).unwrap_err();
    assert!(
        matches!(&error, UpgradeError::Statement { number: 5, .. }),
        "{error}"
    );
    assert!(error.advice().contains("--migrations=reconcile"));
    let failed = "SELECT success FROM flyway_schema_history WHERE version = '20260802090000'";
    assert_eq!(hotel.ask(failed), "0");
    let error = bring(hotel).unwrap_err();
    assert!(matches!(error, UpgradeError::Unfinished(version) if version == "20260802090000"));
    upgrade::repair(&hotel.access()).unwrap();
    let status = upgrade::status(&hotel.access()).unwrap();
    assert!(
        status.ends_with("  = V20260802090000 catalog versioned drafts\n"),
        "{status}"
    );
    upgrade::reconcile(&hotel.access()).unwrap();
    assert_eq!(hotel.ask(failed), "1");
    assert_eq!(bring(hotel).unwrap(), Upgraded::default());
}

fn one_that_is_not_known(hotel: &Fixture) {
    let rename = |from: &str, to: &str| {
        hotel.run(&format!(
            "UPDATE flyway_schema_history SET version = '{to}' WHERE version = '{from}';\n"
        ));
    };
    rename("20261229110000", "20991229110000");
    assert!(matches!(bring(hotel), Err(UpgradeError::Missing(_))));
    rename("20991229110000", "20261229110000");
    hotel.run("UPDATE flyway_schema_history SET checksum = 7 WHERE version = '20261229110000';\n");
    assert!(matches!(bring(hotel), Err(UpgradeError::Changed(_))));
    upgrade::repair(&hotel.access()).unwrap();
    assert_eq!(bring(hotel).unwrap(), Upgraded::default());
}

fn no_copy_no_change(hotel: &Fixture) {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("copies-{}", hotel.name));
    let backup = Backup {
        folder: folder.clone(),
        program: "no-such-program".to_owned(),
        ..Backup::default()
    };
    let bring = || upgrade::bring_up_to_date(&hotel.access(), Some(&backup));
    assert_eq!(
        bring().unwrap(),
        Upgraded::default(),
        "there is nothing to do, and so no copy"
    );
    forget(hotel, "'20261229110000'");
    let before = hotel.ask(HISTORY);
    assert!(matches!(bring(), Err(UpgradeError::Backup(_))));
    assert_eq!(hotel.ask(HISTORY), before);
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
    std::fs::remove_dir(&folder).unwrap();
}

/// What is in a chest, and how bad a box says things are.
fn chests_and_boxes(hotel: &Fixture) {
    forget(hotel, "'20261017200000', '20261020130000'");
    hotel.run(
        r#"
INSERT INTO users (id, username, password, ip_register, ip_current, credits) VALUES (101, 'anna', '', '', '', 100);
INSERT INTO users_currency VALUES (101, 5, 7);
INSERT INTO items_base (id, sprite_id, item_name, public_name, interaction_type) VALUES
    (600001, 1, 'c', 'c', 'wf_storage_coins1'), (600002, 1, 'f', 'f', 'wf_storage_furni1'),
    (600004, 1, 'l', 'l', 'wf_act_log');
INSERT INTO items (id, user_id, room_id, item_id, wired_data) VALUES
    (901, 101, 1, 600001, '{"entries":[{"kind":0,"type":-1,"quantity":1200},{"kind":0,"type":5,"quantity":30}]}'),
    (902, 101, 1, 600002, '{"entries":[{"kind":0,"type":-1,"quantity":77}],"furniItems":[{"baseItemId":55,"extradata":"2"}]}'),
    (903, 101, 1, 600001, '{cut'),
    (904, 999, 1, 600001, '{"entries":[{"kind":0,"type":5,"quantity":9}]}'),
    (911, 101, 1, 600004, '{"message":"a","logLevel":0}'), (912, 101, 1, 600004, '1\t2');
"#,
    );
    let ran = bring(hotel).unwrap();
    assert_eq!(
        versions(&ran),
        ["20261017200000", "20261020130000", "20261229110000"]
    );
    let chests = "SELECT i.id, kind, coins, capacity_level, i.wired_data FROM wired_chests w \
                  JOIN items i ON i.id = w.item_id WHERE i.id > 900 ORDER BY i.id";
    let left = r#"{"entries":[{"kind":0,"type":5,"quantity":9}]}"#;
    assert_eq!(
        hotel.rows(chests),
        [
            ["901", "0", "1200", "0", ""],
            ["902", "1", "0", "4", ""],
            ["903", "0", "0", "0", "{cut"],
            ["904", "0", "0", "0", left],
        ]
    );
    let inside = "SELECT CONCAT(chest_id, ' ', item_id, ' ', extra_data) FROM wired_chest_items";
    assert_eq!(hotel.ask(inside), "902 55 2");
    let purse = "SELECT CONCAT(credits, ' ', amount) FROM users JOIN users_currency ON user_id = id AND type = 5 \
                 WHERE id = 101";
    assert_eq!(hotel.ask(purse), "177 37");
    let boxes = "SELECT GROUP_CONCAT(wired_data ORDER BY id) FROM items WHERE id IN (911, 912)";
    assert_eq!(hotel.ask(boxes), "{\"message\":\"a\",\"logLevel\":3},1\t2");

    // To run it again changes nothing, and pays nobody twice.
    forget(hotel, "'20261017200000'");
    hotel.run("DELETE FROM wired_chests WHERE item_id = 901;\nUPDATE items SET wired_data = '{\"entries\":[{\"kind\":0,\"type\":5,\"quantity\":30}]}' WHERE id = 901;\n");
    bring(hotel).unwrap();
    assert_eq!(hotel.ask(purse), "177 37");
}

/// What the ranks of a hotel of Arcturus may do.
fn ranks(hotel: &Fixture) {
    forget(hotel, "'20260518000400'");
    hotel.run(
        "DELETE FROM permission_ranks;
ALTER TABLE permissions ADD COLUMN cmd_mine enum('0','1','2') NOT NULL DEFAULT '2', ADD COLUMN odd varchar(9) NULL;
INSERT INTO permissions (id, rank_name, prefix, prefix_color) VALUES (12, 'Mine', '', '');
",
    );
    let error = bring(hotel).unwrap_err();
    assert!(
        matches!(error, UpgradeError::Coded { .. }),
        "one of the two is empty: {error}"
    );
    upgrade::repair(&hotel.access()).unwrap();
    hotel.run("DELETE FROM permission_definitions;\n");
    assert_eq!(versions(&bring(hotel).unwrap()), ["20260518000400"]);
    let mine = "SELECT CONCAT(max_value, ' ', rank_1, ' ', rank_12, ' ', comment) FROM permission_definitions \
                WHERE permission_key = 'cmd_mine'";
    assert_eq!(
        hotel.ask(mine),
        "2 2 2 Controls access to the :mine command. Values: 0 = disabled, 1 = allowed, 2 = allowed with room-owner rights."
    );
    let odd = "SELECT COUNT(*) FROM permission_definitions WHERE permission_key = 'odd'";
    assert_eq!(hotel.ask(odd), "0");
}

/// The hotel goes by the two tables alone, and what the emulator still does to the old one does no harm.
fn the_old_ranks_go(hotel: &Fixture) {
    let drop = || upgrade::drop_old_ranks(&hotel.access(), None).unwrap();
    assert_eq!(drop(), OldRanks::Dropped);
    assert!(!hotel.has_column("permissions", "id"));
    assert_eq!(drop(), OldRanks::Gone);
    assert_eq!(bring(hotel).unwrap(), Upgraded::default());
    let status = upgrade::status(&hotel.access()).unwrap();
    assert!(status.ends_with("Runtime schema: compatible\n"), "{status}");

    // That one comes back below with what is run again, as all of them were taken away before.
    let held = "SELECT GROUP_CONCAT(CONCAT_WS(' ', permission_key, rank_1, rank_7, rank_12) ORDER BY permission_key) \
                FROM permission_definitions WHERE permission_key <> 'cmd_errors'";
    let before = hotel.ask_long(held);
    let named = ["20260721090000", "20260801090000"];
    forget(hotel, &format!("'{}'", named.join("', '")));
    assert_eq!(versions(&bring(hotel).unwrap()), named);
    assert_eq!(hotel.ask_long(held), before);
    assert_eq!(drop(), OldRanks::Dropped, "what stood in for it goes too");

    // Without a history it is still known for a hotel's, and nothing is done again because of what is gone.
    hotel.run("DELETE FROM flyway_schema_history;\n");
    let ran = versions(&bring(hotel).unwrap());
    assert!(ran.len() < 15, "{ran:?}");
    assert_eq!(hotel.ask_long(held), before);
    drop();
}

fn something_that_is_gone(hotel: &Fixture) {
    hotel.run("ALTER TABLE users DROP COLUMN motto;\nDROP TABLE polls;\n");
    let error = bring(hotel).unwrap_err();
    let UpgradeError::Contract(lacks) = error else {
        panic!("{error}");
    };
    assert_eq!(lacks, ["missing table polls", "missing column users.motto"]);
}

/// The whole of one that has run for years.
#[test]
fn a_hotel_without_a_history_is_taken_over_as_it_is() {
    if !Fixture::is_old() {
        return;
    }
    let Some(hotel) = Fixture::empty() else {
        return;
    };
    // The client that reads such a file is told what is between statements; here it is always the same.
    let whole = OLD_SCHEMA.replace('\r', "").replace("\nDELIMITER //", "");
    hotel.run(&whole.replace("\nDELIMITER ;", "").replace("'//\n", "';\n"));
    let status = upgrade::status(&hotel.access()).unwrap();
    assert!(
        status.starts_with(
            "Schema state: RECOGNISED_EXISTING\nAdoption: record baseline V20261226161000\nPending migrations: 16\n"
        ),
        "{status}"
    );
    let upgraded = bring(&hotel).unwrap();
    assert_eq!(upgraded.taken_over.unwrap().to_string(), "20261226161000");
    assert_eq!(upgraded.run.len(), 16);
    assert_eq!(hotel.ask(HISTORY), "17");
    assert_eq!(bring(&hotel).unwrap(), Upgraded::default());

    // Without its history and a table it is ahead of what can be seen of the first of them.
    hotel.run("DELETE FROM flyway_schema_history;\nDROP TABLE reward_track_texts;\n");
    let upgraded = bring(&hotel).unwrap();
    let run = versions(&upgraded);
    assert!(run.contains(&"20260919150000".to_owned()), "{run:?}");
    assert!(run.len() < 20, "{run:?}");
    assert_eq!(
        hotel.ask("SELECT COUNT(*) > 0 FROM reward_track_texts"),
        "1"
    );
}

#[test]
fn a_database_of_something_else_is_left_alone() {
    let Some(hotel) = Fixture::empty() else {
        return;
    };
    hotel.run("CREATE TABLE users (id INT, username INT);\n");
    let error = bring(&hotel).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("it lacks users.password, users.auth_ticket, rooms"),
        "{error}"
    );
    let tables = "SELECT COUNT(*) FROM information_schema.TABLES WHERE TABLE_SCHEMA = DATABASE()";
    assert_eq!(hotel.ask(tables), "1");
    assert!(matches!(
        upgrade::repair(&hotel.access()),
        Err(UpgradeError::Unknown(_))
    ));
}
