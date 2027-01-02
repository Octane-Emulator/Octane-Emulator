//! Whether what is in the database goes together: rows that belong to nobody, and rows that are there twice.
//!
//! The database only sees to some of that by itself. The emulator has a list of what else has to hold, and goes through it
//! each time the hotel opens. Nothing is ever changed: whoever keeps the hotel is told, and finds all of it in a file.

use std::collections::HashSet;
use std::fmt;
use std::path::Path;
use std::time::{Duration, Instant};

use mysql::prelude::Queryable;
use mysql::{Conn, Row, Value};
use octane_persistence::{Database, DatabaseConfig};
use serde::{Deserialize, Serialize};

use super::UpgradeError;

/// What has to hold, as the emulator has it.
const CONTRACT: &str = include_str!("../../../../database/emulator/integrity.json");
/// Where all that was found is written.
pub const REPORT: &str = "logging/database-integrity-audit.json";

/// How many examples are said of each.
const SHOWN: usize = 3;
/// The longest value and the longest complaint that are said in full.
const LONGEST_VALUE: usize = 160;
const LONGEST_ERROR: usize = 300;

/// Rows that the emulator's list takes for wrong and that the hotel itself makes, each with what is asked besides so that
/// they are left out. `c` is the table that is looked through.
const AS_IT_SHOULD: [(&str, &str); 5] = [
    // What is for sale belongs to nobody until it is sold or taken back. Nobody else has anything of his.
    (
        "items.owner",
        "NOT (c.`user_id` = -1 AND EXISTS (SELECT 1 FROM `marketplace_items` m \
         WHERE m.`item_id` = c.`id` AND m.`state` <> 2))",
    ),
    // A disc in a jukebox is in no room.
    (
        "items.room",
        "NOT (c.`room_id` = -1 AND EXISTS (SELECT 1 FROM `trax_playlist` t WHERE t.`item_id` = c.`id`))",
    ),
    // What is sold stays written down. It may be used up since, or sold again, and who sold it may be gone.
    ("marketplace.item", SOLD),
    ("marketplace.user", SOLD),
    ("duplicates.marketplace-item", SOLD),
];
const SOLD: &str = "c.`state` <> 2";

/// The keys the database sees to itself.
const KEYS: &str = "SELECT TABLE_NAME, CONSTRAINT_NAME, COLUMN_NAME, REFERENCED_TABLE_NAME, REFERENCED_COLUMN_NAME \
     FROM information_schema.KEY_COLUMN_USAGE \
     WHERE TABLE_SCHEMA = DATABASE() AND REFERENCED_TABLE_NAME IS NOT NULL \
     ORDER BY TABLE_NAME, CONSTRAINT_NAME, ORDINAL_POSITION";

/// What comes of something that does not hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Strictness {
    /// Nobody looks.
    Off,
    /// It is said.
    #[default]
    Warn,
    /// The hotel does not open.
    Strict,
}

impl Strictness {
    /// By what it is called in the settings.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Some(match name.trim().to_lowercase().as_str() {
            "off" => Self::Off,
            "warn" => Self::Warn,
            "strict" => Self::Strict,
            _ => return None,
        })
    }
}

/// How the database is looked through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Audit {
    /// What comes of it.
    pub strictness: Strictness,
    /// How many examples are kept of each thing that is found.
    pub samples: usize,
    /// How many seconds one question may take.
    pub patience: u64,
    /// How long all of it may take.
    pub whole: Duration,
}

impl Default for Audit {
    fn default() -> Self {
        Self {
            strictness: Strictness::default(),
            samples: 5,
            patience: 30,
            whole: Duration::from_secs(120),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Contract {
    schema_version: i32,
    logical_relations: Vec<Relation>,
    duplicate_keys: Vec<Alone>,
}

/// Rows of one table that each belong to one of another.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Relation {
    id: String,
    child_table: String,
    child_columns: Vec<String>,
    parent_table: String,
    parent_columns: Vec<String>,
    /// Those in which 0 says that it belongs to none.
    ignore_zero_columns: Vec<String>,
    description: String,
    #[serde(skip)]
    is_declared: bool,
}

/// Columns of which no two rows have the same.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct Alone {
    id: String,
    table: String,
    columns: Vec<String>,
    description: String,
}

/// A row that is wrong, or several with the same in them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Sample {
    #[serde(serialize_with = "as_a_map")]
    values: Vec<(String, String)>,
    occurrences: u64,
}

fn as_a_map<S: serde::Serializer>(
    values: &[(String, String)],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_map(values.iter().map(|(name, value)| (name, value)))
}

/// Something that does not hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Finding {
    check: String,
    r#type: &'static str,
    source: &'static str,
    affected_rows: u64,
    groups: u64,
    description: String,
    samples: Vec<Sample>,
}

/// Something that could not be looked at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Fault {
    check: String,
    error: String,
}

/// All that was found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    generated_at: String,
    contract_version: i32,
    duration_ms: u128,
    affected_rows: u64,
    findings: Vec<Finding>,
    errors: Vec<Fault>,
    #[serde(skip)]
    relations: usize,
    #[serde(skip)]
    alone: usize,
}

impl Report {
    /// Whether everything was looked at and holds.
    #[must_use]
    pub const fn is_clean(&self) -> bool {
        self.findings.is_empty() && self.errors.is_empty()
    }

    /// What was found, one line for each, as it is said.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        let count = self.findings.len();
        let numbered = self.findings.iter().zip(1_usize..);
        let found = numbered.map(|(finding, number)| format!("[{number}/{count}] {finding}"));
        let failed = self.errors.iter();
        let failed = failed.map(|fault| format!("audit error {}: {}", fault.check, fault.error));
        found.chain(failed).collect()
    }

    /// What there is to say to whoever wanted it to hold.
    fn verdict(&self) -> UpgradeError {
        UpgradeError::Untidy {
            findings: self.findings.len(),
            errors: self.errors.len(),
            rows: self.affected_rows,
        }
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} ({}): {} rows - {}",
            self.check,
            self.r#type.to_lowercase(),
            self.affected_rows,
            self.description
        )?;
        let mut different: Vec<(String, u64)> = Vec::new();
        for sample in &self.samples {
            let values = sample.values.iter();
            let values = values.map(|(name, value)| format!("{}={}", flat(name), flat(value)));
            let values = values.collect::<Vec<_>>().join(" ");
            match different.iter_mut().find(|(known, _)| *known == values) {
                Some((_, times)) => *times = sample.occurrences.max(*times),
                None => different.push((values, sample.occurrences)),
            }
        }
        for (index, (values, times)) in different.iter().enumerate() {
            if index == SHOWN {
                return f.write_str("; ...");
            }
            f.write_str(if index == 0 { "; e.g. " } else { "; " })?;
            f.write_str(values)?;
            if *times > 1 {
                write!(f, " x{times}")?;
            }
        }
        Ok(())
    }
}

/// On one line, so that nothing somebody has written looks like a line of the hotel's own.
fn flat(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('\r', "\\r")
        .replace('\n', "\\n")
}

fn cut(text: String, longest: usize) -> String {
    if text.chars().count() <= longest {
        return text;
    }
    let kept = text.chars().take(longest.saturating_sub(3));
    kept.chain("...".chars()).collect()
}

fn fault(check: &str, error: &mysql::Error) -> Fault {
    let said = match error {
        mysql::Error::MySqlError(error) => {
            format!(
                "SQL state={} code={}: {}",
                error.state, error.code, error.message
            )
        }
        error => error.to_string(),
    };
    let said = said.replace(['\r', '\n'], " ").trim().to_owned();
    Fault {
        check: check.to_owned(),
        error: cut(said, LONGEST_ERROR),
    }
}

fn quoted(name: &str) -> String {
    format!("`{}`", name.replace('`', "``"))
}

/// Each of them written so, with something between.
fn listed(columns: &[String], write: impl Fn(&str) -> String, between: &str) -> String {
    let columns = columns.iter().map(|column| write(column));
    columns.collect::<Vec<_>>().join(between)
}

/// What is asked besides of one of the list, if anything.
fn besides(id: &str) -> Option<&'static str> {
    let mut known = AS_IT_SHOULD.iter();
    known.find(|(check, _)| *check == id).map(|(_, it)| *it)
}

impl Relation {
    /// The rows that belong to nobody.
    fn rows(&self) -> String {
        let pairs = self.child_columns.iter().zip(&self.parent_columns);
        let same =
            pairs.map(|(child, parent)| format!("c.{} = p.{}", quoted(child), quoted(parent)));
        let there = self.child_columns.iter();
        let there = there.map(|column| format!("c.{} IS NOT NULL", quoted(column)));
        let owned = self.ignore_zero_columns.iter();
        let owned = owned.map(|column| format!("c.{} <> 0", quoted(column)));
        let gone = self.parent_columns.iter().take(1);
        let gone = gone.map(|column| format!("p.{} IS NULL", quoted(column)));
        format!(
            "FROM {} c LEFT JOIN {} p ON {} WHERE {}",
            quoted(&self.child_table),
            quoted(&self.parent_table),
            same.collect::<Vec<_>>().join(" AND "),
            there
                .chain(owned)
                .chain(gone)
                .chain(besides(&self.id).map(str::to_owned))
                .collect::<Vec<_>>()
                .join(" AND ")
        )
    }

    fn find(&self, asker: &mut Asker<'_>) -> Result<Option<Finding>, mysql::Error> {
        let rows = self.rows();
        let count = asker.ask(&format!("SELECT COUNT(*) {rows}"))?;
        let count: u64 = count.into_iter().next().map_or(0, mysql::from_row);
        if count == 0 {
            return Ok(None);
        }
        let samples = if asker.audit.samples == 0 {
            Vec::new()
        } else {
            let columns = listed(&self.child_columns, |it| format!("c.{}", quoted(it)), ", ");
            let most = asker.audit.samples;
            let rows = asker.ask(&format!(
                "SELECT {columns} {rows} ORDER BY {columns} LIMIT {most}"
            ))?;
            let sample = |row| sample(&self.child_columns, row, 1);
            rows.into_iter().map(sample).collect()
        };
        Ok(Some(Finding {
            check: self.id.clone(),
            r#type: "ORPHAN",
            source: if self.is_declared {
                "DECLARED_FOREIGN_KEY"
            } else {
                "LOGICAL_CONTRACT"
            },
            affected_rows: count,
            groups: count,
            description: self.description.clone(),
            samples,
        }))
    }
}

impl Alone {
    /// The rows of which no two may be the same.
    fn rows(&self) -> String {
        let besides = besides(&self.id).map(|it| format!(" WHERE {it}"));
        format!("{} c{}", quoted(&self.table), besides.unwrap_or_default())
    }

    fn find(&self, asker: &mut Asker<'_>) -> Result<Option<Finding>, mysql::Error> {
        let (table, columns) = (self.rows(), listed(&self.columns, quoted, ", "));
        let count = asker.ask(&format!(
            "SELECT COUNT(*) AS duplicate_groups, COALESCE(SUM(group_size - 1), 0) AS affected_rows FROM (\
             SELECT COUNT(*) AS group_size FROM {table} GROUP BY {columns} HAVING COUNT(*) > 1) duplicate_sets"
        ))?;
        let (groups, rows): (u64, u64) = count.into_iter().next().map_or((0, 0), mysql::from_row);
        if rows == 0 {
            return Ok(None);
        }
        let samples = if asker.audit.samples == 0 {
            Vec::new()
        } else {
            let most = asker.audit.samples;
            let rows = asker.ask(&format!(
                "SELECT {columns}, COUNT(*) AS duplicate_count FROM {table} GROUP BY {columns} \
                 HAVING COUNT(*) > 1 ORDER BY duplicate_count DESC, {columns} LIMIT {most}"
            ))?;
            let sample = |row: Row| {
                let times = row.get("duplicate_count").unwrap_or(1);
                sample(&self.columns, row, times)
            };
            rows.into_iter().map(sample).collect()
        };
        Ok(Some(Finding {
            check: self.id.clone(),
            r#type: "DUPLICATE",
            source: "LOGICAL_CONTRACT",
            affected_rows: rows,
            groups,
            description: self.description.clone(),
            samples,
        }))
    }
}

fn sample(columns: &[String], row: Row, occurrences: u64) -> Sample {
    let shown = |value: Value| match value {
        Value::NULL => "<null>".to_owned(),
        Value::Bytes(bytes) => cut(String::from_utf8_lossy(&bytes).into_owned(), LONGEST_VALUE),
        value => value.as_sql(true).trim_matches('\'').to_owned(),
    };
    let values = columns.iter().cloned();
    let values = values.zip(row.unwrap().into_iter().map(shown));
    Sample {
        values: values.collect(),
        occurrences,
    }
}

struct Asker<'a> {
    conn: &'a mut Conn,
    audit: &'a Audit,
}

impl Asker<'_> {
    /// None of it has anything in it that anybody but the emulator or the database has written.
    fn ask(&mut self, question: &str) -> Result<Vec<Row>, mysql::Error> {
        let patience = self.audit.patience;
        self.conn.query(format!(
            "SET STATEMENT max_statement_time={patience} FOR {question}"
        ))
    }

    /// What the database sees to by itself, which it has not if it was told not to while something was brought in.
    fn declared(&mut self) -> Result<Vec<Relation>, mysql::Error> {
        let mut relations: Vec<Relation> = Vec::new();
        for row in self.ask(KEYS)? {
            let (table, key, column, parent, parent_column): (
                String,
                String,
                String,
                String,
                String,
            ) = mysql::from_row(row);
            let id = format!("fk.{}.{}", plain(&table), plain(&key));
            match relations.last_mut() {
                Some(last) if last.id == id && last.child_table == table => {
                    last.child_columns.push(column);
                    last.parent_columns.push(parent_column);
                }
                _ => relations.push(Relation {
                    id,
                    child_table: table,
                    child_columns: vec![column],
                    parent_table: parent,
                    parent_columns: vec![parent_column],
                    ignore_zero_columns: Vec::new(),
                    description: String::new(),
                    is_declared: true,
                }),
            }
        }
        for relation in &mut relations {
            relation.description = format!(
                "Declared foreign key {}({}) -> {}({})",
                relation.child_table,
                relation.child_columns.join(","),
                relation.parent_table,
                relation.parent_columns.join(",")
            );
        }
        Ok(relations)
    }
}

fn plain(name: &str) -> String {
    let is_plain = |sign: char| sign.is_ascii_alphanumeric() || matches!(sign, '_' | '-');
    name.chars()
        .map(|sign| if is_plain(sign) { sign } else { '_' })
        .collect()
}

/// Looks through the database, whatever it has. Nothing in it is changed.
///
/// # Errors
///
/// [`UpgradeError`] when it cannot be reached.
pub fn look_through(access: &DatabaseConfig, audit: &Audit) -> Result<Report, UpgradeError> {
    let contract: Contract = serde_json::from_str(CONTRACT)
        .map_err(|error| UpgradeError::Contract(vec![error.to_string()]))?;
    let mut conn = Database::migration_conn(access)?;
    let begun = Instant::now();
    let mut asker = Asker {
        conn: &mut conn,
        audit,
    };
    let (mut findings, mut errors) = (Vec::new(), Vec::new());

    let mut relations = contract.logical_relations;
    match asker.declared() {
        Ok(declared) => {
            let said = |it: &Relation| {
                let columns = (it.child_columns.clone(), it.parent_columns.clone());
                (it.child_table.clone(), it.parent_table.clone(), columns)
            };
            let mut known: HashSet<_> = relations.iter().map(said).collect();
            relations.extend(declared.into_iter().filter(|it| known.insert(said(it))));
        }
        Err(error) => errors.push(fault("foreign-key-discovery", &error)),
    }

    let mut is_late = false;
    let mut note = |id: &str, found: Result<Option<Finding>, mysql::Error>| match found {
        Ok(found) => findings.extend(found),
        Err(error) => errors.push(fault(id, &error)),
    };
    for relation in &relations {
        is_late = is_late || begun.elapsed() > audit.whole;
        if !is_late {
            note(&relation.id, relation.find(&mut asker));
        }
    }
    for alone in &contract.duplicate_keys {
        is_late = is_late || begun.elapsed() > audit.whole;
        if !is_late {
            note(&alone.id, alone.find(&mut asker));
        }
    }
    if is_late {
        errors.push(Fault {
            check: "audit-deadline".to_owned(),
            error: "The global audit duration limit was reached before every check completed"
                .to_owned(),
        });
    }
    Ok(Report {
        generated_at: jiff::Timestamp::now().to_string(),
        contract_version: contract.schema_version,
        duration_ms: begun.elapsed().as_millis(),
        affected_rows: findings.iter().fold(0, |sum: u64, it: &Finding| {
            sum.saturating_add(it.affected_rows)
        }),
        findings,
        errors,
        relations: relations.len(),
        alone: contract.duplicate_keys.len(),
    })
}

/// Looks through the database and says what it finds, with all of it in a file in this folder.
///
/// # Errors
///
/// [`UpgradeError`] when something does not hold, or could not be looked at, and that is not to be put up with.
pub fn audit(access: &DatabaseConfig, audit: &Audit, folder: &Path) -> Result<(), UpgradeError> {
    if audit.strictness == Strictness::Off {
        tracing::warn!("nobody looks whether what is in the database goes together");
        return Ok(());
    }
    let is_strict = audit.strictness == Strictness::Strict;
    let report = match look_through(access, audit) {
        Err(error) if !is_strict => {
            tracing::warn!(%error, "it could not be looked whether what is in the database goes together");
            return Ok(());
        }
        report => report?,
    };
    let file = folder.join(REPORT);
    if report.is_clean() {
        // One of an earlier time would only mislead. It is mostly not there.
        if let Err(error) = std::fs::remove_file(&file) {
            tracing::debug!(%error, "there is no earlier report to throw away");
        }
        let (relations, alone, ms) = (report.relations, report.alone, report.duration_ms);
        tracing::info!(
            relations,
            alone,
            ms,
            "what is in the database goes together"
        );
        return Ok(());
    }
    let written = write(&report, &file);
    if let Err(error) = &written {
        tracing::warn!(%error, file = %file.display(), "what was found could not be written down");
    }
    tracing::warn!(
        findings = report.findings.len(),
        errors = report.errors.len(),
        rows = report.affected_rows,
        ms = report.duration_ms,
        report = written.is_ok().then(|| file.display().to_string()),
        "not all that is in the database goes together"
    );
    for line in report.lines() {
        tracing::warn!("  {line}");
    }
    if is_strict {
        return Err(report.verdict());
    }
    Ok(())
}

fn write(report: &Report, file: &Path) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut text = serde_json::to_string(report)?;
    text.push('\n');
    std::fs::write(file, text)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn sample(values: &[(&str, &str)], occurrences: u64) -> Sample {
        let own = |&(name, value): &(&str, &str)| (name.to_owned(), value.to_owned());
        Sample {
            values: values.iter().map(own).collect(),
            occurrences,
        }
    }

    #[test]
    fn a_question_is_put_as_the_emulator_puts_it() {
        let contract: Contract = serde_json::from_str(CONTRACT).unwrap();
        assert_eq!(contract.schema_version, 1);
        let relations = &contract.logical_relations;
        assert_eq!((relations.len(), contract.duplicate_keys.len()), (47, 14));
        let two = relations.iter().find(|it| it.child_columns.len() == 2);
        assert_eq!(
            two.unwrap().rows(),
            "FROM `messenger_friendships` c LEFT JOIN `messenger_categories` p \
             ON c.`category` = p.`id` AND c.`user_one_id` = p.`user_id` \
             WHERE c.`category` IS NOT NULL AND c.`user_one_id` IS NOT NULL AND c.`category` <> 0 AND p.`id` IS NULL"
        );
    }

    #[test]
    fn a_finding_takes_one_line_whatever_is_in_it() {
        let mut finding = Finding {
            check: "a.b".to_owned(),
            r#type: "DUPLICATE",
            source: "LOGICAL_CONTRACT",
            affected_rows: 9,
            groups: 4,
            description: "No two".to_owned(),
            samples: vec![
                sample(&[("id", "1"), ("name", "a\nb\\")], 3),
                sample(&[("id", "2"), ("name", "c")], 1),
                sample(&[("id", "2"), ("name", "c")], 2),
            ],
        };
        assert_eq!(
            finding.to_string(),
            "a.b (duplicate): 9 rows - No two; e.g. id=1 name=a\\nb\\\\ x3; id=2 name=c x2"
        );
        finding
            .samples
            .extend([sample(&[("id", "3")], 1), sample(&[("id", "4")], 1)]);
        assert!(finding.to_string().ends_with("; id=3; ..."));
        finding.samples.clear();
        assert_eq!(finding.to_string(), "a.b (duplicate): 9 rows - No two");
    }

    #[test]
    fn what_is_too_long_is_cut() {
        assert_eq!(cut("a".repeat(160), LONGEST_VALUE).len(), 160);
        let cut = cut("é".repeat(161), LONGEST_VALUE);
        assert_eq!(cut.chars().count(), 160);
        assert!(cut.ends_with("é..."));
    }

    #[test]
    fn a_strictness_goes_by_its_name() {
        for (name, right) in [
            (" WARN ", Some(Strictness::Warn)),
            ("off", Some(Strictness::Off)),
            ("Strict", Some(Strictness::Strict)),
            ("yes", None),
        ] {
            assert_eq!(Strictness::named(name), right, "{name}");
        }
    }
}
