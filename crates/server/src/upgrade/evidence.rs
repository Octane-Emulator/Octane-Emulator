//! What can be seen of a migration in a database that it was run on.
//!
//! One that makes tables or columns leaves them behind. Where they are, it has been run, whatever the history says of it, and
//! to run it again would fail. What a later one takes away or renames says nothing. The rest leave nothing one could look for.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use octane_persistence::Version;
use regex::Regex;

use super::old_ranks::OLD;
use super::schema::Schema;
use super::scripts::Script;

/// What comes after `ADD` or `DROP` and is no column.
const NO_COLUMN: [&str; 11] = [
    "index",
    "key",
    "constraint",
    "foreign",
    "unique",
    "primary",
    "fulltext",
    "spatial",
    "partition",
    "check",
    "columns",
];

/// The patterns the emulator reads its files by.
struct Patterns {
    remarks: Regex,
    lines: Regex,
    creates: Regex,
    alters: Regex,
    adds: Regex,
    drops: Regex,
    drops_table: Regex,
    renames: Regex,
}

#[expect(clippy::expect_used, reason = "each of them is used by the tests")]
static PATTERNS: LazyLock<Patterns> = LazyLock::new(|| {
    let read = |pattern: &str| Regex::new(pattern).expect("a pattern");
    Patterns {
        remarks: read(r"(?s)/\*.*?\*/"),
        lines: read(r"(?:--|#)[^\n]*"),
        creates: read(r"(?i)\bcreate\s+table\s+(?:if\s+not\s+exists\s+)?`?([a-z0-9_]+)`?"),
        alters: read(r"(?i)\balter\s+table\s+`?([a-z0-9_]+)`?([^;]*)"),
        adds: read(r"(?i)\badd\s+(?:column\s+)?(?:if\s+not\s+exists\s+)?`?([a-z0-9_]+)`?"),
        drops: read(r"(?i)\bdrop\s+(?:column\s+)?(?:if\s+exists\s+)?`?([a-z0-9_]+)`?"),
        drops_table: read(r"(?i)\bdrop\s+table\s+(?:if\s+exists\s+)?`?([a-z0-9_]+)`?"),
        renames: read(r"(?i)\brename\s+table\s+`?([a-z0-9_]+)`?"),
    }
});

type Column = (String, String);

/// What a migration makes and takes away, all in small letters.
#[derive(Debug, Clone, Default)]
struct Traces {
    tables: BTreeSet<String>,
    columns: BTreeSet<Column>,
    dropped_tables: BTreeSet<String>,
    dropped_columns: BTreeSet<Column>,
    /// Its text without the remarks.
    body: String,
}

/// How much of what a migration makes is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Presence {
    /// All of it.
    Whole,
    /// Some of it, or none.
    Lacking,
    /// It makes nothing that could be.
    Unknown,
}

/// What is done with a database that has no history, or one that says too little.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Findings {
    /// The last one up to which everything is there that any of them makes. `None` when the first is not there.
    pub(super) through: Option<Version>,
    /// Those after that which have been run as well, by what is there.
    pub(super) done: Vec<Version>,
    /// Those between them that are run again, as something of theirs is gone, or fills a table that is.
    pub(super) again: Vec<Version>,
}

fn names<'a>(pattern: &'a Regex, text: &'a str) -> impl Iterator<Item = String> + use<'a> {
    let found = pattern.captures_iter(text);
    found.filter_map(|found| Some(found.get(1)?.as_str().to_ascii_lowercase()))
}

impl Traces {
    fn of(text: &str) -> Self {
        let patterns = &*PATTERNS;
        let text = patterns.remarks.replace_all(text, " ");
        let text = patterns.lines.replace_all(&text, " ");
        let in_columns = |what: &Regex| {
            let mut columns = BTreeSet::new();
            for altered in patterns.alters.captures_iter(&text) {
                let [Some(table), Some(how)] = [1, 2].map(|part| altered.get(part)) else {
                    continue;
                };
                let table = table.as_str().to_ascii_lowercase();
                let named = names(what, how.as_str());
                let named = named.filter(|name| !NO_COLUMN.contains(&name.as_str()));
                columns.extend(named.map(|name| (table.clone(), name)));
            }
            columns
        };
        let dropped_columns = in_columns(&patterns.drops);
        let dropped_tables: BTreeSet<String> = names(&patterns.drops_table, &text)
            .chain(names(&patterns.renames, &text))
            .collect();
        let mut columns = in_columns(&patterns.adds);
        columns.retain(|column| !dropped_columns.contains(column));
        let tables = names(&patterns.creates, &text);
        Self {
            tables: tables.filter(|it| !dropped_tables.contains(it)).collect(),
            columns,
            dropped_tables,
            dropped_columns,
            body: text.to_lowercase(),
        }
    }

    fn presence(&self, schema: &Schema) -> Presence {
        if self.tables.is_empty() && self.columns.is_empty() {
            return Presence::Unknown;
        }
        let has_tables = self.tables.iter().all(|table| schema.has_table(table));
        let mut columns = self.columns.iter();
        if has_tables && columns.all(|(table, column)| schema.has_column(table, column)) {
            Presence::Whole
        } else {
            Presence::Lacking
        }
    }

    /// The tables it makes, or makes columns in, that are not there or not whole.
    fn lacking<'a>(&'a self, schema: &Schema) -> impl Iterator<Item = &'a str> {
        let tables = self.tables.iter().filter(|table| !schema.has_table(table));
        let columns = self.columns.iter();
        let columns = columns.filter(|(table, column)| !schema.has_column(table, column));
        let tables = tables.chain(columns.map(|(table, _)| table));
        tables.map(String::as_str)
    }

    /// Whether it says anything about a table.
    fn mentions(&self, table: &str) -> bool {
        let is_part = |sign: char| sign.is_ascii_alphanumeric() || matches!(sign, '_' | '$');
        let mut found = self.body.match_indices(table);
        found.any(|(at, _)| {
            let before = self.body.get(..at).and_then(|it| it.chars().next_back());
            let after = self.body.get(at + table.len()..);
            let after = after.and_then(|it| it.chars().next());
            !before.is_some_and(is_part) && !after.is_some_and(is_part)
        })
    }
}

/// What each of them leaves behind for good, the oldest first.
fn traces(scripts: &[Script], is_old_gone: bool) -> Vec<(Version, Traces)> {
    let mut all: Vec<_> = scripts
        .iter()
        .map(|script| (script.version, Traces::of(script.text())))
        .collect();
    let (mut tables, mut columns) = (BTreeSet::new(), BTreeSet::new());
    // What any of them takes away after another has made it is no sign of that one, wherever it is made.
    let (mut dropped, mut dropped_columns) = (BTreeSet::new(), BTreeSet::new());
    // This one the hotel takes away itself.
    dropped.extend(is_old_gone.then(|| OLD.to_owned()));
    for (_, one) in all.iter().rev() {
        let gone = one.tables.iter().filter(|table| dropped.contains(*table));
        tables.extend(gone.cloned());
        let is_gone = |it: &&Column| dropped.contains(&it.0) || dropped_columns.contains(*it);
        columns.extend(one.columns.iter().filter(is_gone).cloned());
        dropped.extend(one.dropped_tables.iter().cloned());
        dropped_columns.extend(one.dropped_columns.iter().cloned());
    }
    for (_, one) in &mut all {
        one.tables.retain(|table| !tables.contains(table));
        one.columns
            .retain(|column| !columns.contains(column) && !tables.contains(&column.0));
    }
    all
}

/// What is seen in a database of those that `is_asked` picks out of all there are.
pub(super) fn look(
    scripts: &[Script],
    is_asked: impl Fn(Version) -> bool,
    schema: &Schema,
) -> Findings {
    let traces = traces(scripts, !schema.has_table(OLD));
    let asked: Vec<_> = traces
        .iter()
        .filter(|(version, _)| is_asked(*version))
        .map(|(version, one)| (*version, one, one.presence(schema)))
        .collect();
    let mut through = None;
    for (version, _, presence) in &asked {
        match presence {
            Presence::Whole => through = Some(*version),
            Presence::Lacking => break,
            Presence::Unknown => {}
        }
    }
    let last = asked.iter().rev();
    let last = last.clone().find(|(.., it)| *it == Presence::Whole);
    // A hotel that has none of the first was never one of Polaris, and what is there of the others is something else.
    let (Some(from), Some(&(last, ..))) = (through, last) else {
        return Findings::default();
    };
    let between = asked
        .iter()
        .filter(|(version, ..)| *version > from && *version <= last);
    let between: Vec<_> = between.collect();
    let lacking = between
        .iter()
        .filter(|(.., presence)| *presence == Presence::Lacking);
    let restored: BTreeSet<&str> = lacking
        .flat_map(|(_, one, _)| one.lacking(schema))
        .collect();
    let (again, done): (Vec<_>, Vec<_>) = between.into_iter().partition(|(_, one, presence)| {
        let fills = || restored.iter().any(|table| one.mentions(table));
        *presence == Presence::Lacking || (*presence == Presence::Unknown && fills())
    });
    let versions = |of: Vec<&(Version, &Traces, Presence)>| {
        let versions = of.into_iter().map(|(version, ..)| *version);
        versions.collect()
    };
    Findings {
        through,
        done: versions(done),
        again: versions(again),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use sha2::{Digest, Sha256};

    use super::*;
    use crate::upgrade::scripts;

    fn pairs(of: &BTreeSet<Column>) -> Vec<(&str, &str)> {
        let of = of.iter();
        of.map(|(table, column)| (table.as_str(), column.as_str()))
            .collect()
    }

    /// The emulator's own tests of the same.
    #[test]
    fn what_a_text_makes_is_read_out_of_it() {
        let made = Traces::of(
            "-- CREATE TABLE commented (id INT);
             /* CREATE TABLE also_commented (id INT); */
             CREATE TABLE plain (id INT NOT NULL PRIMARY KEY);
             CREATE TABLE IF NOT EXISTS `guarded` (id INT);
             ALTER TABLE users ADD COLUMN IF NOT EXISTS `auth` TIMESTAMP NULL;
             ALTER TABLE `rooms` ADD `first` INT, ADD COLUMN second INT, ADD INDEX i (first), ADD KEY (second),
                 ADD UNIQUE KEY u (second), ADD CONSTRAINT f FOREIGN KEY (first) REFERENCES plain (id);
             SET @ddl = IF(@x = 0, 'ALTER TABLE `offers` ADD COLUMN `icon` INT', 'SELECT 1');",
        );
        assert_eq!(made.tables.iter().collect::<Vec<_>>(), ["guarded", "plain"]);
        assert_eq!(
            pairs(&made.columns),
            [
                ("offers", "icon"),
                ("rooms", "first"),
                ("rooms", "second"),
                ("users", "auth")
            ]
        );
        let scratch = Traces::of(
            "CREATE TABLE scratch (id INT); DROP TABLE scratch; ALTER TABLE target ADD COLUMN tmp INT;
             ALTER TABLE target DROP COLUMN tmp; ALTER TABLE target DROP INDEX i; ALTER TABLE target DROP PRIMARY KEY;",
        );
        assert_eq!((scratch.tables.len(), scratch.columns.len()), (0, 0));
        assert_eq!(pairs(&scratch.dropped_columns), [("target", "tmp")]);
        assert!(Traces::of("INSERT INTO a VALUES (1)").mentions("a"));
        assert!(!Traces::of("INSERT INTO ab, _a, a$ VALUES (1)").mentions("a"));
    }

    /// What the emulator finds in each of its own up to the last of 2026, a line each, comes to this.
    const THEIRS: &str = "e8d9a8053615698cd57ab60c20207ea3203c2c5498c71042e22188f48b8fe491";

    #[test]
    fn the_traces_of_all_of_them_are_those_the_emulator_finds() {
        let all = scripts::all();
        let newest = Version::parse("20261229110000").unwrap();
        let all: Vec<_> = all.into_iter().filter(|it| it.version <= newest).collect();
        let words = |of: &BTreeSet<Column>| {
            let of = of.iter().map(|(table, column)| format!("{table}.{column}"));
            of.collect::<BTreeSet<_>>()
        };
        let list = |of: &BTreeSet<String>| of.iter().cloned().collect::<Vec<_>>().join(",");
        let ours = all
            .iter()
            .zip(traces(&all, false))
            .map(|(script, (_, one))| {
                [
                    script.version.to_string(),
                    script.description.clone(),
                    list(&one.tables),
                    list(&words(&one.columns)),
                    list(&one.dropped_tables),
                    list(&words(&one.dropped_columns)),
                ]
                .join("\t")
            });
        let ours = ours.collect::<Vec<_>>().join("\n");
        assert_eq!(format!("{:x}", Sha256::digest(&ours)), THEIRS, "{ours}");
    }
}
