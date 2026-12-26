//! What one client may ask of the hotel.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::net::{IpAddr, Ipv4Addr};
use std::time::{Duration, Instant};

use polaris_session::{ConnectionLimits, Limits, Visitor};

fn visitor(last: u8) -> Visitor {
    Visitor::of(IpAddr::V4(Ipv4Addr::new(203, 0, 113, last)))
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

#[test]
fn the_defaults_are_the_reference_implementations() {
    let limits = Limits::default();

    assert_eq!(limits.max_connections, 20);
    assert_eq!(limits.max_failures, 10);
    assert_eq!(limits.failure_window, secs(300));
    assert_eq!(limits.block, secs(600));
}

#[test]
fn a_visitor_may_hold_its_share_of_connections_and_no_more() {
    let limits = Limits {
        max_connections: 3,
        ..Limits::default()
    };
    let mut counts = ConnectionLimits::new(limits);
    let client = Some(visitor(7));

    for held in 0..3 {
        assert!(
            counts.try_open(client),
            "connection {held} should be admitted"
        );
    }

    assert!(!counts.try_open(client), "the fourth is over the cap");
    assert_eq!(counts.open_connections(client), 3, "and was not counted");
}

#[test]
fn closing_a_connection_frees_the_slot_it_held() {
    let limits = Limits {
        max_connections: 1,
        ..Limits::default()
    };
    let mut counts = ConnectionLimits::new(limits);
    let client = Some(visitor(7));

    assert!(counts.try_open(client));
    assert!(!counts.try_open(client));

    counts.close(client);

    assert_eq!(counts.open_connections(client), 0);
    assert!(counts.try_open(client), "the slot is free again");
}

#[test]
fn visitors_are_counted_apart() {
    let limits = Limits {
        max_connections: 1,
        ..Limits::default()
    };
    let mut counts = ConnectionLimits::new(limits);

    assert!(counts.try_open(Some(visitor(7))));
    assert!(
        counts.try_open(Some(visitor(8))),
        "another client has its own share"
    );
}

/// A connection that is not counted must not be released either: an uncounted close would free a
/// slot that was never taken, and hand a visitor more than its share.
#[test]
fn an_unattributable_connection_is_neither_counted_nor_released() {
    let mut counts = ConnectionLimits::new(Limits::default());

    assert!(!counts.is_counted(None));
    assert!(counts.try_open(None), "it is admitted all the same");
    assert_eq!(counts.open_connections(None), 0);

    counts.close(None);

    assert_eq!(counts.open_connections(None), 0);
}

#[test]
fn a_cap_of_zero_is_no_cap() {
    let limits = Limits {
        max_connections: 0,
        ..Limits::default()
    };
    let mut counts = ConnectionLimits::new(limits);
    let client = Some(visitor(7));

    assert!(!counts.is_counted(client));
    for _ in 0..1_000 {
        assert!(counts.try_open(client));
    }
}

#[test]
fn enough_failed_logins_earn_a_block() {
    let base = Instant::now();
    let limits = Limits {
        max_failures: 3,
        failure_window: secs(300),
        block: secs(600),
        ..Limits::default()
    };
    let mut counts = ConnectionLimits::new(limits);
    let client = Some(visitor(7));

    counts.record_failed_login(client, base);
    counts.record_failed_login(client, base + secs(1));
    assert!(
        !counts.is_login_blocked(client, base + secs(1)),
        "two is not enough"
    );

    counts.record_failed_login(client, base + secs(2));

    assert!(
        counts.is_login_blocked(client, base + secs(2)),
        "the third blocks"
    );
}

/// The block ends exactly when it says it does.
#[test]
fn a_block_runs_out() {
    let base = Instant::now();
    let limits = Limits {
        max_failures: 1,
        block: secs(600),
        ..Limits::default()
    };
    let mut counts = ConnectionLimits::new(limits);
    let client = Some(visitor(7));
    counts.record_failed_login(client, base);

    assert!(counts.is_login_blocked(client, base + secs(599)));
    assert!(!counts.is_login_blocked(client, base + secs(600)));
}

/// A client that keeps retrying while blocked would never get out if each attempt extended the
/// block. The point is to slow guessing down, not to strand a stuck client.
#[test]
fn retrying_while_blocked_does_not_extend_the_block() {
    let base = Instant::now();
    let limits = Limits {
        max_failures: 1,
        block: secs(600),
        ..Limits::default()
    };
    let mut counts = ConnectionLimits::new(limits);
    let client = Some(visitor(7));
    counts.record_failed_login(client, base);

    for second in 1..500 {
        counts.record_failed_login(client, base + secs(second));
    }

    assert!(
        !counts.is_login_blocked(client, base + secs(600)),
        "the block still ends where it originally did"
    );
}

/// Failures are forgotten once the window has run its course, so an ordinary person who mistypes
/// something today is not closer to a block next week.
#[test]
fn failures_outside_the_window_are_forgotten() {
    let base = Instant::now();
    let limits = Limits {
        max_failures: 2,
        failure_window: secs(10),
        block: secs(600),
        ..Limits::default()
    };
    let mut counts = ConnectionLimits::new(limits);
    let client = Some(visitor(7));

    counts.record_failed_login(client, base);
    // Exactly at the window's length the window has run out: the reference implementation compares
    // with `>=`, unlike the packet rate limiter's window, and the two are left different.
    counts.record_failed_login(client, base + secs(10));

    assert!(
        !counts.is_login_blocked(client, base + secs(10)),
        "the second failure started a new window rather than completing the old one"
    );
}

#[test]
fn a_failure_limit_of_zero_never_blocks() {
    let base = Instant::now();
    let limits = Limits {
        max_failures: 0,
        ..Limits::default()
    };
    let mut counts = ConnectionLimits::new(limits);
    let client = Some(visitor(7));

    for second in 0..1_000 {
        counts.record_failed_login(client, base + secs(second));
    }

    assert!(!counts.is_login_blocked(client, base));
    assert_eq!(counts.tracked_failures(), 0, "nothing is even tracked");
}

/// The failure table is keyed by something the client chooses, so it must not grow without bound:
/// otherwise connecting from enough addresses is enough to exhaust the server.
#[test]
fn the_failure_table_stays_within_its_capacity() {
    let base = Instant::now();
    let mut counts = ConnectionLimits::with_capacity(Limits::default(), 4);

    for last in 0..200 {
        counts.record_failed_login(Some(visitor(last)), base);
    }

    assert!(
        counts.tracked_failures() <= 4,
        "tracked {} entries",
        counts.tracked_failures()
    );
}

/// Eviction must not become a way out of a block: a visitor serving one would otherwise clear it by
/// connecting from enough other addresses to push their own entry out of the table.
#[test]
fn eviction_drops_an_unblocked_visitor_before_a_blocked_one() {
    let base = Instant::now();
    let limits = Limits {
        max_failures: 2,
        failure_window: secs(300),
        block: secs(600),
        ..Limits::default()
    };
    let mut counts = ConnectionLimits::with_capacity(limits, 2);
    let blocked = Some(visitor(1));
    let merely_failing = Some(visitor(2));

    counts.record_failed_login(blocked, base);
    counts.record_failed_login(blocked, base);
    assert!(counts.is_login_blocked(blocked, base));
    counts.record_failed_login(merely_failing, base);

    // The table is full; this one has to displace somebody.
    counts.record_failed_login(Some(visitor(3)), base);

    assert!(
        counts.is_login_blocked(blocked, base),
        "the block survived the pressure"
    );
}
