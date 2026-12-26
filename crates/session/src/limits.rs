//! How much one client may ask of the hotel: how many connections it may hold open, and how many
//! logins it may get wrong before it is made to wait.
//!
//! Both are counted per [`Visitor`], so an IPv6 client cannot start again by moving within its own
//! prefix. The failure table is bounded, which matters more than it looks: it is keyed by something
//! the client chooses, so an unbounded one is a server that can be exhausted by connecting from
//! enough addresses.
//!
//! # Fidelity
//!
//! The limits, their defaults and their arithmetic are the reference implementation's
//! `GameConnectionLimits`. Two deliberate differences:
//!
//! - Time is measured with [`Instant`] rather than the wall clock, so a block cannot be shortened
//!   or lengthened by the machine's clock being set.
//! - Eviction from the failure table is explicit here, where the reference implementation leaves it
//!   to a cache library. The policy is the same in effect: a bounded number of entries, the least
//!   recently offending dropped first.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::visitor::Visitor;

/// How many failure entries are kept before the oldest are dropped.
///
/// The reference implementation's `MAX_ENTRIES`.
pub const FAILURE_CAPACITY: usize = 100_000;

/// What one client may ask of the hotel.
///
/// The defaults are the reference implementation's: twenty connections, ten failed logins in five
/// minutes, then blocked for ten.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// How many connections one visitor may hold open. Zero means no limit.
    pub max_connections: u32,
    /// How many failed logins in a window earn a block. Zero means never.
    pub max_failures: u32,
    /// How long failures are counted for.
    pub failure_window: Duration,
    /// How long a blocked visitor must wait.
    pub block: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_connections: 20,
            max_failures: 10,
            failure_window: Duration::from_secs(300),
            block: Duration::from_secs(600),
        }
    }
}

/// What is known about one visitor's failed logins.
#[derive(Debug, Clone, Copy)]
struct Failures {
    count: u32,
    window_started: Instant,
    blocked_until: Option<Instant>,
}

/// Counts what each visitor is using, and who is serving a block.
#[derive(Debug)]
pub struct ConnectionLimits {
    limits: Limits,
    capacity: usize,
    open: HashMap<Visitor, u32>,
    failures: HashMap<Visitor, Failures>,
}

impl ConnectionLimits {
    /// Limits with room for [`FAILURE_CAPACITY`] visitors' failures.
    #[must_use]
    pub fn new(limits: Limits) -> Self {
        Self::with_capacity(limits, FAILURE_CAPACITY)
    }

    /// Limits with a chosen failure-table size, so a test need not fill a hundred thousand entries
    /// to see eviction work.
    #[must_use]
    pub fn with_capacity(limits: Limits, capacity: usize) -> Self {
        Self {
            limits,
            capacity: capacity.max(1),
            open: HashMap::new(),
            failures: HashMap::new(),
        }
    }

    /// The limits in force.
    #[must_use]
    pub const fn limits(&self) -> &Limits {
        &self.limits
    }

    /// Whether a connection from this visitor is counted at all, and so whether its close must
    /// release one.
    ///
    /// A connection that is not counted must not be released either, or an uncounted close would
    /// free a slot that was never taken and hand a visitor more than its share.
    #[must_use]
    pub const fn is_counted(&self, visitor: Option<Visitor>) -> bool {
        visitor.is_some() && self.limits.max_connections > 0
    }

    /// Counts one more open connection, or refuses it.
    ///
    /// `false` means the visitor is at its cap and nothing was counted. A visitor that is not
    /// counted is always admitted.
    pub fn try_open(&mut self, visitor: Option<Visitor>) -> bool {
        if !self.is_counted(visitor) {
            return true;
        }
        let Some(visitor) = visitor else {
            return true;
        };

        let open = self.open.entry(visitor).or_insert(0);
        if *open >= self.limits.max_connections {
            return false;
        }
        *open = open.saturating_add(1);
        true
    }

    /// Releases a connection that [`ConnectionLimits::try_open`] counted.
    pub fn close(&mut self, visitor: Option<Visitor>) {
        let Some(visitor) = visitor else {
            return;
        };

        if let Some(open) = self.open.get_mut(&visitor) {
            *open = open.saturating_sub(1);
            if *open == 0 {
                self.open.remove(&visitor);
            }
        }
    }

    /// How many connections a visitor holds open.
    #[must_use]
    pub fn open_connections(&self, visitor: Option<Visitor>) -> u32 {
        visitor
            .and_then(|visitor| self.open.get(&visitor))
            .copied()
            .unwrap_or(0)
    }

    /// Whether this visitor is serving a block and may not try to log in.
    #[must_use]
    pub fn is_login_blocked(&self, visitor: Option<Visitor>, now: Instant) -> bool {
        visitor
            .and_then(|visitor| self.failures.get(&visitor))
            .and_then(|failures| failures.blocked_until)
            .is_some_and(|until| until > now)
    }

    /// Counts a login whose ticket matched no account.
    ///
    /// A visitor already serving a block is left alone rather than having it extended: a client
    /// that keeps retrying while blocked would otherwise never get out, and the point is to slow
    /// guessing down, not to punish a stuck client for ever.
    pub fn record_failed_login(&mut self, visitor: Option<Visitor>, now: Instant) {
        if self.limits.max_failures == 0 {
            return;
        }
        let Some(visitor) = visitor else {
            return;
        };

        let previous = self.failures.get(&visitor).copied();

        if previous.is_some_and(|failures| failures.blocked_until.is_some_and(|until| until > now))
        {
            return;
        }

        // A window that has run its course starts again from nothing. Measured with `>=`, as the
        // reference implementation has it — unlike the packet rate limiter's window, which uses
        // `>`; the two are genuinely different there and are left different here.
        let within_window = previous.is_some_and(|failures| {
            now.saturating_duration_since(failures.window_started) < self.limits.failure_window
        });

        let (count, window_started) = if within_window {
            previous.map_or((0, now), |failures| {
                (failures.count, failures.window_started)
            })
        } else {
            (0, now)
        };

        let count = count.saturating_add(1);
        let blocked_until = (count >= self.limits.max_failures)
            .then(|| now.checked_add(self.limits.block).unwrap_or(now));

        if previous.is_none() {
            self.make_room(now);
        }

        self.failures.insert(
            visitor,
            Failures {
                count,
                window_started,
                blocked_until,
            },
        );
    }

    /// How many visitors' failures are being tracked.
    #[must_use]
    pub fn tracked_failures(&self) -> usize {
        self.failures.len()
    }

    /// Keeps the failure table within its capacity before a new visitor is added to it.
    ///
    /// Entries whose window has run out and that are serving no block are dropped first, since they
    /// say nothing any more. If that is not enough, an entry serving no block goes before one that
    /// is, oldest window first: evicting a block would hand the visitor it was protecting against a
    /// way to clear it, by connecting from enough other addresses to push their own entry out. The
    /// scan is over at most `capacity` entries and only runs when the table is full, so the cost
    /// falls on whoever is filling it.
    fn make_room(&mut self, now: Instant) {
        if self.failures.len() < self.capacity {
            return;
        }

        let window = self.limits.failure_window;
        self.failures.retain(|_, failures| {
            let blocked = failures.blocked_until.is_some_and(|until| until > now);
            blocked || now.saturating_duration_since(failures.window_started) < window
        });

        if self.failures.len() < self.capacity {
            return;
        }

        // `false` sorts before `true`, so an entry serving no block is always chosen first.
        let oldest = self
            .failures
            .iter()
            .min_by_key(|(_, failures)| {
                (
                    failures.blocked_until.is_some_and(|until| until > now),
                    failures.window_started,
                )
            })
            .map(|(visitor, _)| *visitor);

        if let Some(oldest) = oldest {
            self.failures.remove(&oldest);
        }
    }
}
