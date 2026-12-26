//! The tick scheduling arithmetic, which is pure and therefore tested without any threads.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::{Duration, Instant};

use polaris_runtime::{CatchUp, advance};

const PERIOD: Duration = Duration::from_millis(500);

fn at(base: Instant, millis: u64) -> Instant {
    base + Duration::from_millis(millis)
}

#[test]
fn on_time_runs_one_cycle() {
    let due = Instant::now();

    let plan = advance(due, PERIOD, due, CatchUp::All);

    assert_eq!(plan.cycles, 1);
    assert_eq!(plan.skipped, 0);
    assert_eq!(plan.next, at(due, 500));
}

/// Waking before the deadline is treated as waking on it, never as a reason to run twice.
#[test]
fn waking_early_runs_one_cycle() {
    let due = at(Instant::now(), 1_000);

    let early = due
        .checked_sub(Duration::from_millis(200))
        .expect("the base instant is far enough from the epoch");

    let plan = advance(due, PERIOD, early, CatchUp::All);

    assert_eq!(plan.cycles, 1);
    assert_eq!(plan.skipped, 0);
}

/// Late but inside the period: still one cycle, and the next deadline stays on the grid rather than
/// sliding by however late this one was.
#[test]
fn lateness_within_a_period_does_not_drift() {
    let due = Instant::now();

    let plan = advance(due, PERIOD, at(due, 499), CatchUp::All);

    assert_eq!(plan.cycles, 1);
    assert_eq!(plan.next, at(due, 500));
}

#[test]
fn catching_up_runs_every_owed_cycle() {
    let due = Instant::now();

    // 2.4 periods late: this cycle plus the two that came due meanwhile.
    let plan = advance(due, PERIOD, at(due, 1_200), CatchUp::All);

    assert_eq!(plan.cycles, 3);
    assert_eq!(plan.skipped, 0);
    assert_eq!(plan.next, at(due, 1_500));
}

#[test]
fn the_default_policy_drops_the_backlog() {
    let due = Instant::now();

    let plan = advance(due, PERIOD, at(due, 1_200), CatchUp::default());

    assert_eq!(plan.cycles, 1, "only the cycle that is due now");
    assert_eq!(plan.skipped, 2);
    assert_eq!(plan.next, at(due, 1_500), "still realigned to the grid");
}

#[test]
fn a_limited_policy_runs_part_of_the_backlog() {
    let due = Instant::now();

    let plan = advance(due, PERIOD, at(due, 2_600), CatchUp::AtMost(2));

    assert_eq!(plan.cycles, 3, "the due cycle plus two owed");
    assert_eq!(plan.skipped, 3, "five came due, two were run as catch-up");
    assert_eq!(plan.next, at(due, 3_000));
}

/// However far behind a shard falls, it comes back onto the grid in one step rather than working
/// through an unbounded backlog.
#[test]
fn a_long_stall_realigns_in_one_step() {
    let due = Instant::now();

    let plan = advance(due, PERIOD, at(due, 60_000), CatchUp::default());

    assert_eq!(plan.cycles, 1);
    assert_eq!(plan.skipped, 120);
    assert_eq!(plan.next, at(due, 60_500));
}

#[test]
fn a_limit_larger_than_the_backlog_runs_all_of_it() {
    let due = Instant::now();

    let plan = advance(due, PERIOD, at(due, 1_200), CatchUp::AtMost(99));

    assert_eq!(plan.cycles, 3);
    assert_eq!(plan.skipped, 0);
}

/// A zero period has no grid, so it must not divide by zero or spin forever on arithmetic.
#[test]
fn a_zero_period_is_survivable() {
    let due = Instant::now();
    let now = at(due, 10);

    let plan = advance(due, Duration::ZERO, now, CatchUp::All);

    assert_eq!(plan.cycles, 1);
    assert_eq!(plan.skipped, 0);
    assert_eq!(plan.next, now);
}
