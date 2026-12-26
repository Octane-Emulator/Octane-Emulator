//! `polaris`: a hotel over the database it is pointed at.
//!
//! The environment says where that is, and the database everything else:
//!
//! | Variable | Means | Without it |
//! |---|---|---|
//! | `POLARIS_DB_HOST`, `POLARIS_DB_PORT` | where the database is | `127.0.0.1`, `3306` |
//! | `POLARIS_DB_USER`, `POLARIS_DB_PASSWORD` | who to be there | `polaris`, nothing |
//! | `POLARIS_DB_NAME` | which one it is | `polaris` |
//! | `POLARIS_BIND` | the address to listen on | `ws.host` and `ws.port` in the settings |
//! | `RUST_LOG` | what to report | `info` |

#![forbid(unsafe_code)]

use std::env;
use std::error::Error;
use std::sync::Arc;

use polaris_persistence::{Database, DatabaseConfig};
use polaris_server::store::MySqlStore;
use polaris_server::{House, Settings, run};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

fn main() -> Result<(), Box<dyn Error>> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let database = Database::connect(&database()?)?;
    let store = MySqlStore::new(database);
    let settings = Settings::new(store.settings()?);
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

fn database() -> Result<DatabaseConfig, Box<dyn Error>> {
    let var = |name, default: &str| env::var(name).unwrap_or_else(|_| default.to_owned());
    Ok(DatabaseConfig {
        host: var("POLARIS_DB_HOST", "127.0.0.1"),
        port: var("POLARIS_DB_PORT", "3306")
            .parse()
            .map_err(|_| "POLARIS_DB_PORT is no port")?,
        user: var("POLARIS_DB_USER", "polaris"),
        password: var("POLARIS_DB_PASSWORD", ""),
        database: var("POLARIS_DB_NAME", "polaris"),
        ..DatabaseConfig::default()
    })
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
