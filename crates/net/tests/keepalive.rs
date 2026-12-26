//! The ping/pong keepalive, driven by an explicit clock rather than by waiting.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::{Duration, Instant};

use polaris_net::{Action, Keepalive, KeepaliveConfig};

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// A fixed start, so every instant in a test is `start + n` seconds.
fn start() -> Instant {
    Instant::now()
}

#[test]
fn the_defaults_are_the_reference_implementations() {
    let config = KeepaliveConfig::default();

    assert_eq!(config.ping_every, secs(30));
    assert_eq!(config.pong_timeout, secs(60));
}

#[test]
fn nothing_is_due_before_the_interval() {
    let base = start();
    let mut keepalive = Keepalive::started(base, KeepaliveConfig::default());

    assert_eq!(keepalive.due(), base + secs(30));
    assert_eq!(keepalive.poll(base), Action::Nothing);
    assert_eq!(keepalive.poll(base + secs(29)), Action::Nothing);
    assert!(!keepalive.awaiting_pong());
}

#[test]
fn pings_once_the_interval_is_up() {
    let base = start();
    let mut keepalive = Keepalive::started(base, KeepaliveConfig::default());

    assert_eq!(keepalive.poll(base + secs(30)), Action::SendPing);
    assert!(keepalive.awaiting_pong());
    assert_eq!(
        keepalive.due(),
        base + secs(60),
        "the next ping is scheduled"
    );
}

/// A client that answers is pinged again and again, and never closed.
#[test]
fn a_client_that_answers_stays_connected() {
    let base = start();
    let mut keepalive = Keepalive::started(base, KeepaliveConfig::default());

    for minute in 1..10 {
        let at = base + secs(30 * minute);
        assert_eq!(keepalive.poll(at), Action::SendPing, "ping {minute}");
        assert_eq!(keepalive.pong(at + secs(1)), Some(secs(1)));
    }
}

/// The round trip of the ping that was answered is the client's latency.
#[test]
fn a_pong_measures_the_round_trip() {
    let base = start();
    let mut keepalive = Keepalive::started(base, KeepaliveConfig::default());
    keepalive.poll(base + secs(30));

    let latency = keepalive.pong(base + secs(35));

    assert_eq!(latency, Some(secs(5)));
    assert!(!keepalive.awaiting_pong());
    assert_eq!(keepalive.last_pong(), base + secs(35));
}

/// An unprompted pong says the client is alive but answers no ping, so it must not be allowed to
/// invent a latency measurement.
#[test]
fn an_unprompted_pong_measures_nothing() {
    let base = start();
    let mut keepalive = Keepalive::started(base, KeepaliveConfig::default());

    assert_eq!(keepalive.pong(base + secs(5)), None);
    assert_eq!(
        keepalive.last_pong(),
        base + secs(5),
        "it still counts as a sign of life"
    );
}

/// With the defaults a silent client is pinged at 30 and 60 seconds, and closed at 90: the timeout
/// is compared with `>`, so exactly 60 seconds of silence is not yet too much.
#[test]
fn a_silent_client_is_closed_in_the_end() {
    let base = start();
    let mut keepalive = Keepalive::started(base, KeepaliveConfig::default());

    assert_eq!(keepalive.poll(base + secs(30)), Action::SendPing);
    assert_eq!(keepalive.poll(base + secs(60)), Action::SendPing);
    assert_eq!(keepalive.poll(base + secs(90)), Action::Close);
}

/// Closing takes precedence over pinging: a client that has stopped answering is hung up on rather
/// than pinged for ever.
#[test]
fn silence_is_checked_before_a_ping_is_sent() {
    let base = start();
    let config = KeepaliveConfig {
        ping_every: secs(10),
        pong_timeout: secs(5),
    };
    let mut keepalive = Keepalive::started(base, config);

    assert_eq!(
        keepalive.poll(base + secs(10)),
        Action::Close,
        "already past the timeout at the first check"
    );
    assert!(
        !keepalive.awaiting_pong(),
        "no ping should have been sent on the way out"
    );
}

/// A pong rescues a connection that was about to be closed.
#[test]
fn answering_in_time_resets_the_countdown() {
    let base = start();
    let mut keepalive = Keepalive::started(base, KeepaliveConfig::default());
    keepalive.poll(base + secs(30));
    keepalive.poll(base + secs(60));

    keepalive.pong(base + secs(61));

    assert_eq!(
        keepalive.poll(base + secs(90)),
        Action::SendPing,
        "the clock restarted at the pong"
    );
}
