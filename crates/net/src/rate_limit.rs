//! Per-connection packet rate limiting.
//!
//! A client may not flood the server, but dropping the wrong packet is worse than dropping none:
//! the reference implementation learned that when the global limit swallowed a room-load request
//! and the player got a black screen until they left the room. The rules below are therefore
//! reproduced exactly, off-by-ones included, with each one named where it lives.
//!
//! There are three limits, and they compose:
//!
//! 1. **Per packet kind.** Counted per header, reset each window.
//! 2. **Global.** The sum of every header's count. A caller may exempt a packet from this one —
//!    see [`GlobalLimit`] — which is how room entry survives a burst.
//! 3. **Drops per second.** A client that keeps sending past the limits was only ever throttled,
//!    so it could hammer the decoder indefinitely; past this many drops in one second the
//!    connection is closed.

use std::collections::HashMap;

use polaris_protocol::Header;

/// A whole number of seconds since the Unix epoch, as the reference implementation counts time
/// here.
///
/// The window is measured in whole seconds rather than with a monotonic clock because that is what
/// the reference implementation does, and the behaviour at the boundary depends on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct UnixSeconds(pub i64);

/// Whether a packet is subject to the global limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlobalLimit {
    /// Subject to it, like almost everything.
    Enforced,
    /// Exempt from the global limit, though still counted towards it and still subject to its own
    /// per-kind limit, so it cannot be used to flood.
    ///
    /// The reference implementation exempts exactly the four packets that load a room —
    /// `RequestRoomLoadEvent`, `RequestHeightmapEvent`, `RequestRoomHeightmapEvent` and
    /// `RequestRoomDataEvent` — because a client sends them as a burst immediately after login.
    /// Which headers those are belongs to the game layer, not here, so the caller decides.
    Exempt,
}

/// The limits.
///
/// The defaults are the reference implementation's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateLimitConfig {
    /// How many packets of one kind may be counted in a window before the next is dropped.
    ///
    /// Eleven packets of a kind pass with the default of 10: the check is made against the count
    /// *before* this packet is counted, so the twelfth is the first to be dropped. The reference
    /// implementation spells this `count > MAX_COUNTER`.
    pub per_kind: u32,
    /// How many packets in total may be counted in a window before the next non-exempt one is
    /// dropped. Fifty-one pass with the default of 50, for the same reason.
    pub global: u32,
    /// How long a counting window lasts.
    ///
    /// A window is cleared once *more* than this many whole seconds have passed, so the effective
    /// window is between one and two seconds wide. Reproduced from `timestamp -
    /// lastPacketCounterCleared > RESET_TIME`.
    pub window_seconds: i64,
    /// How many drops in one second close the connection. Zero never closes it.
    pub disconnect_after: u32,
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            per_kind: 10,
            global: 50,
            window_seconds: 1,
            disconnect_after: 200,
        }
    }
}

/// What to do with a packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Hand it on.
    Accept,
    /// Throw it away and keep the connection.
    Drop,
    /// Throw it away and close the connection: this client will not stop.
    Close,
}

/// One connection's counters.
///
/// Owned by its connection and touched from nowhere else, so it needs no synchronisation.
#[derive(Debug, Clone)]
pub struct RateLimiter {
    config: RateLimitConfig,
    counts: HashMap<Header, u32>,
    window_started: UnixSeconds,
    drop_second: UnixSeconds,
    dropped_in_second: u32,
}

impl RateLimiter {
    /// A limiter for a connection that opened at `now`.
    #[must_use]
    pub fn new(now: UnixSeconds, config: RateLimitConfig) -> Self {
        Self {
            config,
            counts: HashMap::new(),
            window_started: now,
            drop_second: now,
            dropped_in_second: 0,
        }
    }

    /// The limits this limiter enforces.
    #[must_use]
    pub const fn config(&self) -> &RateLimitConfig {
        &self.config
    }

    /// How many packets have been counted in the current window.
    #[must_use]
    pub fn counted(&self) -> u32 {
        self.counts.values().copied().fold(0, u32::saturating_add)
    }

    /// Decides what to do with one incoming packet, and counts it if it is accepted.
    pub fn admit(&mut self, header: Header, now: UnixSeconds, global: GlobalLimit) -> Verdict {
        if now.0.saturating_sub(self.window_started.0) > self.config.window_seconds {
            self.counts.clear();
            self.window_started = now;
        }

        let count = self.counts.get(&header).copied().unwrap_or(0);

        if count > self.config.per_kind {
            return self.dropped(now);
        }

        // Summed over the window's headers, before this packet is counted.
        if self.counted() > self.config.global && global == GlobalLimit::Enforced {
            return self.dropped(now);
        }

        self.counts.insert(header, count.saturating_add(1));
        Verdict::Accept
    }

    /// Records a drop and decides whether this connection has earned being closed.
    fn dropped(&mut self, now: UnixSeconds) -> Verdict {
        if now != self.drop_second {
            self.drop_second = now;
            self.dropped_in_second = 0;
        }
        self.dropped_in_second = self.dropped_in_second.saturating_add(1);

        // Equality, not `>=`, exactly as the reference implementation has it: the connection is
        // closed once, on the drop that crosses the line, and later drops in the same second are
        // ordinary drops while the close completes.
        let crossed = self
            .config
            .disconnect_after
            .checked_add(1)
            .is_some_and(|limit| self.dropped_in_second == limit);

        if self.config.disconnect_after > 0 && crossed {
            Verdict::Close
        } else {
            Verdict::Drop
        }
    }
}
