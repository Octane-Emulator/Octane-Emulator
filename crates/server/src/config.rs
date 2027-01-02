//! The file that says where the database is, and whatever else the hotel's owner puts there.
//!
//! It is written as the reference implementation's `config.ini`, so a hotel keeps the one it has.
//! `example/config.ini` is one with everything in it.

use std::collections::HashMap;
use std::fmt;
use std::io::ErrorKind;
use std::iter::Peekable;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::str::Chars;
use std::time::Duration;

use octane_persistence::{DatabaseConfig, Isolation, Lifetimes, PoolSizes, Slowness, Tls};

use crate::upgrade::{Audit, Backup, Strictness};

/// What the settings that are only for reaching the database begin with.
const DATABASE: &str = "db.";

/// Why the hotel does not know where its database is.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// The file is there, or ought to be, and cannot be read.
    #[error("{} cannot be read: {error}", path.display())]
    File {
        /// Which file.
        path: PathBuf,
        /// What is wrong with it.
        error: std::io::Error,
    },
    /// A setting is no number, or one that is too large.
    #[error("{name} is no number that can be used: {value:?}")]
    Number {
        /// Which setting.
        name: String,
        /// What it says.
        value: String,
    },
    /// A setting is not one of those it can be.
    #[error("{name} is {value:?}, and not one of {choices}")]
    Choice {
        /// Which setting.
        name: &'static str,
        /// What it says.
        value: String,
        /// What it can say.
        choices: &'static str,
    },
}

/// Whether the hotel brings its database up to date when it opens, and whether that is copied first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upgrades {
    /// Whether it does so by itself.
    pub on_startup: bool,
    /// How a copy is made, if one is.
    pub backup: Option<Backup>,
}

/// What the file says.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Config(HashMap<String, String>);

/// Only the names, as one of the settings is a password.
impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.0.keys()).finish()
    }
}

impl Config {
    /// Reads the file. One that nobody has asked for by name need not be there.
    ///
    /// # Errors
    ///
    /// [`ConfigError::File`] when it cannot be read.
    pub fn read(path: &Path, is_asked_for: bool) -> Result<Self, ConfigError> {
        match std::fs::read_to_string(path) {
            Ok(text) => Ok(Self::parse(&text)),
            Err(error) if error.kind() == ErrorKind::NotFound && !is_asked_for => {
                Ok(Self::default())
            }
            Err(error) => Err(ConfigError::File {
                path: path.to_owned(),
                error,
            }),
        }
    }

    /// Takes a file apart as Java does its `.properties`: a name, then `=`, `:` or a blank, then the
    /// value up to the end of the line, blanks at its end included. A `#` or `!` in front makes a remark,
    /// and a backslash makes something else of what comes after it.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        // What some editors put in front of everything.
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut settings = HashMap::new();
        let mut lines = text.lines();
        while let Some(line) = lines.next() {
            let line = line.trim_start_matches(is_blank);
            if line.is_empty() || line.starts_with(['#', '!']) {
                continue;
            }
            let mut line = line.to_owned();
            while goes_on(&line) {
                line.pop();
                let Some(next) = lines.next() else {
                    break;
                };
                line.push_str(next.trim_start_matches(is_blank));
            }

            let mut signs = line.chars().peekable();
            let name = unescape(&mut signs, |sign| {
                is_blank(sign) || matches!(sign, '=' | ':')
            });
            while signs.next_if(|&sign| is_blank(sign)).is_some() {}
            if signs.next_if(|sign| matches!(sign, '=' | ':')).is_some() {
                while signs.next_if(|&sign| is_blank(sign)).is_some() {}
            }
            settings.insert(name, unescape(&mut signs, |_| false));
        }
        Self(settings)
    }

    /// Where the database is: as the environment says, or else the file.
    ///
    /// # Errors
    ///
    /// [`ConfigError::Number`] when a port or a number of connections is none.
    pub fn database(
        &self,
        environment: impl Fn(&str) -> Option<String>,
    ) -> Result<DatabaseConfig, ConfigError> {
        let text = |variable, name, default: &str| {
            let (_, value) = self.find(&environment, variable, name);
            value.unwrap_or_else(|| default.to_owned())
        };
        let otherwise = DatabaseConfig::default();
        let port = match self.find(&environment, "OCTANE_DB_PORT", "db.port") {
            (name, Some(value)) => number(name, &value)?,
            (_, None) => otherwise.port,
        };
        let size = |name, default| {
            self.0
                .get(name)
                .map_or(Ok(default), |value| number(name, value))
        };
        let millis = |name, default: u64| {
            let value = self.0.get(name);
            value.map_or(Ok(default), |value| number(name, value))
        };
        let host = text("OCTANE_DB_HOST", "db.hostname", &otherwise.host);
        let mode = text("OCTANE_DB_SSL_MODE", "db.ssl.mode", "auto");
        let params = text("OCTANE_DB_PARAMS", "db.params", "");
        Ok(DatabaseConfig {
            tls: tls(&mode, &host, &params),
            trusts: param(&params, &["sslrootcert", "serversslcert"]).map(PathBuf::from),
            host,
            port,
            user: text("OCTANE_DB_USER", "db.username", "polaris"),
            password: text("OCTANE_DB_PASSWORD", "db.password", ""),
            database: text("OCTANE_DB_NAME", "db.database", "polaris"),
            pool: PoolSizes {
                idle: size("db.pool.minsize", otherwise.pool.idle)?,
                maximum: size("db.pool.maxsize", otherwise.pool.maximum)?,
            },
            waits: Duration::from_millis(millis("db.pool.connection_timeout_ms", 10_000)?),
            lifetimes: lifetimes(
                millis("db.pool.idle_timeout_ms", 600_000)?,
                millis("db.pool.max_lifetime_ms", 1_800_000)?,
                millis("db.pool.leak_detection_ms", 20_000)?,
            ),
            isolation: isolation(&text(
                "OCTANE_DB_ISOLATION",
                "db.pool.transaction_isolation",
                "READ_COMMITTED",
            )),
            slowness: is_on(self.0.get("db.slow_query.enabled")).then_some(Slowness {
                from: Duration::from_millis(millis("db.slow_query.threshold_ms", 250)?.max(1)),
                longest: size("db.slow_query.max_sql_length", 1024)?.clamp(128, 8192),
            }),
            ..otherwise
        })
    }

    /// How the database is brought up to date.
    ///
    /// # Errors
    ///
    /// [`ConfigError::Number`] when the copies to keep or the seconds to wait are none, or not as many as can be.
    pub fn upgrades(
        &self,
        environment: impl Fn(&str) -> Option<String>,
    ) -> Result<Upgrades, ConfigError> {
        let within = |name: &str, default: u64, most: u64| {
            let Some(value) = self.0.get(name) else {
                return Ok(default);
            };
            match number(name, value)? {
                number if (1..=most).contains(&number) => Ok(number),
                _ => Err(ConfigError::Number {
                    name: name.to_owned(),
                    value: value.clone(),
                }),
            }
        };
        let (_, on_startup) = self.find(
            environment,
            "DB_MIGRATE_ON_STARTUP",
            "db.migrate.on_startup",
        );
        let keep = within("db.migrations.backup.keep", 7, 1_000)?;
        let patience = within("db.migrations.backup.timeout_seconds", 900, 86_400)?;
        let said = |name| {
            let said = self.0.get(name).map(|value| value.trim());
            said.filter(|value| !value.is_empty())
        };
        let usual = Backup::default();
        let backup = Backup {
            folder: said("db.migrations.backup.directory").map_or(usual.folder, PathBuf::from),
            keep: usize::try_from(keep).unwrap_or(usual.keep),
            patience: Duration::from_secs(patience),
            program: said("db.migrations.backup.executable").map_or(usual.program, str::to_owned),
        };
        let is_copied = self.0.get("db.migrations.backup.enabled");
        Ok(Upgrades {
            on_startup: is_on(on_startup.as_ref()),
            backup: is_on(is_copied).then_some(backup),
        })
    }

    /// How it is looked whether what is in the database goes together.
    ///
    /// # Errors
    ///
    /// [`ConfigError`] when a setting is none that can be.
    pub fn audit(&self) -> Result<Audit, ConfigError> {
        let within = |name: &str, default: u64, range: RangeInclusive<u64>| {
            let Some(value) = self.0.get(name) else {
                return Ok(default);
            };
            match number(name, value)? {
                number if range.contains(&number) => Ok(number),
                _ => Err(ConfigError::Number {
                    name: name.to_owned(),
                    value: value.clone(),
                }),
            }
        };
        let usual = Audit::default();
        let name = "db.integrity.audit.mode";
        let strictness = match self.0.get(name) {
            None => usual.strictness,
            Some(value) => Strictness::named(value).ok_or_else(|| ConfigError::Choice {
                name,
                value: value.clone(),
                choices: "off, warn and strict",
            })?,
        };
        let samples = within("db.integrity.audit.sample_limit", 5, 0..=100)?;
        Ok(Audit {
            strictness,
            samples: usize::try_from(samples).unwrap_or(usual.samples),
            patience: within("db.integrity.audit.query_timeout_seconds", 30, 1..=300)?,
            whole: Duration::from_secs(within(
                "db.integrity.audit.max_duration_seconds",
                120,
                1..=1800,
            )?),
        })
    }

    /// The hotel's settings: those the database has, and for the rest those of the file.
    #[must_use]
    pub fn settings(self, stored: HashMap<String, String>) -> HashMap<String, String> {
        let mut settings = self.0;
        settings.retain(|name, _| !name.starts_with(DATABASE));
        settings.extend(stored);
        settings
    }

    /// A setting, and what it was called where it was found.
    fn find<'a>(
        &self,
        environment: impl Fn(&str) -> Option<String>,
        variable: &'a str,
        name: &'a str,
    ) -> (&'a str, Option<String>) {
        match environment(variable) {
            Some(value) => (variable, Some(value)),
            None => (name, self.0.get(name).cloned()),
        }
    }
}

/// Whether something is on that is so unless the file says otherwise.
fn is_on(value: Option<&String>) -> bool {
    value.is_none_or(|value| !matches!(value.trim().to_lowercase().as_str(), "0" | "false"))
}

/// How long connections are kept, from milliseconds, of which 0 is for ever. What makes no sense is put right as the
/// emulator's own pool does.
fn lifetimes(idle: u64, oldest: u64, lent: u64) -> Lifetimes {
    let usual = Lifetimes::default();
    let some = |millis: u64| (millis > 0).then(|| Duration::from_millis(millis));
    let oldest = match oldest {
        1..30_000 => {
            tracing::warn!("db.pool.max_lifetime_ms is below 30000, and is taken as 1800000");
            usual.oldest
        }
        millis => some(millis),
    };
    let mut idle = match idle {
        1..10_000 => {
            tracing::warn!("db.pool.idle_timeout_ms is below 10000, and is taken as 600000");
            usual.idle
        }
        millis => some(millis),
    };
    // It would be too old by then.
    let is_too_late = |idle: Duration| oldest.is_some_and(|it| idle + Duration::from_secs(1) > it);
    if idle.is_some_and(is_too_late) {
        tracing::warn!(
            "db.pool.idle_timeout_ms is not below db.pool.max_lifetime_ms, and is of no account"
        );
        idle = None;
    }
    let mut lent = some(lent);
    let is_odd = |lent: Duration| {
        lent < Duration::from_secs(2) || oldest.is_some_and(|oldest| lent > oldest)
    };
    if lent.is_some_and(is_odd) {
        tracing::warn!(
            "db.pool.leak_detection_ms is below 2000 or above db.pool.max_lifetime_ms, and is of no account"
        );
        lent = None;
    }
    Lifetimes { idle, oldest, lent }
}

/// What transactions see of each other, by the name it has in Java or in the database.
fn isolation(name: &str) -> Isolation {
    let name = name.trim().to_uppercase().replace(' ', "_");
    match name.strip_prefix("TRANSACTION_").unwrap_or(&name) {
        "" | "DEFAULT" => Isolation::Usual,
        "READ_UNCOMMITTED" => Isolation::Uncommitted,
        "REPEATABLE_READ" => Isolation::Repeatable,
        "SERIALIZABLE" => Isolation::Serializable,
        "READ_COMMITTED" => Isolation::Committed,
        unknown => {
            tracing::warn!(unknown, "no such db.pool.transaction_isolation");
            Isolation::Committed
        }
    }
}

/// Whether the connection is encrypted. What the driver of Java is told in `params` goes first; nobody else is on a
/// connection that does not leave the machine.
fn tls(mode: &str, host: &str, params: &str) -> Tls {
    let known = |mode: &str| match mode.trim().to_lowercase().as_str() {
        "disable" => Some(Tls::Off),
        "trust" => Some(Tls::Trust),
        "verify-ca" => Some(Tls::KnownIssuer),
        "verify-full" => Some(Tls::KnownHost),
        _ => None,
    };
    if let Some(mode) = param(params, &["sslmode"]) {
        // It takes the names of another driver as well, and whatever it does not know for no.
        return match mode.trim().to_lowercase().replace('_', "-").as_str() {
            "required" | "require" => Tls::Trust,
            "verify-identity" | "true" | "1" => Tls::KnownHost,
            mode => known(mode).unwrap_or(Tls::Off),
        };
    }
    if let Some(is_on) = param(params, &["usessl"]) {
        let is_on = is_on.eq_ignore_ascii_case("true") || is_on == "1";
        return if is_on { Tls::KnownHost } else { Tls::Off };
    }
    known(mode).unwrap_or_else(|| {
        if is_this_machine(host) {
            Tls::Off
        } else {
            Tls::KnownHost
        }
    })
}

fn is_this_machine(host: &str) -> bool {
    let host = host.trim().to_lowercase();
    let names = ["", "localhost", "::1", "[::1]", "0:0:0:0:0:0:0:1"];
    names.contains(&host.as_str()) || host.starts_with("127.")
}

/// What `?a=b&c=d` says about the first of these it has.
fn param<'a>(params: &'a str, names: &[&str]) -> Option<&'a str> {
    params
        .trim_start_matches('?')
        .split('&')
        .filter_map(|param| param.split_once('='))
        .find(|(name, _)| names.contains(&name.trim().to_lowercase().as_str()))
        .map(|(_, value)| value)
}

fn number<T: std::str::FromStr>(name: &str, value: &str) -> Result<T, ConfigError> {
    value.trim().parse().map_err(|_| ConfigError::Number {
        name: name.to_owned(),
        value: value.to_owned(),
    })
}

const fn is_blank(sign: char) -> bool {
    matches!(sign, ' ' | '\t' | '\u{c}')
}

/// Whether the next line belongs to this one: it ends in a backslash that is not itself escaped.
fn goes_on(line: &str) -> bool {
    let before = line.trim_end_matches('\\');
    line.len().saturating_sub(before.len()) % 2 == 1
}

/// Reads up to a sign that ends it, which is left where it is.
fn unescape(signs: &mut Peekable<Chars<'_>>, ends: impl Fn(char) -> bool) -> String {
    // Java counts in UTF-16, where some signs are two escapes in a row.
    let mut text: Vec<u16> = Vec::new();
    while let Some(sign) = signs.next_if(|&sign| !ends(sign)) {
        let sign = match sign {
            '\\' => match signs.next() {
                Some('t') => '\t',
                Some('n') => '\n',
                Some('r') => '\r',
                Some('f') => '\u{c}',
                Some('u') => {
                    let digits: String = signs.by_ref().take(4).collect();
                    text.push(u16::from_str_radix(&digits, 16).unwrap_or(0xfffd));
                    continue;
                }
                Some(other) => other,
                None => break,
            },
            sign => sign,
        };
        text.extend_from_slice(sign.encode_utf16(&mut [0; 2]));
    }
    String::from_utf16_lossy(&text)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use std::collections::{BTreeSet, HashMap};
    use std::path::Path;
    use std::time::Duration;

    use super::{Config, ConfigError, lifetimes, tls};
    use crate::upgrade::{Audit, Backup, Strictness};
    use crate::{House, Settings};
    use octane_persistence::Tls;

    const EXAMPLE: &str = include_str!("../../../example/config.ini");

    fn value(line: &str) -> (String, String) {
        let config = Config::parse(line);
        assert_eq!(config.0.len(), 1, "{line:?}");
        config.0.into_iter().next().unwrap()
    }

    #[test]
    fn a_line_is_read_as_java_reads_it() {
        for (line, name, says) in [
            ("a.b=c", "a.b", "c"),
            ("  a.b = c d ", "a.b", "c d "),
            ("a:b=c", "a", "b=c"),
            ("a b", "a", "b"),
            ("a", "a", ""),
            ("a=", "a", ""),
            ("a==b#c", "a", "=b#c"),
            (r"a=b\\c\d", "a", r"b\cd"),
            (r"a\ b\==c", "a b=", "c"),
            (r"a=\u0020\ud83d\ude00", "a", " 😀"),
            ("a=b\\\n   c", "a", "bc"),
            ("a=b\\\\\n# c", "a", "b\\"),
            ("a=é\r\n", "a", "é"),
            ("\u{feff}a=b", "a", "b"),
            ("a=1\na=2", "a", "2"),
        ] {
            assert_eq!(value(line), (name.to_owned(), says.to_owned()), "{line:?}");
        }
        assert_eq!(Config::parse("# a=b\n\n  ! c=d\n"), Config::default());
    }

    #[test]
    fn the_environment_goes_before_the_file() {
        let file = "db.hostname=there\ndb.port=3307 \ndb.username=me\ndb.password=a=b\\\\\n\
                    db.database=hotel\ndb.pool.minsize=1\ndb.pool.maxsize=2";
        let config = Config::parse(file);
        let database = config.database(|_| None).unwrap();
        assert_eq!((database.host.as_str(), database.port), ("there", 3307));
        assert_eq!(
            (database.user.as_str(), database.password.as_str()),
            ("me", "a=b\\")
        );
        assert_eq!(database.database, "hotel");
        assert_eq!((database.pool.idle, database.pool.maximum), (1, 2));

        let environment = |name: &str| match name {
            "OCTANE_DB_HOST" => Some("elsewhere".to_owned()),
            "OCTANE_DB_PORT" => Some("1".to_owned()),
            _ => None,
        };
        let database = config.database(environment).unwrap();
        assert_eq!((database.host.as_str(), database.port), ("elsewhere", 1));
        assert_eq!(database.user, "me");
        assert!(
            !format!("{config:?}").contains("a=b"),
            "a password is not shown"
        );
    }

    #[test]
    fn a_connection_is_encrypted_as_soon_as_it_leaves_the_machine() {
        for (mode, host, params, right) in [
            ("auto", "127.0.0.1", "", Tls::Off),
            ("auto", "LocalHost", "", Tls::Off),
            ("auto", "db.example.org", "", Tls::KnownHost),
            ("whatever", "10.0.0.1", "", Tls::KnownHost),
            (" Disable ", "10.0.0.1", "", Tls::Off),
            ("trust", "127.0.0.1", "", Tls::Trust),
            ("verify-ca", "10.0.0.1", "", Tls::KnownIssuer),
            (
                "disable",
                "10.0.0.1",
                "?a=b&sslMode=verify-full",
                Tls::KnownHost,
            ),
            ("verify-full", "10.0.0.1", "?useSSL=false", Tls::Off),
            (
                "disable",
                "10.0.0.1",
                "?sslMode=VERIFY_CA",
                Tls::KnownIssuer,
            ),
        ] {
            assert_eq!(tls(mode, host, params), right, "{mode} {host} {params}");
        }
        let file = "db.hostname=there\ndb.params=?serverSslCert=/a/b.pem&x=y";
        let database = Config::parse(file).database(|_| None).unwrap();
        assert_eq!(database.tls, Tls::KnownHost);
        assert_eq!(database.trusts.as_deref(), Some(Path::new("/a/b.pem")));
    }

    #[test]
    fn a_connection_lasts_as_long_as_makes_sense() {
        let some = |seconds| Some(Duration::from_secs(seconds));
        for ((idle, oldest, lent), right) in [
            (
                (600_000, 1_800_000, 20_000),
                (some(600), some(1800), some(20)),
            ),
            ((0, 0, 0), (None, None, None)),
            ((9_999, 29_999, 1_999), (some(600), some(1800), None)),
            ((10_000, 30_000, 2_000), (some(10), some(30), some(2))),
            ((29_001, 30_000, 30_001), (None, some(30), None)),
            ((29_000, 30_000, 30_000), (some(29), some(30), some(30))),
            ((3_600_000, 0, 3_600_000), (some(3600), None, some(3600))),
        ] {
            let said = lifetimes(idle, oldest, lent);
            assert_eq!(
                (said.idle, said.oldest, said.lent),
                right,
                "{idle} {oldest} {lent}"
            );
        }
        let file = "db.pool.idle_timeout_ms=0\ndb.pool.leak_detection_ms=5000";
        let said = Config::parse(file).database(|_| None).unwrap().lifetimes;
        assert_eq!(
            (said.idle, said.oldest, said.lent),
            (None, some(1800), some(5))
        );
    }

    #[test]
    fn how_the_database_is_looked_through_is_said_within_bounds() {
        assert_eq!(Config::default().audit().unwrap(), Audit::default());
        let file = "db.integrity.audit.mode=STRICT\ndb.integrity.audit.sample_limit=0\n\
                    db.integrity.audit.query_timeout_seconds=300\ndb.integrity.audit.max_duration_seconds=1800";
        let audit = Config::parse(file).audit().unwrap();
        assert_eq!(audit.strictness, Strictness::Strict);
        assert_eq!((audit.samples, audit.patience), (0, 300));
        for wrong in [
            "mode=loud",
            "sample_limit=101",
            "query_timeout_seconds=0",
            "max_duration_seconds=1801",
        ] {
            let config = Config::parse(&format!("db.integrity.audit.{wrong}"));
            assert!(config.audit().is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_port_that_is_none_is_said_to_be() {
        let error = Config::parse("db.port=many")
            .database(|_| None)
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "db.port is no number that can be used: \"many\""
        );
    }

    #[test]
    fn a_file_need_only_be_there_when_it_is_asked_for() {
        let nowhere = Path::new("/nowhere/config.ini");
        assert_eq!(Config::read(nowhere, false).unwrap(), Config::default());
        let error = Config::read(nowhere, true).unwrap_err();
        assert!(matches!(error, ConfigError::File { .. }), "{error}");
    }

    #[test]
    fn what_the_database_says_goes_before_the_file() {
        let config = Config::parse("ws.port=1\nws.host=here\ndb.password=x");
        let stored = HashMap::from([("ws.port".to_owned(), "2".to_owned())]);
        let settings = config.settings(stored);
        assert_eq!(settings["ws.port"], "2");
        assert_eq!(settings["ws.host"], "here");
        assert!(!settings.contains_key("db.password"));
    }

    /// The example with every setting in it that is only a remark.
    fn whole_example() -> Config {
        let lines = EXAMPLE.lines().map(|line| match line.strip_prefix('#') {
            Some(rest) if !rest.starts_with(' ') => rest,
            _ => line,
        });
        Config::parse(&lines.collect::<Vec<_>>().join("\n"))
    }

    #[test]
    fn the_example_says_what_holds_without_it() {
        for config in [Config::parse(EXAMPLE), whole_example()] {
            let database = config.database(|_| None).unwrap();
            assert_eq!(database.host, "127.0.0.1");
            assert_eq!(database.password, "change-me");
            let settings = Settings::new(config.settings(HashMap::new()));
            assert_eq!(settings.bind(), Settings::default().bind());
            let mut house = House::new(&settings);
            // A client is told no address unless one is set, whatever the camera makes of that.
            house.customs.photos.clear();
            // What a box of wired gives is something else than what is shown, unless it is set.
            house.front.bonus.given = House::default().front.bonus.given;
            let house = format!("{house:#?}");
            assert_eq!(house, format!("{:#?}", House::default()));
        }
    }

    /// Reads the names out of the source, so that a setting that is added there is missed here.
    #[test]
    fn a_database_is_brought_up_to_date_and_copied_unless_the_file_says_otherwise() {
        let nobody = |_: &str| None;
        let usual = Config::default().upgrades(nobody).unwrap();
        assert!(usual.on_startup);
        assert_eq!(usual.backup, Some(Backup::default()));
        let text = "db.migrate.on_startup=0\ndb.migrations.backup.directory= /copies \n\
                    db.migrations.backup.keep=2\ndb.migrations.backup.timeout_seconds=60\n\
                    db.migrations.backup.executable=/bin/dump\n";
        let config = Config::parse(text);
        let other = config.upgrades(nobody).unwrap();
        assert!(!other.on_startup);
        let backup = Backup {
            folder: "/copies".into(),
            keep: 2,
            patience: Duration::from_secs(60),
            program: "/bin/dump".to_owned(),
        };
        assert_eq!(other.backup, Some(backup));
        let on = |name: &str| (name == "DB_MIGRATE_ON_STARTUP").then(|| "true".to_owned());
        assert!(config.upgrades(on).unwrap().on_startup);
        let none = Config::parse("db.migrations.backup.enabled=false");
        assert_eq!(none.upgrades(nobody).unwrap().backup, None);
        let error = Config::parse("db.migrations.backup.keep=0").upgrades(nobody);
        assert!(error.is_err());
    }

    #[test]
    fn the_example_has_every_setting_there_is_and_no_other() {
        let sources = [
            include_str!("house.rs"),
            include_str!("reporting.rs"),
            include_str!("rcon/care.rs"),
            include_str!("reception/care.rs"),
            include_str!("reception/mail.rs"),
            include_str!("reception/signet.rs"),
            include_str!("website/mod.rs"),
            include_str!("whisper/mod.rs"),
            include_str!("whisper/files.rs"),
            include_str!("respect/mod.rs"),
            include_str!("room/drawing.rs"),
            include_str!("looks/mod.rs"),
            include_str!("naming/mod.rs"),
            include_str!("newcomer/mod.rs"),
            include_str!("mention/mod.rs"),
            include_str!("front/mod.rs"),
            include_str!("calendar/mod.rs"),
            include_str!("livecam/mod.rs"),
            include_str!("sundry/mod.rs"),
            include_str!("composer/mod.rs"),
            include_str!("guide/mod.rs"),
            include_str!("raid/mod.rs"),
            include_str!("translation/mod.rs"),
            include_str!("earnings/mod.rs"),
            include_str!("goal/mod.rs"),
            include_str!("gamedata/mod.rs"),
            include_str!("profile/mod.rs"),
            include_str!("likeness/mod.rs"),
            include_str!("returning/mod.rs"),
            include_str!("habits.rs"),
            include_str!("wired/api/settings.rs"),
            include_str!("stress/mod.rs"),
        ];
        let source: String = sources
            .iter()
            .filter_map(|source| source.split("#[cfg(test)]").next())
            .flat_map(str::split_whitespace)
            .collect();
        let asks = [
            "number(",
            "number::<u16>(",
            "flag(",
            "text(",
            "numbers(",
            "seconds(",
            "millis(settings,",
            "at_least(settings,",
            "ceiling(settings,",
            "cycles(",
            "list(",
            "permissions(",
            "settings.read(",
            "most(",
        ];
        let known: BTreeSet<&str> = asks
            .iter()
            .flat_map(|ask| {
                source
                    .split(&format!("{ask}\""))
                    .skip(1)
                    .collect::<Vec<_>>()
            })
            .filter_map(|rest| rest.split('"').next())
            .collect();
        assert!(known.len() > 80, "{known:?}");

        let mut example = whole_example().0;
        example.retain(|name, _| !name.starts_with("db."));
        let found: BTreeSet<&str> = example.keys().map(String::as_str).collect();
        assert_eq!(found, known);
    }
}
