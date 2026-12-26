//! The connection layer: what happens to a client's bytes before they are a packet, and what keeps
//! a connection honest while it is open.
//!
//! Everything in this crate is a pure decision over a clock and a counter — no sockets, no async
//! runtime, no I/O. That is deliberate: these are the rules a hostile client probes, and a rule
//! that can only be exercised by opening a connection is a rule that will not be tested properly.
//! The socket plumbing that drives them is a thin layer above, and belongs in its own module once
//! it exists.
//!
//! - [`policy`] decides whether a connection is a Flash cross-domain policy request.
//! - [`rate_limit`] decides whether a packet is accepted, dropped, or the last straw.
//! - [`keepalive`] decides when to ping a quiet connection and when to give up on it.
//!
//! # Fidelity
//!
//! Each rule is the reference implementation's, reproduced rather than tidied, because every one of
//! them exists for a reason that is not obvious from the rule itself — the clearest case being the
//! room-entry exemption in [`rate_limit`], which was added after the global limit swallowed a
//! room-load request and left players staring at a black screen. Where a limit has an off-by-one
//! or a window that is wider than it looks, it is kept and documented at the field it affects.

pub mod keepalive;
pub mod policy;
pub mod rate_limit;

pub use keepalive::{Action, Keepalive, KeepaliveConfig};
pub use policy::{CROSS_DOMAIN_POLICY, FirstByte, classify};
pub use rate_limit::{GlobalLimit, RateLimitConfig, RateLimiter, UnixSeconds, Verdict};
