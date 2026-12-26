//! The hotel and the network in front of it, joined.

use std::sync::Arc;
use std::sync::mpsc::channel;
use std::thread::Builder;

use polaris_net::{KeepaliveConfig, Ping, ServerConfig, serve};
use polaris_protocol::WriteError;
use tokio::net::TcpListener;
use tokio::sync::oneshot;

use crate::furniture::Catalogue;
use crate::hotel::{Hotel, Message, OpenError};
use crate::house::House;
use crate::session::{ENTRY_BURST, PONG, packet};
use crate::store::{Store, StoreError};

/// Why the hotel closed, when nobody asked it to.
#[derive(Debug, thiserror::Error)]
pub enum RunError {
    /// It never opened.
    #[error(transparent)]
    Open(#[from] OpenError),
    /// Nobody knows what furniture there is.
    #[error("the furniture could not be looked up: {0}")]
    Catalogue(#[from] StoreError),
    /// There is nothing to ping its clients with.
    #[error("the ping could not be written: {0}")]
    Ping(#[from] WriteError),
    /// It broke down.
    #[error("the hotel panicked")]
    Panicked,
}

/// Runs a hotel for whoever connects to `listener`, until `shutdown` completes and everybody is out.
///
/// # Errors
///
/// [`RunError`] when it could not open, or broke down.
pub async fn run(
    listener: TcpListener,
    house: House,
    store: Arc<dyn Store>,
    shutdown: impl Future<Output = ()>,
) -> Result<(), RunError> {
    let config = ServerConfig {
        origins: house.origins.clone(),
        proxies: house.proxies.clone(),
        exempt_from_global: Arc::new(ENTRY_BURST.into()),
        ping: Some(Ping {
            packet: packet::ping()?,
            pong: PONG,
            config: KeepaliveConfig::default(),
        }),
        ..ServerConfig::default()
    };

    let asked = Arc::clone(&store);
    let catalogue: Catalogue = tokio::task::spawn_blocking(move || asked.catalogue())
        .await
        .map_err(|_| StoreError::Panicked)??
        .into_iter()
        .collect();
    tracing::info!(pieces = catalogue.len(), "the furniture is known");

    let (inbox, messages) = channel();
    let hotel = Hotel::open(house, catalogue, &store, inbox.clone())?;
    let (closed, mut has_closed) = oneshot::channel::<()>();
    let thread = Builder::new()
        .name("hotel".to_owned())
        .spawn(move || {
            hotel.run(&messages);
            // Dropped in a panic as well, so nobody waits for a hotel that has broken down.
            drop(closed);
        })
        .map_err(OpenError::from)?;

    let events = inbox.clone();
    let closing = async {
        tokio::select! {
            () = shutdown => {}
            _ = &mut has_closed => {}
        }
        // It may have closed by itself.
        drop(inbox.send(Message::Close));
    };
    serve(listener, config, events, closing).await;

    // The last connection has ended, which was the hotel's doing: it has nothing left to do but
    // write down who was in it.
    match tokio::task::spawn_blocking(move || thread.join()).await {
        Ok(Ok(())) => Ok(()),
        _ => Err(RunError::Panicked),
    }
}
