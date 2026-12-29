//! The Polaris game runtime: who owns a room, and when it runs.
//!
//! A hotel is a set of rooms that each advance on their own clock and that players act on from
//! their own connections. The question that decides every later design is who may touch a room's
//! state and when, and this crate is the answer.
//!
//! # The model
//!
//! A room is **owned** by exactly one shard worker. It is moved into that worker when it opens and
//! is reached only as `&mut` from that worker's own thread; nothing else holds a reference to it,
//! because nothing else can — the borrow checker refuses. Everything outside sends the room a
//! command, which the worker applies in order at the top of the next cycle.
//!
//! The reference implementation arrived at the same arrangement and says so in its own comment: a
//! room always runs on the same worker, chosen by `roomId mod workerCount`, so a slow room only
//! delays the rooms beside it. The difference is that it holds the arrangement together by
//! convention, insured with a thousand `synchronized` blocks, while here it is a property of the
//! types. A data race is not caught in review; it does not compile.
//!
//! Two consequences are worth naming, because they are the reason to do it this way:
//!
//! - state a worker keeps *about* its rooms needs no synchronisation at all. The slow-cycle
//!   warning rate limiter is a plain [`std::collections::HashMap`] here, where the reference
//!   implementation needs a `ConcurrentHashMap`, and it is not a liberty — the map is unreachable
//!   from any other thread.
//! - a room that panics takes down neither its shard nor the hotel. Each cycle runs inside
//!   [`std::panic::catch_unwind`], mirroring the reference implementation's `catch (Throwable)`,
//!   and the offending room is dropped from the shard rather than left in a half-updated state.
//!
//! # Scope
//!
//! This crate does not know what a room contains. It owns values that implement [`Room`], routes
//! commands to them and ticks them; what a tick *does* belongs to the game crate. It has no
//! sockets and no async runtime either: a cycle is ordinary synchronous work on owned state, and
//! the network layer reaches it through channels.

mod room;
mod schedule;
mod shard;

pub use room::{Load, Next, Room, RoomId, Tick};
pub use schedule::{Advance, CatchUp, advance};
pub use shard::{
    MAX_WORKERS, Pulse, SendError, ShardConfig, ShardConfigError, ShardPool, default_workers,
};
