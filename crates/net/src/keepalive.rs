//! The ping/pong keepalive.
//!
//! The server pings an idle connection rather than waiting for it to fail: every
//! [`KeepaliveConfig::ping_every`] it sends a ping, and a connection that has not answered within
//! [`KeepaliveConfig::pong_timeout`] is closed. The round trip of a ping that is answered is the
//! client's latency.
//!
//! This is a state machine over a clock and nothing else, so it is tested without a socket.

use std::time::{Duration, Instant};

/// How often to ping, and how long to wait for an answer.
///
/// The defaults are the reference implementation's `IdleTimeoutHandler(30, 60)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeepaliveConfig {
    /// How long between pings.
    pub ping_every: Duration,
    /// How long a connection may go without answering before it is closed.
    pub pong_timeout: Duration,
}

impl Default for KeepaliveConfig {
    fn default() -> Self {
        Self {
            ping_every: Duration::from_secs(30),
            pong_timeout: Duration::from_secs(60),
        }
    }
}

/// What the connection should do now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Nothing is due yet.
    Nothing,
    /// Send a ping.
    SendPing,
    /// The client has stopped answering: close the connection.
    Close,
}

/// Tracks one connection's pings.
#[derive(Debug, Clone)]
pub struct Keepalive {
    config: KeepaliveConfig,
    last_pong: Instant,
    due: Instant,
    ping_sent_at: Option<Instant>,
}

impl Keepalive {
    /// Starts tracking a connection that has just opened.
    ///
    /// The connection counts as having just answered, so it gets a full
    /// [`KeepaliveConfig::pong_timeout`] before anything is expected of it.
    #[must_use]
    pub fn started(now: Instant, config: KeepaliveConfig) -> Self {
        Self {
            config,
            last_pong: now,
            due: now.checked_add(config.ping_every).unwrap_or(now),
            ping_sent_at: None,
        }
    }

    /// When [`Keepalive::poll`] next needs to be called.
    #[must_use]
    pub const fn due(&self) -> Instant {
        self.due
    }

    /// Decides what to do, and schedules the next check.
    ///
    /// The silence check comes first, so a connection that has gone quiet is closed rather than
    /// pinged again — the reference implementation does the same, and it matters: a dead client
    /// would otherwise be pinged forever.
    pub fn poll(&mut self, now: Instant) -> Action {
        if now < self.due {
            return Action::Nothing;
        }

        self.due = now.checked_add(self.config.ping_every).unwrap_or(now);

        if now.saturating_duration_since(self.last_pong) > self.config.pong_timeout {
            return Action::Close;
        }

        self.ping_sent_at = Some(now);
        Action::SendPing
    }

    /// Records a pong, and returns the round trip of the ping it answers.
    ///
    /// `None` when no ping was outstanding: a client that sends an unprompted pong tells us it is
    /// alive but says nothing about latency, and must not be allowed to invent a measurement.
    pub fn pong(&mut self, now: Instant) -> Option<Duration> {
        self.last_pong = now;
        self.ping_sent_at
            .take()
            .map(|sent| now.saturating_duration_since(sent))
    }

    /// When the connection last answered.
    #[must_use]
    pub const fn last_pong(&self) -> Instant {
        self.last_pong
    }

    /// True when a ping is waiting for an answer.
    #[must_use]
    pub const fn awaiting_pong(&self) -> bool {
        self.ping_sent_at.is_some()
    }
}
