//! `polaris`: a hotel over the database it is pointed at.
//!
//! `config.ini` in the folder it is started from says where that is, and the database everything else.
//! `example/config.ini` is one to begin with. The environment goes before the file:
//!
//! | Variable | Means | Without it |
//! |---|---|---|
//! | `POLARIS_CONFIG` | the file to read | `config.ini`, if there is one |
//! | `POLARIS_DB_HOST`, `POLARIS_DB_PORT` | where the database is | `db.hostname` and `db.port`, or `127.0.0.1` and `3306` |
//! | `POLARIS_DB_USER`, `POLARIS_DB_PASSWORD` | who to be there | `db.username` and `db.password`, or `polaris` and nothing |
//! | `POLARIS_DB_NAME` | which one it is | `db.database`, or `polaris` |
//! | `POLARIS_BIND` | the address to listen on | `ws.host` and `ws.port` in the settings |
//! | `RUST_LOG` | what to report | `info` |

#![forbid(unsafe_code)]

use std::env;
use std::error::Error;
use std::path::Path;
use std::sync::Arc;

use polaris_persistence::Database;
use polaris_server::config::{Config, ConfigError};
use polaris_server::store::MySqlStore;
use polaris_server::{House, Settings, run};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

fn main() -> Result<(), Box<dyn Error>> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let config = config()?;
    let database = Database::connect(&config.database(|name| env::var(name).ok())?)?;
    let store = MySqlStore::new(database);
    let settings = Settings::new(config.settings(store.settings()?));
    let bind = env::var("POLARIS_BIND").unwrap_or_else(|_| settings.bind());
    let house = House::new(&settings);
    if house.keeps_tickets {
        tracing::warn!("debug_sso is on: a ticket stays good after it has been used");
    }
    let store = store.keeping_tickets(house.keeps_tickets);
    store.nobody_is_in()?;

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let listener = TcpListener::bind(&bind).await?;
        tracing::info!(address = %listener.local_addr()?, "the hotel is open");
        run(listener, house, Arc::new(store), asked_to_close()).await?;
        tracing::info!("the hotel is closed");
        Ok(())
    })
}

/// What `config.ini` says, or the file that is named instead.
fn config() -> Result<Config, ConfigError> {
    match env::var_os("POLARIS_CONFIG") {
        Some(path) => Config::read(Path::new(&path), true),
        None => Config::read(Path::new("config.ini"), false),
    }
}

/// Completes when somebody presses Ctrl-C, or the system asks the hotel to stop.
async fn asked_to_close() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut terminated) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = terminated.recv() => {}
            }
            return;
        }
    }
    // Without a way to be asked, it runs until it is killed.
    if tokio::signal::ctrl_c().await.is_err() {
        std::future::pending::<()>().await;
    }
}
