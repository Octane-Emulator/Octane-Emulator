//! The migrations there are.

use std::fmt;

use flate2::Crc;
use mysql::Conn;
use polaris_persistence::Version;

use super::{UpgradeError, coded};

/// The emulator's own files, by their names.
const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/migrations.rs"));

/// The package of those that are no file there.
const PACKAGE: &str = "db.migration.";

/// What a migration does.
#[derive(Clone, Copy)]
pub(super) enum Work {
    /// Runs these statements.
    Sql(&'static str),
    /// Does something that no statement can.
    Code(fn(&mut Conn) -> Result<(), UpgradeError>),
}

impl fmt::Debug for Work {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.kind())
    }
}

impl Work {
    /// What the history calls it.
    pub(super) const fn kind(self) -> &'static str {
        match self {
            Self::Sql(_) => "SQL",
            Self::Code(_) => "JDBC",
        }
    }
}

/// One of them.
#[derive(Debug, Clone)]
pub(super) struct Script {
    pub(super) version: Version,
    /// What it says it does.
    pub(super) description: String,
    /// What the history calls it by.
    pub(super) name: String,
    /// What Flyway makes of its text. There is none for one that is no file.
    pub(super) checksum: Option<i32>,
    pub(super) work: Work,
}

impl Script {
    fn new(name: &str, work: Work) -> Option<Self> {
        let stem = name.strip_suffix(".sql").unwrap_or(name);
        let (version, description) = stem.strip_prefix('V')?.split_once("__")?;
        let (name, checksum) = match work {
            Work::Sql(text) => (name.to_owned(), Some(checksum(text))),
            Work::Code(_) => (format!("{PACKAGE}{name}"), None),
        };
        Some(Self {
            version: Version::parse(version).ok()?,
            description: description.replace('_', " "),
            name,
            checksum,
            work,
        })
    }

    /// Its statements, if those are all it is.
    pub(super) const fn text(&self) -> &'static str {
        match self.work {
            Work::Sql(text) => text,
            Work::Code(_) => "",
        }
    }
}

/// All of them, the oldest first.
pub(super) fn all() -> Vec<Script> {
    let files = FILES.iter().map(|&(name, text)| (name, Work::Sql(text)));
    let coded = coded::ALL.map(|(name, code)| (name, Work::Code(code)));
    let all = files.chain(coded);
    let mut all: Vec<Script> = all
        .filter_map(|(name, work)| Script::new(name, work))
        .collect();
    all.sort_by_key(|script| script.version);
    all
}

/// What Flyway tells by whether a file has changed: a sum over its lines, without what they end in.
fn checksum(text: &str) -> i32 {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut sum = Crc::new();
    for line in text.split(['\n', '\r']) {
        sum.update(line.as_bytes());
    }
    sum.sum().cast_signed()
}

/// The statements of a text, one after the other and with whatever is remarked in them.
///
/// None of the emulator's has a statement with others in it, nor says that something else than a `;` comes between them.
pub(super) fn statements(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        while !rest.is_empty() {
            let (end, has_words) = first(rest);
            let (statement, after) = rest.split_at_checked(end).unwrap_or((rest, ""));
            rest = after.strip_prefix(';').unwrap_or(after);
            if has_words {
                return Some(statement.trim());
            }
        }
        None
    })
}

/// Where the first statement ends, and whether there is anything in it but remarks.
fn first(text: &str) -> (usize, bool) {
    let mut signs = text.char_indices().peekable();
    let mut has_words = false;
    while let Some((at, sign)) = signs.next() {
        let next = signs.peek().map(|&(_, sign)| sign);
        match (sign, next) {
            (';', _) => return (at, has_words),
            ('#', _) => while signs.next_if(|&(_, sign)| sign != '\n').is_some() {},
            ('-', Some('-')) if is_remark(text, at) => {
                while signs.next_if(|&(_, sign)| sign != '\n').is_some() {}
            }
            ('/', Some('*')) => {
                signs.next();
                let mut before = ' ';
                for (_, sign) in signs.by_ref() {
                    if before == '*' && sign == '/' {
                        break;
                    }
                    before = sign;
                }
            }
            ('\'' | '"' | '`', _) => {
                has_words = true;
                while let Some((_, inside)) = signs.next() {
                    if inside == '\\' && sign != '`' {
                        signs.next();
                    } else if inside == sign {
                        // Two of them are one that is written; what follows is then read as another text, and ends alike.
                        break;
                    }
                }
            }
            (sign, _) => has_words |= !sign.is_whitespace(),
        }
    }
    (text.len(), has_words)
}

/// Two dashes are only the beginning of a remark with a blank after them.
fn is_remark(text: &str, at: usize) -> bool {
    let after = text.get(at + 2..).and_then(|rest| rest.chars().next());
    after.is_none_or(char::is_whitespace)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn all_of_the_emulators_are_there_in_their_order() {
        let all = all();
        assert_eq!(all.len(), FILES.len() + 3);
        assert!(all.is_sorted_by(|one, next| one.version < next.version));
    }

    /// As the emulator itself has them in the history of a new database.
    #[test]
    fn a_sum_is_the_one_flyway_makes() {
        let all = all();
        for (version, name, sum) in [
            ("20260518000000", "base database", Some(-384_413_839)),
            ("20260518000100", "polaris tables", Some(521_912_220)),
            ("20260518000400", "normalize legacy permissions", None),
            (
                "20261229110000",
                "floor plan editor texts",
                Some(774_041_400),
            ),
        ] {
            let version = Version::parse(version).unwrap();
            let script = all.iter().find(|script| script.version == version).unwrap();
            assert_eq!((script.description.as_str(), script.checksum), (name, sum));
        }
        assert_eq!(checksum("a\r\nb\n"), checksum("\u{feff}ab"));
    }

    #[test]
    fn a_text_is_taken_apart_into_its_statements() {
        let text = "-- one; two\nA 'x;''y;\\';' \"b;\" `c;`; # d;\n/* e; ' */ ;\n;F--1; -- g";
        let found: Vec<_> = statements(text).collect();
        assert_eq!(
            found,
            ["-- one; two\nA 'x;''y;\\';' \"b;\" `c;`", "F--1"],
            "what is only remarked is none"
        );
    }
}
