//! The one wide table that hotels of Arcturus had for their ranks, which nothing goes by any more.
//!
//! The migrations take it apart into `permission_ranks` and `permission_definitions`, and leave it where it is. Here it goes,
//! as soon as it is certain that all of it is somewhere else.

use std::sync::LazyLock;

use mysql::Conn;
use mysql::prelude::Queryable;
use octane_persistence::DatabaseConfig;
use regex::Regex;

use super::schema::Schema;
use super::scripts::Script;
use super::{Backup, UpgradeError, connect, lock};

/// What it is called.
pub(super) const OLD: &str = "permissions";
/// Where the ranks are now, and what each of them may do.
pub(super) const RANKS: &str = "permission_ranks";
const DEFINITIONS: &str = "permission_definitions";

/// What only a website shows of a rank, and what it is unless somebody has said otherwise. Those have gone on writing it into
/// the old table.
const SHOWN: [(&str, &str); 4] = [
    ("hidden_rank", "0"),
    ("job_description", "Here to help"),
    ("staff_color", "#327fa8"),
    ("staff_background", "staff-bg.png"),
];

/// What the website has done to the database, and the first after which it does without the old table.
const WEBSITE: &str = "octane_cms_migrations";
const WITHOUT: u32 = 84;

/// For how many seconds a table may be in use by others before it is left as it is.
const WAITS_FOR: &str = "SET SESSION lock_wait_timeout = 30";

/// Where a statement names the table, and not a column or a word.
#[expect(clippy::expect_used, reason = "it is used by the tests")]
static NAMED: LazyLock<Regex> = LazyLock::new(|| {
    let pattern = r"(?i)\b(?:from|join|into|update|table)\s+`?permissions`?(?:\s|;|$)";
    Regex::new(pattern).expect("a pattern")
});

/// What became of the old table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OldRanks {
    /// There was none.
    Gone,
    /// It was there, and is not any more.
    Dropped,
    /// It is still there, because of this.
    Kept(String),
}

/// Takes the old table away, unless something is in it that is nowhere else or somebody still needs it. The database is copied
/// first if there is a `backup`.
///
/// # Errors
///
/// [`UpgradeError`] when the database cannot be looked at or copied, or does not let go of the table, which is still there then.
pub fn drop_old_ranks(
    access: &DatabaseConfig,
    backup: Option<&Backup>,
) -> Result<OldRanks, UpgradeError> {
    let mut conn = connect(access)?;
    lock(&mut conn)?;
    let schema = Schema::read(&mut conn)?;
    // A view of that name is somebody's own, and so is a table that has something else in it.
    let is_table: Option<u8> = conn.query_first(format!(
        "SELECT 1 FROM information_schema.TABLES WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = '{OLD}' \
         AND TABLE_TYPE = 'BASE TABLE'"
    ))?;
    if is_table.is_none() || !schema.has_column(OLD, "rank_name") {
        return Ok(OldRanks::Gone);
    }
    if let Some(why) = why_not(&mut conn, &schema)? {
        return Ok(OldRanks::Kept(why));
    }
    if let Some(backup) = backup {
        backup.make(access, "the-old-ranks-go", &[])?;
    }
    conn.query_drop(WAITS_FOR)?;
    for (column, usual) in SHOWN {
        if schema.has_column(OLD, column) && schema.has_column(RANKS, column) {
            conn.query_drop(format!(
                "UPDATE `{RANKS}` new JOIN `{OLD}` old ON old.`id` = new.`id` SET new.`{column}` = old.`{column}` \
                 WHERE new.`{column}` = '{usual}' AND old.`{column}` <> '{usual}'"
            ))?;
        }
    }
    conn.query_drop(format!("DROP TABLE `{OLD}`"))?;
    Ok(OldRanks::Dropped)
}

/// Why it has to stay, if it has to.
fn why_not(conn: &mut Conn, schema: &Schema) -> Result<Option<String>, UpgradeError> {
    if schema.has_table(WEBSITE) {
        let knows: Option<u8> =
            conn.query_first(format!("SELECT 1 FROM `{WEBSITE}` WHERE `id` = {WITHOUT}"))?;
        if knows.is_none() {
            return Ok(Some(
                "the website still reads it: update Octane-CMS and start it once".to_owned(),
            ));
        }
    }
    let known: Option<u8> = conn.query_first(format!("SELECT 1 FROM `{DEFINITIONS}` LIMIT 1"))?;
    if known.is_none() {
        return Ok(Some(format!("{DEFINITIONS} has nothing in it")));
    }
    // One that nobody has is one that the hotel has done away with.
    let missed: Vec<i32> = conn.query(format!(
        "SELECT old.`id` FROM `{OLD}` old LEFT JOIN `{RANKS}` new ON new.`id` = old.`id` \
         WHERE new.`id` IS NULL AND EXISTS (SELECT 1 FROM `users` WHERE `users`.`rank` = old.`id`) ORDER BY old.`id`"
    ))?;
    Ok((!missed.is_empty()).then(|| {
        format!("people have these ranks, which are in it and not in {RANKS}: {missed:?}")
    }))
}

/// Puts something in its place while these run, if any of them names it and it is gone: the emulator has it still, and changes
/// it as well as the tables that count.
pub(super) fn stand_in(
    conn: &mut Conn,
    schema: &Schema,
    pending: &[&Script],
) -> Result<(), UpgradeError> {
    let is_named = || pending.iter().any(|script| NAMED.is_match(script.text()));
    if schema.has_table(OLD) || !schema.has_table(RANKS) || !is_named() {
        return Ok(());
    }
    conn.query_drop(format!("CREATE TABLE `{OLD}` LIKE `{RANKS}`"))?;
    conn.query_drop(format!("INSERT INTO `{OLD}` SELECT * FROM `{RANKS}`"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_told_from_whatever_else_has_that_name_in_it() {
        for (text, is_named) in [
            ("ALTER TABLE `permissions` ADD COLUMN a INT;", true),
            ("SELECT 1 FROM permissions", true),
            ("update  Permissions\nSET a = 1", true),
            ("UPDATE permission_ranks SET a = 1", false),
            ("INSERT INTO permissions_log VALUES (1)", false),
            ("INSERT INTO texts VALUES ('all permissions ')", false),
        ] {
            assert_eq!(NAMED.is_match(text), is_named, "{text}");
        }
    }
}
