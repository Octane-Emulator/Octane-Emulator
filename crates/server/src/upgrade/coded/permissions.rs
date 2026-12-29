//! What each rank may do, out of the one wide table that hotels of Arcturus have.
//!
//! That has a column for each permission, and plugins and hotels have put more there. All of them are taken over. A hotel that
//! has the two tables of Polaris already keeps what is in those.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::sync::LazyLock;

use mysql::prelude::Queryable;
use mysql::{Conn, Row};
use regex::Regex;

use crate::upgrade::UpgradeError;

/// The columns that are about the rank itself, and are no permissions.
const OWN: &str = "id, rank_name, hidden_rank, badge, job_description, staff_color, staff_background, level, room_effect, \
                   log_commands, prefix, prefix_color, auto_credits_amount, auto_pixels_amount, auto_gotw_amount, \
                   auto_points_amount";

/// What a column is like that only says no, yes, or yes in a room of one's own.
#[expect(clippy::expect_used, reason = "it is used by the tests")]
static FLAG: LazyLock<Regex> = LazyLock::new(|| {
    let pattern = r"(?i)^(?:enum\(.*\)|(?:tiny|small|medium|big)?int(?:\(\d+\))?(?:\s+unsigned)?(?:\s+zerofill)?)$";
    Regex::new(pattern).expect("a pattern")
});

struct Permission {
    name: String,
    /// The most it can be.
    most: i32,
    remark: String,
}

pub(super) fn take_apart(conn: &mut Conn) -> Result<(), UpgradeError> {
    let count = |conn: &mut Conn, table: &str| {
        let count = conn.query_first::<i64, _>(format!("SELECT COUNT(*) FROM `{table}`"));
        count.map(Option::unwrap_or_default)
    };
    let ranks = count(conn, "permission_ranks")?;
    let definitions = count(conn, "permission_definitions")?;
    if ranks > 0 && definitions > 0 {
        let ranks = numbers(conn, "permission_ranks")?;
        return make_columns(conn, &ranks);
    }
    if ranks != 0 || definitions != 0 {
        return Err(UpgradeError::Refused(format!(
            "permission_ranks has {ranks} rows and permission_definitions {definitions}, and nobody can say what was in the \
             other: put both back from a copy, or empty both"
        )));
    }
    conn.query_drop(
        "ALTER TABLE `permissions` \
         ADD COLUMN IF NOT EXISTS `hidden_rank` tinyint(1) NOT NULL DEFAULT 0 AFTER `rank_name`, \
         ADD COLUMN IF NOT EXISTS `job_description` varchar(255) NOT NULL DEFAULT 'Here to help' AFTER `badge`, \
         ADD COLUMN IF NOT EXISTS `staff_color` varchar(8) NOT NULL DEFAULT '#327fa8' AFTER `job_description`, \
         ADD COLUMN IF NOT EXISTS `staff_background` varchar(255) NOT NULL DEFAULT 'staff-bg.png' AFTER `staff_color`",
    )?;
    let ranks = numbers(conn, "permissions")?;
    if ranks.is_empty() {
        return Err(UpgradeError::Refused(
            "the table permissions has no ranks".to_owned(),
        ));
    }
    conn.query_drop(format!(
        "INSERT INTO `permission_ranks` ({OWN}) SELECT {OWN} FROM `permissions`"
    ))?;
    make_columns(conn, &ranks)?;
    let permissions = permissions(conn)?;
    if permissions.is_empty() {
        return Err(UpgradeError::Refused(
            "the table permissions has no permissions in it".to_owned(),
        ));
    }
    conn.exec_batch(
        "INSERT INTO `permission_definitions` (`permission_key`, `max_value`, `comment`) VALUES (?, ?, ?)",
        permissions.iter().map(|it| (&it.name, it.most, &it.remark)),
    )?;
    for rank in ranks {
        copy(conn, rank, &permissions)?;
    }
    Ok(())
}

fn numbers(conn: &mut Conn, table: &str) -> Result<Vec<i32>, UpgradeError> {
    Ok(conn.query(format!("SELECT `id` FROM `{table}` ORDER BY `id`"))?)
}

/// Sees to it that there is a column for each rank.
fn make_columns(conn: &mut Conn, ranks: &[i32]) -> Result<(), UpgradeError> {
    let there: Vec<String> = conn.query(
        "SELECT COLUMN_NAME FROM information_schema.COLUMNS \
         WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'permission_definitions'",
    )?;
    let there: BTreeSet<String> = there.iter().map(|name| name.to_lowercase()).collect();
    for column in ranks.iter().map(|rank| format!("rank_{rank}")) {
        if !there.contains(&column) {
            conn.query_drop(format!(
                "ALTER TABLE `permission_definitions` ADD COLUMN `{column}` tinyint(3) unsigned NOT NULL DEFAULT 0"
            ))?;
        }
    }
    Ok(())
}

fn permissions(conn: &mut Conn) -> Result<Vec<Permission>, UpgradeError> {
    let columns: Vec<(String, String, String)> = conn.query(
        "SELECT COLUMN_NAME, COLUMN_TYPE, COLUMN_COMMENT FROM information_schema.COLUMNS \
         WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'permissions' ORDER BY ORDINAL_POSITION",
    )?;
    let mut permissions = Vec::new();
    for (name, kind, remark) in columns {
        if OWN.split(", ").any(|own| own.eq_ignore_ascii_case(&name)) {
            continue;
        }
        if !FLAG.is_match(kind.trim()) {
            tracing::warn!(%name, %kind, "a column of the table permissions is no permission, and stays where it is");
            continue;
        }
        if !is_plain(&name) {
            return Err(UpgradeError::Refused(format!(
                "the table permissions has a column with the name {name:?}"
            )));
        }
        let most = if kind.contains("'2'") { 2 } else { 1 };
        let remark = if remark.trim().is_empty() {
            remark_on(&name, most)
        } else {
            remark
        };
        permissions.push(Permission { name, most, remark });
    }
    Ok(permissions)
}

/// Whether nothing else than a name can be meant by it.
fn is_plain(name: &str) -> bool {
    let is_plain = |sign: char| sign.is_ascii_alphanumeric() || sign == '_';
    name.chars().all(is_plain) && !name.starts_with(|sign: char| sign.is_ascii_digit())
}

/// Says what one is for of which nobody has.
fn remark_on(name: &str, most: i32) -> String {
    let subject = name.get(4..).filter(|it| !it.is_empty());
    let subject = subject.map_or_else(|| name.to_owned(), |it| it.replace('_', " "));
    let (mut remark, how) = if name.starts_with("cmd_") {
        let remark = "Controls access to the :".to_owned() + &subject;
        (remark + " command. Values: 0 = disabled, 1 = ", "allowed")
    } else if name.starts_with("acc_") {
        let remark = "Controls the ".to_owned() + &subject;
        (
            remark + " capability for this rank. Values: 0 = disabled, 1 = ",
            "enabled",
        )
    } else {
        return "Legacy permission value migrated from the Arcturus permissions table.".to_owned();
    };
    remark.push_str(how);
    if most == 2 {
        // Nothing keeps a text from being written to.
        let _ = write!(remark, ", 2 = {how} with room-owner rights.");
    } else {
        remark.push('.');
    }
    remark
}

/// Writes down what a rank may do.
fn copy(conn: &mut Conn, rank: i32, permissions: &[Permission]) -> Result<(), UpgradeError> {
    let names: Vec<String> = permissions
        .iter()
        .map(|it| format!("`{}`", it.name))
        .collect();
    let names = names.join(", ");
    // Asked for as text, which is how a choice out of several has its number.
    let row: Option<Row> = conn.query_first(format!(
        "SELECT {names} FROM `permissions` WHERE `id` = {rank}"
    ))?;
    let Some(row) = row else {
        return Err(UpgradeError::Refused(format!("rank {rank} is gone")));
    };
    let mut values = Vec::with_capacity(permissions.len());
    for (index, permission) in permissions.iter().enumerate() {
        let value: Option<Option<String>> = row.get(index);
        let value = value
            .flatten()
            .map_or(Ok(0), |value| value.trim().parse::<i32>());
        let value = value.map_err(|_| {
            UpgradeError::Refused(format!("{} of rank {rank} is no number", permission.name))
        })?;
        values.push((value, &permission.name));
    }
    conn.exec_batch(
        format!("UPDATE `permission_definitions` SET `rank_{rank}` = ? WHERE `permission_key` = ?"),
        values,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_permission_is_told_from_whatever_else_is_there() {
        for (kind, is_one) in [
            ("enum('0','1','2')", true),
            ("INT(11) unsigned", true),
            ("tinyint", true),
            ("bigint(20) unsigned zerofill", true),
            ("varchar(255)", false),
            ("timestamp", false),
            ("point", false),
        ] {
            assert_eq!(FLAG.is_match(kind), is_one, "{kind}");
        }
        assert!(is_plain("acc_x2") && !is_plain("2x") && !is_plain("a`b"));
    }

    #[test]
    fn one_nobody_has_said_anything_of_is_described() {
        for (name, most, remark) in [
            (
                "cmd_room_kick",
                2,
                "Controls access to the :room kick command. Values: 0 = disabled, 1 = allowed, 2 = allowed with \
                 room-owner rights.",
            ),
            (
                "acc_see",
                1,
                "Controls the see capability for this rank. Values: 0 = disabled, 1 = enabled.",
            ),
            (
                "odd",
                1,
                "Legacy permission value migrated from the Arcturus permissions table.",
            ),
        ] {
            assert_eq!(remark_on(name, most), remark);
        }
    }
}
