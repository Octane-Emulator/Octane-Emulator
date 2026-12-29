//! The shard pool: routing, ownership, command order, and containment of a room that panics.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use polaris_runtime::{
    CatchUp, MAX_WORKERS, Next, Room, RoomId, ShardConfig, ShardConfigError, ShardPool, Tick,
};

/// What a test room reports it was asked to do.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Event {
    Applied(i32, String),
    Ticked(i32, u64),
}

type Log = Arc<Mutex<Vec<Event>>>;

fn log() -> Log {
    Arc::new(Mutex::new(Vec::new()))
}

/// Reads the log, tolerating a poisoned lock — one test deliberately panics a room.
fn events(log: &Log) -> Vec<Event> {
    log.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

/// A room that records what happens to it, and can be told to panic.
struct Recorder {
    id: RoomId,
    log: Log,
    panic_on_tick: bool,
    /// The cycle after which the room asks to be closed.
    close_after: Option<u64>,
}

impl Recorder {
    fn new(id: i32, log: &Log) -> Self {
        Self {
            id: RoomId::new(id),
            log: Arc::clone(log),
            panic_on_tick: false,
            close_after: None,
        }
    }

    fn panicking(id: i32, log: &Log) -> Self {
        Self {
            panic_on_tick: true,
            ..Self::new(id, log)
        }
    }

    fn closing_after(cycles: u64, id: i32, log: &Log) -> Self {
        Self {
            close_after: Some(cycles),
            ..Self::new(id, log)
        }
    }

    fn record(&self, event: Event) {
        self.log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(event);
    }
}

impl Room for Recorder {
    type Command = String;

    fn id(&self) -> RoomId {
        self.id
    }

    fn apply(&mut self, command: Self::Command) {
        self.record(Event::Applied(self.id.get(), command));
    }

    fn tick(&mut self, tick: Tick) -> Next {
        // Recorded before panicking, so the lock is never held across the unwind.
        self.record(Event::Ticked(self.id.get(), tick.count));
        assert!(!self.panic_on_tick, "this room panics on purpose");
        match self.close_after {
            Some(last) if tick.count >= last => Next::Close,
            _ => Next::Run,
        }
    }
}

/// A configuration that cycles fast enough for a test to watch.
fn brisk(workers: usize) -> ShardConfig {
    ShardConfig {
        workers,
        period: Duration::from_millis(15),
        slow_cycle: Duration::from_secs(60),
        catch_up: CatchUp::All,
        ..ShardConfig::default()
    }
}

/// Waits up to a second for `condition`, polling the log.
fn wait_until(log: &Log, what: &str, condition: impl Fn(&[Event]) -> bool) -> Vec<Event> {
    let deadline = Instant::now() + Duration::from_secs(1);
    loop {
        let seen = events(log);
        if condition(&seen) {
            return seen;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for {what}: {seen:?}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn ticks_of(seen: &[Event], room: i32) -> usize {
    seen.iter()
        .filter(|event| matches!(event, Event::Ticked(id, _) if *id == room))
        .count()
}

#[test]
fn routes_a_room_to_the_worker_its_id_selects() {
    let mut pool: ShardPool<Recorder> = ShardPool::spawn(brisk(4)).unwrap();

    assert_eq!(pool.workers(), 4);
    assert_eq!(pool.worker_of(RoomId::new(0)), 0);
    assert_eq!(pool.worker_of(RoomId::new(5)), 1);
    assert_eq!(pool.worker_of(RoomId::new(7)), 3);
    assert_eq!(pool.worker_of(RoomId::new(8)), 0);

    assert_eq!(pool.shutdown(), 0);
}

/// `Math.floorMod` in the reference implementation: a negative id still lands on a real worker.
#[test]
fn a_negative_room_id_still_lands_on_a_worker() {
    let mut pool: ShardPool<Recorder> = ShardPool::spawn(brisk(4)).unwrap();

    for id in -10..0 {
        let worker = pool.worker_of(RoomId::new(id));
        assert!(worker < 4, "id {id} routed to worker {worker}");
    }

    assert_eq!(pool.shutdown(), 0);
}

#[test]
fn refuses_an_impossible_configuration() {
    let none = ShardConfig {
        workers: 0,
        ..ShardConfig::default()
    };
    assert_eq!(
        ShardPool::<Recorder>::spawn(none).map(|_| ()).unwrap_err(),
        ShardConfigError::Workers { workers: 0 }
    );

    let too_many = ShardConfig {
        workers: MAX_WORKERS + 1,
        ..ShardConfig::default()
    };
    assert_eq!(
        ShardPool::<Recorder>::spawn(too_many)
            .map(|_| ())
            .unwrap_err(),
        ShardConfigError::Workers {
            workers: MAX_WORKERS + 1
        }
    );

    let frozen = ShardConfig {
        period: Duration::ZERO,
        ..ShardConfig::default()
    };
    assert_eq!(
        ShardPool::<Recorder>::spawn(frozen)
            .map(|_| ())
            .unwrap_err(),
        ShardConfigError::ZeroPeriod
    );
}

#[test]
fn cycles_a_room_it_owns() {
    let log = log();
    let mut pool = ShardPool::spawn(brisk(1)).unwrap();
    pool.insert(Recorder::new(1, &log)).unwrap();

    let seen = wait_until(&log, "three cycles", |seen| ticks_of(seen, 1) >= 3);

    // The cycle counter starts at zero and rises by one.
    assert_eq!(seen.first(), Some(&Event::Ticked(1, 0)));
    assert!(seen.contains(&Event::Ticked(1, 1)));
    assert_eq!(pool.shutdown(), 0);
}

#[test]
fn delivers_commands_to_a_room_in_order() {
    let log = log();
    let mut pool = ShardPool::spawn(brisk(1)).unwrap();
    pool.insert(Recorder::new(1, &log)).unwrap();

    for n in 0..5 {
        pool.send(RoomId::new(1), format!("command-{n}")).unwrap();
    }

    let seen = wait_until(&log, "five commands", |seen| {
        seen.iter()
            .filter(|event| matches!(event, Event::Applied(..)))
            .count()
            >= 5
    });

    let applied: Vec<_> = seen
        .iter()
        .filter_map(|event| match event {
            Event::Applied(_, command) => Some(command.as_str()),
            Event::Ticked(..) => None,
        })
        .collect();
    assert_eq!(
        applied,
        [
            "command-0",
            "command-1",
            "command-2",
            "command-3",
            "command-4"
        ]
    );
    assert_eq!(pool.shutdown(), 0);
}

#[test]
fn a_removed_room_stops_cycling() {
    let log = log();
    let mut pool = ShardPool::spawn(brisk(1)).unwrap();
    pool.insert(Recorder::new(1, &log)).unwrap();
    wait_until(&log, "the room to start", |seen| ticks_of(seen, 1) >= 1);

    pool.remove(RoomId::new(1)).unwrap();
    std::thread::sleep(Duration::from_millis(40));
    let after_removal = ticks_of(&events(&log), 1);
    std::thread::sleep(Duration::from_millis(60));

    assert_eq!(
        ticks_of(&events(&log), 1),
        after_removal,
        "a removed room kept cycling"
    );
    assert_eq!(pool.shutdown(), 0);
}

/// A room says for itself when it is done. The room beside it, on the same worker, keeps going, and
/// the shard hands the closed one nothing more.
#[test]
fn a_room_that_asks_to_close_is_dropped() {
    let log = log();
    let mut pool = ShardPool::spawn(brisk(1)).unwrap();
    pool.insert(Recorder::closing_after(1, 1, &log)).unwrap();
    pool.insert(Recorder::new(2, &log)).unwrap();

    wait_until(&log, "the other room to keep going", |seen| {
        ticks_of(seen, 2) >= 4
    });
    pool.send(RoomId::new(1), "too late".to_owned()).unwrap();
    pool.send(RoomId::new(2), "still here".to_owned()).unwrap();
    let seen = wait_until(&log, "the command", |seen| {
        seen.iter().any(|event| matches!(event, Event::Applied(..)))
    });

    assert_eq!(
        ticks_of(&seen, 1),
        2,
        "it ran the cycle it closed in and no more"
    );
    assert!(!seen.contains(&Event::Applied(1, "too late".to_owned())));
    assert_eq!(pool.shutdown(), 0);
}

/// A command for a room that has closed has nothing to act on, and must not be an error the caller
/// has to handle or a reason to stop the worker.
#[test]
fn a_command_for_an_unknown_room_is_dropped() {
    let log = log();
    let mut pool: ShardPool<Recorder> = ShardPool::spawn(brisk(1)).unwrap();

    pool.send(RoomId::new(404), "into the void".to_owned())
        .unwrap();
    pool.insert(Recorder::new(1, &log)).unwrap();

    wait_until(&log, "the worker to still be alive", |seen| {
        ticks_of(seen, 1) >= 2
    });
    assert_eq!(pool.shutdown(), 0);
}

/// The containment guarantee. Both rooms are on one worker, so if a panic were not contained the
/// surviving room would stop cycling with it.
///
/// This test deliberately panics a room, so the test output carries one panic message from the
/// `room-shard-0` thread. That is the behaviour under test, not a failure.
#[test]
fn a_room_that_panics_does_not_stop_the_room_beside_it() {
    let log = log();
    let mut pool = ShardPool::spawn(brisk(1)).unwrap();
    pool.insert(Recorder::panicking(1, &log)).unwrap();
    pool.insert(Recorder::new(2, &log)).unwrap();

    wait_until(&log, "the healthy room to keep going", |seen| {
        ticks_of(seen, 2) >= 4
    });

    let seen = events(&log);
    assert_eq!(
        ticks_of(&seen, 1),
        1,
        "the panicking room should be dropped after its first cycle"
    );
    assert!(
        ticks_of(&seen, 2) >= 4,
        "the room beside it should be unaffected"
    );
    assert_eq!(
        pool.shutdown(),
        0,
        "the worker itself must survive the room's panic"
    );
}

/// Dropping the pool must not leave threads cycling rooms behind it.
#[test]
fn dropping_the_pool_stops_the_workers() {
    let log = log();
    {
        let pool = ShardPool::spawn(brisk(2)).unwrap();
        pool.insert(Recorder::new(1, &log)).unwrap();
        wait_until(&log, "the room to start", |seen| ticks_of(seen, 1) >= 1);
    }

    let after_drop = ticks_of(&events(&log), 1);
    std::thread::sleep(Duration::from_millis(60));

    assert_eq!(
        ticks_of(&events(&log), 1),
        after_drop,
        "a worker kept cycling after the pool was dropped"
    );
}

#[test]
fn reports_the_configuration_it_runs() {
    let config = brisk(3);
    let mut pool: ShardPool<Recorder> = ShardPool::spawn(config).unwrap();

    assert_eq!(pool.config().workers, 3);
    assert_eq!(pool.config().period, Duration::from_millis(15));
    assert_eq!(pool.shutdown(), 0);
}

/// A room that has something to do between its cycles once it has been told to.
struct Prompt {
    log: Log,
    /// How long after the cycle began it has something to do.
    due: Option<Duration>,
    panics: bool,
}

impl Room for Prompt {
    type Command = Duration;

    fn id(&self) -> RoomId {
        RoomId::new(1)
    }

    fn reach(&mut self, into_cycle: Duration) {
        if self.due.is_some_and(|due| due <= into_cycle) {
            self.due = None;
            let done = Event::Applied(1, "done".to_owned());
            self.log
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(done);
            assert!(!self.panics, "this room panics on purpose");
        }
    }

    fn due(&self) -> Option<Duration> {
        self.due
    }

    fn apply(&mut self, due: Self::Command) {
        self.due = Some(due);
    }

    fn tick(&mut self, tick: Tick) -> Next {
        let mut log = self
            .log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        log.push(Event::Ticked(1, tick.count));
        Next::Run
    }
}

/// A worker with one such room, whose cycles are so far apart that a test sees none but the first.
fn prompt(panics: bool) -> (ShardPool<Prompt>, Log) {
    let log = log();
    let pool = ShardPool::spawn(ShardConfig {
        period: Duration::from_secs(30),
        ..brisk(1)
    })
    .unwrap();
    pool.insert(Prompt {
        log: Arc::clone(&log),
        due: None,
        panics,
    })
    .unwrap();
    (pool, log)
}

#[test]
fn a_room_is_woken_between_its_cycles_for_what_is_due_then() {
    let (mut pool, log) = prompt(false);
    let asked = Instant::now();
    pool.send(RoomId::new(1), Duration::from_millis(60))
        .unwrap();
    let done = Event::Applied(1, "done".to_owned());
    let seen = wait_until(&log, "what was due", |seen| seen.contains(&done));
    assert_eq!(seen, [done], "and no cycle has begun for it");
    assert!(asked.elapsed() < Duration::from_secs(1));
    assert_eq!(pool.shutdown(), 0);
}

#[test]
fn a_room_that_panics_when_it_is_woken_is_removed() {
    let (mut pool, log) = prompt(true);
    pool.send(RoomId::new(1), Duration::ZERO).unwrap();
    wait_until(&log, "what was due", |seen| !seen.is_empty());
    // It is gone, so nobody does this any more.
    pool.send(RoomId::new(1), Duration::ZERO).unwrap();
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(events(&log).len(), 1);
    assert_eq!(pool.shutdown(), 0);
}

#[test]
fn a_survey_tells_how_every_room_is_doing() {
    let log = log();
    let pool: ShardPool<Recorder> = ShardPool::spawn(brisk(2)).unwrap();
    for id in 1..=3 {
        pool.insert(Recorder::new(id, &log)).unwrap();
    }
    wait_until(&log, "every room has run a cycle", |seen| {
        (1..=3).all(|id| seen.contains(&Event::Ticked(id, 1)))
    });

    let mut pulses: Vec<_> = pool.survey().into_iter().flatten().collect();
    pulses.sort_by_key(|pulse| pulse.room.get());
    let told: Vec<_> = pulses
        .iter()
        .map(|pulse| (pulse.room.get(), pulse.worker))
        .collect();
    assert_eq!(told, [(1, 1), (2, 0), (3, 1)]);
    assert!(pulses.iter().all(|pulse| pulse.cycles > 0));
}
