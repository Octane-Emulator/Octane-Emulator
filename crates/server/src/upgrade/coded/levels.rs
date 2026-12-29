//! How bad what a box writes into the log is, in the numbers of the official client.
//!
//! Before, 0 was for whoever looks for faults, and 1 to 3 were from a remark up to a fault. Now a remark is 0, and what was 0
//! is 3. A box keeps what it was set to. Only the digits are changed, so the rest of its text stays as it is.

use std::sync::LazyLock;

use mysql::Conn;
use mysql::prelude::Queryable;
use regex::Regex;
use serde_json::Value;

use crate::upgrade::UpgradeError;

/// Wherever a box can be.
const TABLES: [&str; 3] = ["items", "room_templates_items", "wired_chest_items"];

#[expect(clippy::expect_used, reason = "it is used by the tests")]
static LEVEL: LazyLock<Regex> = LazyLock::new(|| {
    let pattern = r#"(?:[{,]\s*)"logLevel"\s*:\s*(-?[0-9]+)"#;
    Regex::new(pattern).expect("a pattern")
});

pub(super) fn renumber(conn: &mut Conn) -> Result<(), UpgradeError> {
    conn.query_drop("START TRANSACTION")?;
    for table in TABLES {
        let is_there: Option<i32> = conn.exec_first(
            "SELECT 1 FROM information_schema.tables WHERE table_schema = DATABASE() AND table_name = ? LIMIT 1",
            (table,),
        )?;
        if is_there.is_none() {
            continue;
        }
        let boxes: Vec<(i32, String)> = conn.query(format!(
            "SELECT t.id, t.wired_data FROM {table} t JOIN items_base b ON b.id = t.item_id \
             WHERE b.interaction_type IN ('wf_act_log', 'wf_act_neg_log') AND t.wired_data LIKE '{{%'"
        ))?;
        for (id, before) in boxes {
            if let Some(now) = renumbered(&before) {
                conn.exec_drop(
                    format!("UPDATE {table} SET wired_data = ? WHERE id = ? AND wired_data = ?"),
                    (now, id, before),
                )?;
            }
        }
    }
    conn.query_drop("COMMIT")?;
    Ok(())
}

/// How a box is written down now, if that is another way than before.
fn renumbered(text: &str) -> Option<String> {
    let Value::Object(said) = serde_json::from_str(text).ok()? else {
        return None;
    };
    let level = said.get("logLevel")?.as_i64()?;
    let level = match level {
        0 => "3",
        2 => "1",
        3 => "2",
        _ => "0",
    };
    let digits = LEVEL.captures(text)?.get(1)?;
    let (before, after) = (text.get(..digits.start())?, text.get(digits.end()..)?);
    let now = format!("{before}{level}{after}");
    (now != text).then_some(now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_number_is_changed() {
        for (before, now) in [
            (
                r#"{"message":"a","logLevel":0}"#,
                Some(r#"{"message":"a","logLevel":3}"#),
            ),
            (
                r#"{"logLevel": 1 ,"x":2}"#,
                Some(r#"{"logLevel": 0 ,"x":2}"#),
            ),
            (r#"{"logLevel":2}"#, Some(r#"{"logLevel":1}"#)),
            (r#"{"logLevel":3}"#, Some(r#"{"logLevel":2}"#)),
            (r#"{"logLevel":-7}"#, Some(r#"{"logLevel":0}"#)),
            (
                r#"{"message":"{\"logLevel\":0","logLevel":3}"#,
                Some(r#"{"message":"{\"logLevel\":0","logLevel":2}"#),
            ),
            (r#"{"logLevel":"2"}"#, None),
            (r#"{"message":"a"}"#, None),
            ("{broken", None),
            ("1\t2", None),
        ] {
            assert_eq!(renumbered(before).as_deref(), now, "{before}");
        }
    }
}
