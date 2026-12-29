//! What a database says has been done to it, in the table Flyway keeps for the emulator.
//!
//! It is written as Flyway writes it, so that the emulator can go on with a database this server has brought up to date, and
//! the other way round.

use mysql::prelude::Queryable;
use polaris_persistence::Version;

use super::UpgradeError;
use super::scripts::Script;

/// The table it is in.
pub(super) const TABLE: &str = "flyway_schema_history";

/// What the emulator says of a hotel that was there before the history was.
const TAKEN_OVER: &str = "Existing Arcturus/Polaris installation";

/// How a line is called that says from where on migrations are run.
const BASELINE: &str = "BASELINE";
/// How one is called that takes another back.
const DELETE: &str = "DELETE";

/// A line of it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Line {
    version: String,
    description: String,
    kind: String,
    checksum: Option<i32>,
    is_done: bool,
}

/// All of it that still holds.
#[derive(Debug, Clone, Default)]
pub(super) struct History(Vec<Line>);

type Row = (Option<String>, String, String, Option<i32>, Option<bool>);

impl History {
    pub(super) fn read(conn: &mut impl Queryable) -> Result<Self, UpgradeError> {
        let rows: Vec<Row> = conn.query(format!(
            "SELECT version, description, type, checksum, success FROM `{TABLE}` ORDER BY installed_rank"
        ))?;
        let mut lines: Vec<Line> = Vec::with_capacity(rows.len());
        for (version, description, kind, checksum, is_done) in rows {
            // Those without a version are none of the emulator's.
            let Some(version) = version else {
                continue;
            };
            if kind == DELETE {
                lines.retain(|line| line.version != version);
                continue;
            }
            lines.push(Line {
                version,
                description,
                kind,
                checksum,
                is_done: is_done.unwrap_or(false),
            });
        }
        Ok(Self(lines))
    }

    /// Whether it goes with the migrations there are: each of its lines is of one of them, and as that is now.
    pub(super) fn check(&self, scripts: &[Script]) -> Result<(), UpgradeError> {
        for line in self.0.iter().filter(|line| line.kind != BASELINE) {
            let version = || line.version.clone();
            if !line.is_done {
                return Err(UpgradeError::Unfinished(version()));
            }
            let script = scripts.iter().find(|script| line.is_of(script));
            let Some(script) = script else {
                return Err(UpgradeError::Missing(version()));
            };
            if line.checksum != script.checksum || line.description != script.description {
                return Err(UpgradeError::Changed(version()));
            }
        }
        Ok(())
    }

    /// Those that are still to be run. What is before the line that says from where on is not.
    pub(super) fn pending<'a>(&self, scripts: &'a [Script]) -> Vec<&'a Script> {
        let baseline = self.0.iter().filter(|line| line.kind == BASELINE);
        let baseline = baseline.filter_map(|line| Version::parse(&line.version).ok());
        let baseline = baseline.max();
        let is_after = |script: &&Script| baseline.is_none_or(|it| script.version > it);
        let is_new = |script: &&Script| !self.0.iter().any(|line| line.is_of(script));
        let scripts = scripts.iter().filter(is_after).filter(is_new);
        scripts.collect()
    }

    /// The last that has been run.
    pub(super) fn last(&self) -> Option<&str> {
        let done = self.0.iter().filter(|line| line.is_done);
        done.map(|line| line.version.as_str()).max()
    }
}

impl Line {
    fn is_of(&self, script: &Script) -> bool {
        self.kind != BASELINE && self.version == script.version.to_string()
    }
}

/// Makes the table, if it is not there.
pub(super) fn prepare(conn: &mut impl Queryable) -> Result<(), UpgradeError> {
    conn.query_drop(format!(
        "CREATE TABLE IF NOT EXISTS `{TABLE}` (\
             `installed_rank` INT NOT NULL, `version` VARCHAR(50), `description` VARCHAR(200) NOT NULL, \
             `type` VARCHAR(20) NOT NULL, `script` VARCHAR(1000) NOT NULL, `checksum` INT, \
             `installed_by` VARCHAR(100) NOT NULL, `installed_on` TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP, \
             `execution_time` INT NOT NULL, `success` BOOL NOT NULL, \
             CONSTRAINT `{TABLE}_pk` PRIMARY KEY (`installed_rank`), \
             INDEX `{TABLE}_s_idx` (`success`)) ENGINE=InnoDB"
    ))?;
    Ok(())
}

/// Says that a hotel is taken over as it is after a migration.
pub(super) fn take_over(conn: &mut impl Queryable, through: Version) -> Result<(), UpgradeError> {
    let version = through.to_string();
    let words = [&version, TAKEN_OVER, BASELINE, TAKEN_OVER];
    write(conn, words, None, 0, true)
}

/// Says what came of a migration, and how many milliseconds it took.
pub(super) fn note(
    conn: &mut impl Queryable,
    script: &Script,
    took: u128,
    is_done: bool,
) -> Result<(), UpgradeError> {
    let took = i32::try_from(took).unwrap_or(i32::MAX);
    let version = script.version.to_string();
    let words = [
        &version,
        script.description.as_str(),
        script.work.kind(),
        &script.name,
    ];
    write(conn, words, script.checksum, took, is_done)
}

fn write(
    conn: &mut impl Queryable,
    [version, description, kind, script]: [&str; 4],
    checksum: Option<i32>,
    took: i32,
    is_done: bool,
) -> Result<(), UpgradeError> {
    conn.exec_drop(
        format!(
            "INSERT INTO `{TABLE}` (installed_rank, version, description, type, script, checksum, installed_by, \
             execution_time, success) SELECT COALESCE(MAX(installed_rank), 0) + 1, ?, ?, ?, ?, ?, \
             SUBSTRING_INDEX(USER(), '@', 1), ?, ? FROM `{TABLE}`"
        ),
        (version, description, kind, script, checksum, took, is_done),
    )?;
    Ok(())
}

/// Has the history say of each migration what that is now, and forgets those that failed. Says how many lines it changed.
pub(super) fn mend(conn: &mut impl Queryable, scripts: &[Script]) -> Result<u64, UpgradeError> {
    let failed = conn.exec_iter(format!("DELETE FROM `{TABLE}` WHERE success = 0"), ())?;
    let mut changed = failed.affected_rows();
    drop(failed);
    for script in scripts {
        let line = conn.exec_iter(
            format!(
                "UPDATE `{TABLE}` SET description = ?, type = ?, checksum = ? WHERE version = ? AND type NOT IN (?, ?)"
            ),
            (
                &script.description,
                script.work.kind(),
                script.checksum,
                script.version.to_string(),
                BASELINE,
                DELETE,
            ),
        )?;
        changed = changed.saturating_add(line.affected_rows());
    }
    Ok(changed)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::upgrade::scripts;

    fn line(script: &Script) -> Line {
        Line {
            version: script.version.to_string(),
            description: script.description.clone(),
            kind: script.work.kind().to_owned(),
            checksum: script.checksum,
            is_done: true,
        }
    }

    #[test]
    fn what_is_not_in_it_is_still_to_be_run_even_if_it_is_older() {
        let all = scripts::all();
        let mut lines: Vec<Line> = all.iter().map(line).collect();
        lines.remove(7);
        assert_eq!(
            History(lines.clone()).pending(&all)[0].version,
            all[7].version
        );
        let mut baseline = line(&all[9]);
        baseline.kind = BASELINE.to_owned();
        assert_eq!(
            History(vec![baseline.clone()]).pending(&all).len(),
            all.len() - 10
        );
        assert!(History(vec![baseline]).check(&all).is_ok());
        assert_eq!(History::default().pending(&all).len(), all.len());
    }

    #[test]
    fn a_history_that_says_something_else_is_refused() {
        let all = scripts::all();
        let one = line(&all[0]);
        let check = |line| History(vec![line]).check(&all).unwrap_err();
        assert!(History(vec![one.clone()]).check(&all).is_ok());
        let failed = Line {
            is_done: false,
            ..one.clone()
        };
        assert!(matches!(check(failed), UpgradeError::Unfinished(_)));
        let changed = Line {
            checksum: Some(7),
            ..one.clone()
        };
        assert!(matches!(check(changed), UpgradeError::Changed(_)));
        let newer = Line {
            version: "20990101000000".to_owned(),
            ..one
        };
        assert!(matches!(check(newer), UpgradeError::Missing(_)));
    }
}
