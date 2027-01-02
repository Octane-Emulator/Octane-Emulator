//! The shard workers: the threads that own the rooms.

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use tracing::{debug, error, error_span, info, warn};

use crate::{CatchUp, Load, Next, Room, RoomId, Tick, schedule};

/// The largest number of workers a pool will start.
pub const MAX_WORKERS: usize = 64;

/// How a pool of shard workers is set up.
///
/// The defaults are the reference implementation's, so a hotel behaves the same unless it is told
/// otherwise. The one exception is [`ShardConfig::catch_up`]; see [`CatchUp`] for why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShardConfig {
    /// How many worker threads to start, `1..=`[`MAX_WORKERS`].
    pub workers: usize,
    /// How long between a room's cycles. 500 ms in the reference implementation.
    pub period: Duration,
    /// A cycle slower than this is reported. 250 ms in the reference implementation.
    pub slow_cycle: Duration,
    /// How long to stay quiet about one room after reporting a slow cycle for it.
    pub slow_report_interval: Duration,
    /// What to do about cycles that came due while the worker was busy.
    pub catch_up: CatchUp,
}

impl Default for ShardConfig {
    fn default() -> Self {
        Self {
            workers: default_workers(),
            period: Duration::from_millis(500),
            slow_cycle: Duration::from_millis(250),
            slow_report_interval: Duration::from_secs(30),
            catch_up: CatchUp::default(),
        }
    }
}

/// One worker per processor, at least 2 and at most 16, as the reference implementation does when
/// `room.cycle.workers` is left at 0.
#[must_use]
pub fn default_workers() -> usize {
    thread::available_parallelism()
        .map_or(2, std::num::NonZeroUsize::get)
        .clamp(2, 16)
}

/// Why a [`ShardConfig`] cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ShardConfigError {
    /// `workers` was zero or above [`MAX_WORKERS`].
    #[error("a pool needs 1 to {MAX_WORKERS} workers, not {workers}")]
    Workers {
        /// The value given.
        workers: usize,
    },
    /// `period` was zero, which would spin the workers.
    #[error("the cycle period must be longer than zero")]
    ZeroPeriod,
}

impl ShardConfig {
    /// Checks the configuration.
    ///
    /// # Errors
    ///
    /// [`ShardConfigError`] when the worker count or the period is out of range.
    pub const fn validate(&self) -> Result<(), ShardConfigError> {
        if self.workers == 0 || self.workers > MAX_WORKERS {
            return Err(ShardConfigError::Workers {
                workers: self.workers,
            });
        }
        if self.period.is_zero() {
            return Err(ShardConfigError::ZeroPeriod);
        }
        Ok(())
    }
}

/// Why a message could not be delivered to a room's shard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SendError {
    /// The worker that owns this room has stopped.
    #[error("the worker that owns room {room} has stopped")]
    WorkerGone {
        /// The room the message was for.
        room: RoomId,
    },
}

/// What a worker can be told to do.
enum Message<R: Room> {
    /// Take ownership of a room and start cycling it.
    Insert(Box<R>),
    /// Drop a room.
    Remove(RoomId),
    /// Hand a command to a room.
    Command(RoomId, R::Command),
    /// Say how each room is doing.
    Survey(Sender<Vec<Pulse>>),
    /// Finish the current cycle and stop.
    Shutdown,
}

/// A room a worker owns, with the bookkeeping the worker keeps about it.
struct Hosted<R> {
    room: R,
    cycles: u64,
    /// How long its last cycle took.
    took: Duration,
    last_slow_report: Option<Instant>,
}

/// How a room is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pulse {
    /// Which room.
    pub room: RoomId,
    /// The worker that owns it.
    pub worker: usize,
    /// How many cycles it has run.
    pub cycles: u64,
    /// How long the last of them took.
    pub took: Duration,
    /// How much there is in it.
    pub load: Load,
}

/// A set of worker threads, each owning the rooms whose ids map to it.
///
/// Dropping the pool stops the workers and waits for them, so a pool that goes out of scope does
/// not leave threads cycling rooms behind it.
#[derive(Debug)]
pub struct ShardPool<R: Room> {
    senders: Vec<Sender<Message<R>>>,
    workers: Vec<Option<JoinHandle<()>>>,
    config: ShardConfig,
}

impl<R: Room> ShardPool<R> {
    /// Starts the workers.
    ///
    /// # Errors
    ///
    /// [`ShardConfigError`] when the configuration is out of range.
    pub fn spawn(config: ShardConfig) -> Result<Self, ShardConfigError> {
        config.validate()?;

        let mut senders = Vec::with_capacity(config.workers);
        let mut workers = Vec::with_capacity(config.workers);

        for index in 0..config.workers {
            let (sender, inbox) = channel();
            let handle = thread::Builder::new()
                .name(format!("room-shard-{index}"))
                .spawn(move || run_worker(index, &inbox, config))
                .map_err(|_| ShardConfigError::Workers {
                    workers: config.workers,
                })?;
            senders.push(sender);
            workers.push(Some(handle));
        }

        info!(workers = config.workers, "room shards started");
        Ok(Self {
            senders,
            workers,
            config,
        })
    }

    /// The configuration the pool was started with.
    #[must_use]
    pub const fn config(&self) -> &ShardConfig {
        &self.config
    }

    /// How many workers the pool runs.
    #[must_use]
    pub const fn workers(&self) -> usize {
        self.senders.len()
    }

    /// Which worker owns a room.
    ///
    /// `room id mod worker count`, as the reference implementation's `workerOf` does, and like its
    /// `Math.floorMod` this is never negative — a negative room id is nonsense, but it must not put
    /// a room on no worker at all.
    #[must_use]
    pub fn worker_of(&self, room: RoomId) -> usize {
        let workers = i64::try_from(self.senders.len()).unwrap_or(1).max(1);
        let index = i64::from(room.get()).rem_euclid(workers);
        usize::try_from(index).unwrap_or(0)
    }

    /// Hands a room to the worker that owns its id.
    ///
    /// The room is moved: from here on it is reachable only from inside that worker.
    ///
    /// # Errors
    ///
    /// [`SendError::WorkerGone`] when that worker has stopped.
    pub fn insert(&self, room: R) -> Result<(), SendError> {
        let id = room.id();
        self.post(id, Message::Insert(Box::new(room)))
    }

    /// Drops a room, ending its cycles.
    ///
    /// # Errors
    ///
    /// [`SendError::WorkerGone`] when the worker that owns the room has stopped.
    pub fn remove(&self, room: RoomId) -> Result<(), SendError> {
        self.post(room, Message::Remove(room))
    }

    /// Sends a command to a room, applied at the top of its next cycle.
    ///
    /// Commands to one room keep the order they were sent in. A command for a room the shard does
    /// not hold is dropped, as a command for a room that has closed has nothing to act on.
    ///
    /// # Errors
    ///
    /// [`SendError::WorkerGone`] when the worker that owns the room has stopped.
    pub fn send(&self, room: RoomId, command: R::Command) -> Result<(), SendError> {
        self.post(room, Message::Command(room, command))
    }

    /// Asks how every room is doing. Each worker answers for the rooms it owns, once it gets to it, and there are no more
    /// answers when all of them have.
    ///
    /// Whoever asks waits for them, which is not for a thread that has something better to do.
    #[must_use]
    pub fn survey(&self) -> Receiver<Vec<Pulse>> {
        let (sender, answers) = channel();
        for worker in &self.senders {
            // One that has stopped has no rooms any more.
            drop(worker.send(Message::Survey(sender.clone())));
        }
        answers
    }

    fn post(&self, room: RoomId, message: Message<R>) -> Result<(), SendError> {
        let index = self.worker_of(room);
        let sender = self
            .senders
            .get(index)
            .ok_or(SendError::WorkerGone { room })?;
        sender
            .send(message)
            .map_err(|_| SendError::WorkerGone { room })
    }

    /// Stops the workers and waits for them to finish the cycle they are in. No room can be reached any more.
    ///
    /// Returns how many workers ended by panicking, which should always be zero: a room that
    /// panics is contained inside its cycle.
    #[must_use = "a non-zero count means a worker died in a way a room cycle should have contained"]
    pub fn shutdown(&mut self) -> usize {
        self.stop()
    }

    fn stop(&mut self) -> usize {
        for sender in &self.senders {
            // A worker that has already stopped cannot be told again, and does not need to be.
            drop(sender.send(Message::Shutdown));
        }
        let mut panicked = 0;
        for handle in self.workers.iter_mut().filter_map(Option::take) {
            if handle.join().is_err() {
                panicked += 1;
            }
        }
        panicked
    }
}

impl<R: Room> Drop for ShardPool<R> {
    fn drop(&mut self) {
        let panicked = self.stop();
        if panicked > 0 {
            error!(panicked, "shard workers ended by panicking");
        }
    }
}

/// One worker: owns its rooms, applies their commands and runs their cycles.
fn run_worker<R: Room>(index: usize, inbox: &Receiver<Message<R>>, config: ShardConfig) {
    // Worker-local, and therefore needing no synchronisation of any kind. The reference
    // implementation keeps the same bookkeeping in a `ConcurrentHashMap` because its workers share
    // one service; here the map cannot be reached from another thread.
    let mut rooms: HashMap<RoomId, Hosted<R>> = HashMap::new();
    // The rooms that have something to do before the next cycle, and how long after this one began.
    let mut early: HashMap<RoomId, Duration> = HashMap::new();
    let mut began = Instant::now();
    let mut due = began + config.period;

    loop {
        let first = early.values().min().map(|&after| began + after);
        let until = first.map_or(due, |first| first.min(due));
        let wait = until.saturating_duration_since(Instant::now());
        match inbox.recv_timeout(wait) {
            Ok(Message::Shutdown) | Err(RecvTimeoutError::Disconnected) => break,
            Ok(Message::Survey(answer)) => {
                let pulses = rooms.iter().map(|(&room, hosted)| Pulse {
                    room,
                    worker: index,
                    cycles: hosted.cycles,
                    took: hosted.took,
                    load: hosted.room.load(),
                });
                // Whoever asked may have given up.
                drop(answer.send(pulses.collect()));
            }
            Ok(message) => {
                let touched = apply_message(&mut rooms, message, began);
                note_due(&rooms, &mut early, touched);
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
        wake_early(&mut rooms, &mut early, began);

        // A steady stream of commands must not starve the cycle, so the deadline is checked after
        // every message as well as when the wait times out.
        if Instant::now() >= due {
            due = run_due_cycles(index, &mut rooms, due, config);
            began = due.checked_sub(config.period).unwrap_or(began);
            early.clear();
            for (id, hosted) in &rooms {
                early.extend(hosted.room.due().map(|after| (*id, after)));
            }
        }
    }

    info!(worker = index, rooms = rooms.len(), "room shard stopped");
}

/// Notes when a room has something to do next, if that is before the next cycle.
fn note_due<R: Room>(
    rooms: &HashMap<RoomId, Hosted<R>>,
    early: &mut HashMap<RoomId, Duration>,
    id: Option<RoomId>,
) {
    let Some(id) = id else { return };
    match rooms.get(&id).and_then(|hosted| hosted.room.due()) {
        Some(after) => early.insert(id, after),
        None => early.remove(&id),
    };
}

/// Lets each room that has something to do by now do it.
fn wake_early<R: Room>(
    rooms: &mut HashMap<RoomId, Hosted<R>>,
    early: &mut HashMap<RoomId, Duration>,
    began: Instant,
) {
    let into_cycle = began.elapsed();
    let ready = early.iter().filter(|&(_, &after)| after <= into_cycle);
    let ready: Vec<RoomId> = ready.map(|(&id, _)| id).collect();
    for id in ready {
        if let Some(hosted) = rooms.get_mut(&id)
            && guard(id, "wake", || hosted.room.reach(into_cycle)).is_err()
        {
            rooms.remove(&id);
        }
        note_due(rooms, early, Some(id));
    }
}

/// Does what a worker is told to. Gives back which room it was about.
fn apply_message<R: Room>(
    rooms: &mut HashMap<RoomId, Hosted<R>>,
    message: Message<R>,
    began: Instant,
) -> Option<RoomId> {
    match message {
        Message::Insert(room) => {
            let id = room.id();
            rooms.insert(
                id,
                Hosted {
                    room: *room,
                    cycles: 0,
                    took: Duration::ZERO,
                    last_slow_report: None,
                },
            );
            Some(id)
        }
        Message::Remove(id) => {
            rooms.remove(&id);
            Some(id)
        }
        Message::Command(id, command) => {
            if let Some(hosted) = rooms.get_mut(&id)
                && guard(id, "command", || {
                    hosted.room.reach(began.elapsed());
                    hosted.room.apply(command);
                })
                .is_err()
            {
                rooms.remove(&id);
            }
            Some(id)
        }
        // Handled by the loop itself.
        Message::Survey(_) | Message::Shutdown => None,
    }
}

/// Runs every cycle that has come due, and returns the next deadline.
fn run_due_cycles<R: Room>(
    worker: usize,
    rooms: &mut HashMap<RoomId, Hosted<R>>,
    due: Instant,
    config: ShardConfig,
) -> Instant {
    let plan = schedule::advance(due, config.period, Instant::now(), config.catch_up);
    if plan.skipped > 0 {
        warn!(
            worker,
            skipped = plan.skipped,
            "shard fell behind and dropped cycles"
        );
    }

    let mut failed = Vec::new();
    let mut closed = Vec::new();
    for (id, hosted) in rooms.iter_mut() {
        let started = Instant::now();
        let mut outcome = Ok(Next::Run);

        for cycle in 0..plan.cycles {
            let tick = Tick {
                count: hosted.cycles,
                skipped: if cycle == 0 { plan.skipped } else { 0 },
            };
            outcome = guard(*id, "cycle", || hosted.room.tick(tick));
            if outcome != Ok(Next::Run) {
                break;
            }
            hosted.cycles = hosted.cycles.saturating_add(1);
        }

        match outcome {
            Ok(Next::Run) => {}
            Ok(Next::Close) => closed.push(*id),
            Err(Panicked) => {
                failed.push(*id);
                continue;
            }
        }

        let took = started.elapsed();
        hosted.took = took;
        if took > config.slow_cycle && should_report(hosted, started, config.slow_report_interval) {
            warn!(worker, room = %id, took_ms = took.as_millis(), "slow room cycle");
        }
    }

    // A room that panicked is dropped rather than cycled again: unwinding left it part-updated, and
    // the reference implementation's choice to keep cycling it is not one worth reproducing.
    for id in failed {
        error!(worker, room = %id, "room dropped after it panicked");
        rooms.remove(&id);
    }
    for id in closed {
        debug!(worker, room = %id, "room closed");
        rooms.remove(&id);
    }

    plan.next
}

/// True when this room's slow cycle should be reported rather than suppressed.
fn should_report<R>(hosted: &mut Hosted<R>, now: Instant, interval: Duration) -> bool {
    let quiet = hosted
        .last_slow_report
        .is_some_and(|last| now.duration_since(last) < interval);
    if quiet {
        return false;
    }
    hosted.last_slow_report = Some(now);
    true
}

/// A room panicked. What it panicked with has been logged by then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Panicked;

/// Runs `body`, containing a panic instead of letting it reach the worker loop.
///
/// This is the counterpart of the reference implementation's `catch (Throwable)` around a room
/// cycle: one room must not be able to stop the rooms beside it, let alone the hotel.
fn guard<T>(room: RoomId, what: &str, body: impl FnOnce() -> T) -> Result<T, Panicked> {
    let room_span = error_span!("room", id = %room);
    catch_unwind(AssertUnwindSafe(|| room_span.in_scope(body))).map_err(|_| {
        error!(room = %room, what, "room panicked");
        Panicked
    })
}
