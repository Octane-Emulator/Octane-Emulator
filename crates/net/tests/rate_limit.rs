//! The packet rate limiter, including the off-by-ones it inherits on purpose.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use polaris_net::{GlobalLimit, RateLimitConfig, RateLimiter, UnixSeconds, Verdict};
use polaris_protocol::Header;

const T0: UnixSeconds = UnixSeconds(1_700_000_000);

fn at(offset: i64) -> UnixSeconds {
    UnixSeconds(T0.0 + offset)
}

/// Sends `count` packets of one header and returns each verdict.
fn send(limiter: &mut RateLimiter, header: Header, count: u32, now: UnixSeconds) -> Vec<Verdict> {
    (0..count)
        .map(|_| limiter.admit(header, now, GlobalLimit::Enforced))
        .collect()
}

#[test]
fn accepts_traffic_under_the_limits() {
    let mut limiter = RateLimiter::new(T0, RateLimitConfig::default());

    let verdicts = send(&mut limiter, Header::new(100), 5, T0);

    assert!(verdicts.iter().all(|v| *v == Verdict::Accept));
    assert_eq!(limiter.counted(), 5);
}

/// The per-kind check is made against the count *before* the packet is counted, so the limit value
/// itself still passes: eleven of a kind get through when the limit is ten.
#[test]
fn the_per_kind_limit_lets_the_limit_value_itself_through() {
    let config = RateLimitConfig {
        per_kind: 10,
        global: u32::MAX,
        ..RateLimitConfig::default()
    };
    let mut limiter = RateLimiter::new(T0, config);

    let verdicts = send(&mut limiter, Header::new(100), 13, T0);

    assert_eq!(
        verdicts.iter().filter(|v| **v == Verdict::Accept).count(),
        11,
        "eleven accepted, not ten"
    );
    assert_eq!(verdicts.get(10), Some(&Verdict::Accept));
    assert_eq!(
        verdicts.get(11),
        Some(&Verdict::Drop),
        "the twelfth is first to go"
    );
    assert_eq!(verdicts.get(12), Some(&Verdict::Drop));
}

/// Each header is counted separately, so one noisy packet kind does not spend another's allowance.
#[test]
fn the_per_kind_limit_is_per_kind() {
    let config = RateLimitConfig {
        per_kind: 2,
        global: u32::MAX,
        ..RateLimitConfig::default()
    };
    let mut limiter = RateLimiter::new(T0, config);

    send(&mut limiter, Header::new(100), 5, T0);
    let other = send(&mut limiter, Header::new(200), 3, T0);

    assert!(
        other.iter().all(|v| *v == Verdict::Accept),
        "a different header starts from zero"
    );
}

#[test]
fn the_global_limit_lets_the_limit_value_itself_through() {
    let config = RateLimitConfig {
        per_kind: u32::MAX,
        global: 50,
        ..RateLimitConfig::default()
    };
    let mut limiter = RateLimiter::new(T0, config);

    let verdicts = send(&mut limiter, Header::new(100), 53, T0);

    assert_eq!(
        verdicts.iter().filter(|v| **v == Verdict::Accept).count(),
        51
    );
    assert_eq!(verdicts.get(51), Some(&Verdict::Drop));
}

/// The reason the exemption exists: a room-load burst must survive a client that is already at its
/// global allowance, or the room never finishes loading.
#[test]
fn an_exempt_packet_passes_the_global_limit() {
    let config = RateLimitConfig {
        per_kind: u32::MAX,
        global: 10,
        ..RateLimitConfig::default()
    };
    let mut limiter = RateLimiter::new(T0, config);
    send(&mut limiter, Header::new(100), 20, T0);

    assert_eq!(
        limiter.admit(Header::new(100), T0, GlobalLimit::Enforced),
        Verdict::Drop,
        "the connection is over its global allowance"
    );
    assert_eq!(
        limiter.admit(Header::new(2312), T0, GlobalLimit::Exempt),
        Verdict::Accept,
        "room entry still gets through"
    );
}

/// Exempt from the global limit is not exempt from everything: an exempt packet is still counted,
/// and still has its own per-kind allowance, so it cannot be used to flood.
#[test]
fn an_exempt_packet_is_still_counted_and_still_capped() {
    let config = RateLimitConfig {
        per_kind: 2,
        global: 10,
        ..RateLimitConfig::default()
    };
    let mut limiter = RateLimiter::new(T0, config);
    let header = Header::new(2312);

    let verdicts: Vec<_> = (0..6)
        .map(|_| limiter.admit(header, T0, GlobalLimit::Exempt))
        .collect();

    assert_eq!(
        verdicts.iter().filter(|v| **v == Verdict::Accept).count(),
        3,
        "its own per-kind limit still applies"
    );
    assert_eq!(
        limiter.counted(),
        3,
        "and it counted towards the global total"
    );
}

/// The window is cleared once *more* than `window_seconds` have passed, so at exactly one second it
/// has not reset yet. The effective window is one to two seconds wide, and that is the reference
/// implementation's behaviour, not a rounding mistake.
#[test]
fn the_window_is_wider_than_it_looks() {
    let config = RateLimitConfig {
        per_kind: 2,
        global: u32::MAX,
        window_seconds: 1,
        ..RateLimitConfig::default()
    };
    let mut limiter = RateLimiter::new(T0, config);
    let header = Header::new(100);
    send(&mut limiter, header, 5, T0);

    assert_eq!(
        limiter.admit(header, at(1), GlobalLimit::Enforced),
        Verdict::Drop,
        "one second on, the counters still stand"
    );
    assert_eq!(
        limiter.admit(header, at(2), GlobalLimit::Enforced),
        Verdict::Accept,
        "two seconds on, they are cleared"
    );
    assert_eq!(limiter.counted(), 1, "and counting starts again");
}

/// A client that keeps sending past the limits is eventually hung up on, and only once.
#[test]
fn too_many_drops_in_a_second_close_the_connection() {
    let config = RateLimitConfig {
        per_kind: 0,
        global: u32::MAX,
        window_seconds: 1,
        disconnect_after: 3,
    };
    let mut limiter = RateLimiter::new(T0, config);
    let header = Header::new(100);

    // per_kind 0 means the second packet of a kind is already over the limit.
    assert_eq!(
        limiter.admit(header, T0, GlobalLimit::Enforced),
        Verdict::Accept
    );

    let verdicts: Vec<_> = (0..5)
        .map(|_| limiter.admit(header, T0, GlobalLimit::Enforced))
        .collect();

    assert_eq!(
        verdicts,
        [
            Verdict::Drop,
            Verdict::Drop,
            Verdict::Drop,
            Verdict::Close,
            Verdict::Drop,
        ],
        "closed on the drop that crosses the line, once"
    );
}

#[test]
fn a_zero_disconnect_threshold_never_closes() {
    let config = RateLimitConfig {
        per_kind: 0,
        global: u32::MAX,
        window_seconds: 1,
        disconnect_after: 0,
    };
    let mut limiter = RateLimiter::new(T0, config);
    let header = Header::new(100);
    limiter.admit(header, T0, GlobalLimit::Enforced);

    for _ in 0..500 {
        assert_eq!(
            limiter.admit(header, T0, GlobalLimit::Enforced),
            Verdict::Drop
        );
    }
}

/// The drop count belongs to one second, so a client that is throttled every second but never
/// floods within one is not hung up on.
#[test]
fn the_drop_count_resets_each_second() {
    let config = RateLimitConfig {
        per_kind: 0,
        global: u32::MAX,
        window_seconds: 10,
        disconnect_after: 3,
    };
    let mut limiter = RateLimiter::new(T0, config);
    let header = Header::new(100);
    limiter.admit(header, T0, GlobalLimit::Enforced);

    for second in 0..6 {
        let verdicts: Vec<_> = (0..3)
            .map(|_| limiter.admit(header, at(second), GlobalLimit::Enforced))
            .collect();
        assert!(
            verdicts.iter().all(|v| *v == Verdict::Drop),
            "second {second}: three drops a second should never close"
        );
    }
}

#[test]
fn reports_the_configuration_it_enforces() {
    let limiter = RateLimiter::new(T0, RateLimitConfig::default());

    assert_eq!(limiter.config().per_kind, 10);
    assert_eq!(limiter.config().global, 50);
    assert_eq!(limiter.config().disconnect_after, 200);
    assert_eq!(limiter.config().window_seconds, 1);
}
