//! The connection layer: what happens to a client's bytes before they are a packet, and what keeps
//! a connection honest while it is open.
//!
//! The rules are pure decisions over a clock and a counter — no sockets, no async runtime, no I/O.
//! That is deliberate: these are the rules a hostile client probes, and a rule that can only be
//! exercised by opening a connection is a rule that will not be tested properly.
//!
//! - [`origin`] decides which web pages may open a connection.
//! - [`proxy`] decides where a client really is, behind a proxy.
//! - [`policy`] decides whether a connection is a Flash cross-domain policy request.
//! - [`rate_limit`] decides whether a packet is accepted, dropped, or the last straw.
//! - [`keepalive`] decides when to ping a quiet connection and when to give up on it.
//! - [`cipher`] seals what goes over a connection, if the hotel has that on.
//! - [`web`] reads what a web page asks on the same port, and writes what it is told.
//! - [`stream`] reassembles whole packets out of the WebSocket payloads they arrive in.
//!
//! [`server`] is the one part that touches a socket: it drives those rules over real connections.
//! It keeps its asynchronous runtime to itself — a consumer writes through an ordinary [`Outbound`]
//! handle and reads [`ConnectionEvent`]s from an ordinary `std::sync::mpsc` channel, so the
//! synchronous game world never grows an `async fn`.
//!
//! # Fidelity
//!
//! Each rule is the reference implementation's, reproduced rather than tidied, because every one of
//! them exists for a reason that is not obvious from the rule itself — the clearest case being the
//! room-entry exemption in [`rate_limit`], which was added after the global limit swallowed a
//! room-load request and left players staring at a black screen. Where a limit has an off-by-one
//! or a window that is wider than it looks, it is kept and documented at the field it affects.

mod caller;
pub mod cipher;
pub mod connection;
pub mod keepalive;
pub mod origin;
pub mod policy;
pub mod proxy;
pub mod rate_limit;
pub mod server;
pub mod stream;
pub mod traffic;
pub mod web;

mod socket;
mod wire;

pub use cipher::{Cipher, SigningKey};
pub use connection::{CloseReason, ConnectionEvent, ConnectionId, Outbound, SendError, Source};
pub use keepalive::{Action, Keepalive, KeepaliveConfig};
pub use origin::Origins;
pub use policy::{CROSS_DOMAIN_POLICY, FirstByte, classify};
pub use proxy::Proxies;
pub use rate_limit::{GlobalLimit, RateLimitConfig, RateLimiter, UnixSeconds, Verdict};
pub use server::{MAX_WAITING, MAX_WEBSOCKET_MESSAGE, Ping, Sealing, ServerConfig, serve};
pub use stream::{Packets, Received};
pub use traffic::{Carried, Traffic};
pub use web::{Answers, Web, WebReply, WebRequest};
pub use wire::{Certificate, CertificateError};
