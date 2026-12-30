//! Bringing a database up to date, as the emulator does. The two were run over the same databases, and left the same in them.

use std::collections::BTreeSet;
use std::path::PathBuf;

use octane_server::upgrade::{self, Audit, Backup, REPORT, Strictness, UpgradeError, Upgraded};

use crate::fixture::{Fixture, OLD_SCHEMA, SCHEMA};

/// How many there are, and the first of them, which makes a new database.
const COUNT: usize = 305;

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
    assert_eq!(status, "Schema state: EMPTY\nPending migrations: 305\n");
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
    an_index_that_is_gone(&hotel);
    a_history_that_lags_behind(&hotel);
    one_that_is_not_known(&hotel);
    no_copy_no_change(&hotel);
    chests_and_boxes(&hotel);
    ranks(&hotel);
    something_that_is_gone(&hotel);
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
            "Schema state: RECOGNISED_EXISTING\nAdoption: record baseline V20261226161000\nPending migrations: 12\n"
        ),
        "{status}"
    );
    let upgraded = bring(&hotel).unwrap();
    assert_eq!(upgraded.taken_over.unwrap().to_string(), "20261226161000");
    assert_eq!(upgraded.run.len(), 12);
    assert_eq!(hotel.ask(HISTORY), "13");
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
