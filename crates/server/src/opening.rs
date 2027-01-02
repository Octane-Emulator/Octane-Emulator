//! What it takes to open the hotel, and what can be wrong with it.

use std::env;
use std::ffi::OsString;
use std::io;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jiff::Timestamp;
use octane_persistence::{Database, DatabaseConfig, DatabaseError};
use octane_server::config::{Config, ConfigError};
use octane_server::rcon::RconCare;
use octane_server::store::{MySqlStore, StoreError};
use octane_server::upgrade::{self, Backup, OldRanks, Strictness, UpgradeError};
use octane_server::{Doors, House, RunError, Settings, Window, problems, run};
use tokio::net::TcpListener;
use tokio::task::spawn_blocking;

use crate::errand::{Errand, Wish};

/// The file that says where the database is.
const FILE: &str = "config.ini";

/// How many folders are looked in from the program upwards. Cargo puts it up to three below the root.
const FOLDERS: usize = 4;

/// Why there is no hotel, or no longer.
#[derive(Debug, thiserror::Error)]
pub(crate) enum Trouble {
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error("{error}")]
    Database {
        /// The file that was read, if there was one.
        file: Option<PathBuf>,
        error: DatabaseError,
    },
    #[error(transparent)]
    Upgrade(#[from] UpgradeError),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("the hotel cannot listen on {address}: {error}")]
    Address {
        address: String,
        error: io::Error,
        /// Which settings say where that is.
        settings: &'static str,
    },
    #[error(transparent)]
    Run(#[from] RunError),
    #[error("the hotel panicked while it was opening")]
    Panicked,
}

impl Trouble {
    /// What to do about it.
    pub(crate) fn advice(&self) -> String {
        match self {
            Self::Config(_) => format!("Correct {FILE}; example/{FILE} shows how it is written."),
            Self::Database { file: None, .. } => format!(
                "There is no {FILE} in this folder, beside the program or above it. \
                 Copy example/{FILE} there and fill in where the database is."
            ),
            Self::Database {
                file: Some(file), ..
            } => format!(
                "Is the database running, and are the db. settings in {} right? One on another machine needs a \
                 certificate, unless db.ssl.mode is disable.",
                file.display()
            ),
            Self::Upgrade(error) => error.advice().to_owned(),
            Self::Store(_) => {
                "The database answers, but not as that of a hotel should. Is db.database the right one?"
                    .to_owned()
            }
            Self::Address { error, .. } if error.kind() == io::ErrorKind::AddrInUse => {
                "Something is there already. Is a hotel open in another window?".to_owned()
            }
            Self::Address { settings, .. } => {
                format!("Look at {settings}, in the table emulator_settings first.")
            }
            Self::Run(_) | Self::Panicked => "What was reported above may say more.".to_owned(),
        }
    }
}

/// A hotel that only has to be run.
pub(crate) struct Ready {
    house: House,
    store: MySqlStore,
    doors: Doors,
    /// Where clients find it.
    pub(crate) address: SocketAddr,
    /// The name of its database.
    pub(crate) database: String,
    /// The file it was told by.
    pub(crate) file: Option<PathBuf>,
}

impl Ready {
    /// What it does for its website.
    pub(crate) const fn rcon(&self) -> &RconCare {
        &self.house.rcon
    }

    /// Where it can be asked how it is.
    pub(crate) fn window(&self) -> Window {
        self.doors.window.clone()
    }

    /// Reads the settings, reaches the database and takes the address.
    pub(crate) async fn make(wish: Wish) -> Result<Self, Trouble> {
        let (version, system) = (octane_server::VERSION, env::consts::OS);
        tracing::info!(version, system, "Octane-Emulator opens");
        let (house, store, bind, database, file) = spawn_blocking(move || prepare(wish))
            .await
            .map_err(|_| Trouble::Panicked)??;
        let (web, address) = listen(&bind, "ws.host and ws.port").await?;
        let (rcon, _) = listen(&house.rcon.bind, "rcon.host and rcon.port").await?;
        let doors = Doors {
            web,
            rcon: Some(rcon),
            window: Window::default(),
        };

        // Only now, as a hotel that is open at this address has people in it.
        let store = spawn_blocking(move || {
            store
                .begin_anew(Timestamp::now().as_second())
                .map(|()| store)
        })
        .await
        .map_err(|_| Trouble::Panicked)??;
        Ok(Self {
            house,
            store,
            doors,
            address,
            database,
            file,
        })
    }

    /// Runs it until `shutdown` completes.
    pub(crate) async fn run(self, shutdown: impl Future<Output = ()>) -> Result<(), Trouble> {
        tracing::info!(address = %self.address, "the hotel is open");
        run(self.doors, self.house, Arc::new(self.store), shutdown).await?;
        problems::sum_up();
        tracing::info!("the hotel is closed");
        Ok(())
    }
}

/// Takes an address, which these settings name.
async fn listen(bind: &str, settings: &'static str) -> Result<(TcpListener, SocketAddr), Trouble> {
    let refused = |error| Trouble::Address {
        address: bind.to_owned(),
        error,
        settings,
    };
    let listener = TcpListener::bind(bind).await.map_err(refused)?;
    let address = listener.local_addr().map_err(refused)?;
    Ok((listener, address))
}

type Prepared = (House, MySqlStore, String, String, Option<PathBuf>);

/// What the hotel is told before it knows its database.
struct Told {
    file: Option<PathBuf>,
    config: Config,
    access: DatabaseConfig,
}

fn read() -> Result<Told, Trouble> {
    let named = named("OCTANE_CONFIG", |name| env::var_os(name));
    let program = env::current_exe().ok();
    let file = config_file(named, program.as_deref(), Path::is_file);
    let config = match &file {
        Some(file) => {
            tracing::info!(file = %file.display(), "settings are read");
            Config::read(file, true)?
        }
        None => Config::default(),
    };
    let access = config.database(said)?;
    Ok(Told {
        file,
        config,
        access,
    })
}

impl Told {
    /// Brings the database up to date, if that is asked for or the settings say so. It gets the indexes that it is slow without
    /// as well. If they cannot be added the hotel opens all the same.
    fn migrate(&self, is_asked_for: bool) -> Result<(), Trouble> {
        let upgrades = self.config.upgrades(said)?;
        if !is_asked_for && !upgrades.on_startup {
            tracing::warn!("db.migrate.on_startup is off: the database is left as it is");
            return Ok(());
        }
        let mut backup = upgrades.backup;
        if let Some(backup) = &mut backup {
            backup.folder = self.folder().join(&backup.folder);
        }
        let outcome = upgrade::bring_up_to_date(&self.access, backup.as_ref());
        let run = outcome.map_err(|error| self.trouble(error))?.run.len();
        match run {
            0 => tracing::info!("the database is up to date"),
            count => tracing::info!(count, "the database has been brought up to date"),
        }
        if let Err(error) = upgrade::add_indexes(&self.access) {
            tracing::warn!(%error, "an index could not be added");
        }
        // What was run has been copied before, and a new database has nothing in it to copy.
        self.drop_old_ranks(backup.as_ref().filter(|_| run == 0));
        Ok(())
    }

    /// Takes away the table that nothing goes by any more. If it has to stay the hotel opens all the same.
    fn drop_old_ranks(&self, backup: Option<&Backup>) {
        match upgrade::drop_old_ranks(&self.access, backup) {
            Ok(OldRanks::Gone) => {}
            Ok(OldRanks::Dropped) => tracing::info!(
                "the old table permissions is gone: permission_ranks and permission_definitions have it all"
            ),
            Ok(OldRanks::Kept(why)) => {
                tracing::warn!(%why, "the old table permissions is still there");
            }
            Err(error) => tracing::warn!(%error, "the old table permissions is still there"),
        }
    }

    /// Looks whether what is in the database goes together.
    fn audit(&self, strictness: Option<Strictness>) -> Result<(), Trouble> {
        let mut audit = self.config.audit()?;
        audit.strictness = strictness.unwrap_or(audit.strictness);
        upgrade::audit(&self.access, &audit, self.folder()).map_err(|error| self.trouble(error))
    }

    /// Where the settings are, wherever the program is started from.
    fn folder(&self) -> &Path {
        let beside = self.file.as_deref().and_then(Path::parent);
        beside.unwrap_or(Path::new(""))
    }

    /// One that cannot be reached is told of as it always is.
    fn trouble(&self, error: UpgradeError) -> Trouble {
        match error {
            UpgradeError::Database(error) => Trouble::Database {
                file: self.file.clone(),
                error,
            },
            error => Trouble::Upgrade(error),
        }
    }
}

/// Does something with the database instead of opening the hotel, and says what came of it.
pub(crate) fn work(errand: Errand, strictness: Option<Strictness>) -> Result<String, Trouble> {
    let told = read()?;
    let done = match errand {
        Errand::Migrate => {
            told.migrate(true)?;
            told.audit(strictness)?;
            return Ok(String::new());
        }
        Errand::Status => {
            let status = upgrade::status(&told.access);
            if status.is_ok() {
                told.audit(strictness)?;
            }
            status
        }
        Errand::Repair => upgrade::repair(&told.access),
        Errand::Reconcile => upgrade::reconcile(&told.access),
    };
    done.map_err(|error| told.trouble(error))
}

/// All of it that waits for the database.
fn prepare(wish: Wish) -> Result<Prepared, Trouble> {
    let told = read()?;
    told.migrate(wish.is_migrated)?;
    told.audit(wish.strictness)?;
    upgrade::audit_indexes(&told.access);
    let Told {
        file,
        config,
        access,
    } = told;
    let name = access.database.clone();
    let database = Database::connect(&access).map_err(|error| Trouble::Database {
        file: file.clone(),
        error,
    })?;
    let store = MySqlStore::new(database);
    let settings = Settings::new(config.settings(store.settings()?));
    let bind = said("OCTANE_BIND").unwrap_or_else(|| settings.bind());
    let house = House::new(&settings);
    house.reports.take_hold();
    if house.keeps_tickets {
        tracing::warn!("debug_sso is on: a ticket stays good after it has been used");
    }
    let store = store
        .keeping_tickets(house.keeps_tickets)
        .beside(file.clone());
    Ok((house, store, bind, name, file))
}

/// What the environment says, if that is text.
fn said(name: &str) -> Option<String> {
    named(name, |name| env::var(name).ok())
}

/// What a variable says, or else the one that had its name while this was called polaris-rs. Whoever starts a hotel that way
/// need not change anything.
fn named<T>(name: &str, find: impl Fn(&str) -> Option<T>) -> Option<T> {
    find(name).or_else(|| {
        let before = format!("POLARIS_{}", name.strip_prefix("OCTANE_")?);
        let value = find(&before)?;
        tracing::warn!("{before} still works, and is called {name} now");
        Some(value)
    })
}

/// The file that is named, or else the first there is: in the folder the hotel is started from, beside the
/// program, or a little above it. Whoever double-clicks the program starts it from its own folder.
fn config_file(
    named: Option<OsString>,
    program: Option<&Path>,
    is_there: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    if let Some(named) = named {
        return Some(named.into());
    }
    let above = program.into_iter().flat_map(Path::ancestors).skip(1);
    let files = above.take(FOLDERS).map(|folder| folder.join(FILE));
    std::iter::once(PathBuf::from(FILE))
        .chain(files)
        .find(|file| is_there(file))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_file_is_found_from_wherever_the_program_is_started() {
        let program = Path::new("/hotel/target/release/octane");
        let find = |there: &[&str]| {
            config_file(None, Some(program), |file| {
                there.iter().any(|it| Path::new(it) == file)
            })
        };
        let beside = "/hotel/target/release/config.ini";
        let above = "/hotel/config.ini";
        assert_eq!(
            find(&["config.ini", beside, above]).unwrap(),
            Path::new("config.ini")
        );
        assert_eq!(find(&[beside, above]).unwrap(), Path::new(beside));
        assert_eq!(find(&[above]).unwrap(), Path::new(above));
        assert_eq!(find(&[]), None);
    }

    #[test]
    fn a_variable_is_heard_by_the_name_it_had_before() {
        let find = |there: &'static [&str]| {
            named("OCTANE_DB_HOST", |name| {
                there.iter().find(|it| **it == name).copied()
            })
        };
        assert_eq!(find(&["POLARIS_DB_HOST"]), Some("POLARIS_DB_HOST"));
        let both = find(&["POLARIS_DB_HOST", "OCTANE_DB_HOST"]);
        assert_eq!(both, Some("OCTANE_DB_HOST"));
        assert_eq!(find(&[]), None);
        let other = named("DB_MIGRATE_ON_STARTUP", |name| {
            name.starts_with("POLARIS").then_some(())
        });
        assert_eq!(other, None);
    }

    #[test]
    fn a_file_far_above_the_program_is_somebody_elses() {
        let program = Path::new("/a/b/c/d/e/octane");
        let find = |there: &'static str| {
            config_file(None, Some(program), move |file| file == Path::new(there))
        };
        assert!(find("/a/b/config.ini").is_some());
        assert_eq!(find("/a/config.ini"), None);
    }

    #[test]
    fn a_file_that_is_named_is_read_even_if_it_is_not_there() {
        let file = config_file(Some("mine.ini".into()), None, |_| false);
        assert_eq!(file.unwrap(), Path::new("mine.ini"));
    }
}
