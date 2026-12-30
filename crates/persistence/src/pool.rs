//! The connections themselves: who has one, who waits for one, and which are not worth keeping.
//!
//! The driver has a pool of its own, which keeps every connection it ever made and cannot be told to give one up. A hotel that
//! was busy for an evening would hold on to all of them for good, and nobody would hear of one that is never given back. So this
//! one does what the reference implementation's does: a connection that nobody has needed for a while is closed as long as
//! enough are left, one that is old is closed as soon as nobody has it, and whoever keeps one for too long is reported.

use std::collections::HashMap;
use std::ops::{Deref, DerefMut};
use std::panic::Location;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

use mysql::prelude::{AsStatement, Queryable};
use mysql::{Binary, Conn, DriverError, Error, Opts, Params, QueryResult, Statement, Text};

use crate::database::{PoolSizes, PoolUse};

/// How often it is looked whether anything is to be done, unless something is meant to happen sooner.
const ROUND: Duration = Duration::from_secs(1);
/// The shortest that can be.
const SHORTEST: Duration = Duration::from_millis(10);

/// How long connections are kept, and lent. `None` is for ever.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lifetimes {
    /// How long one may be of no use to anybody, if more are there than have to be.
    pub idle: Option<Duration>,
    /// How old one gets.
    pub oldest: Option<Duration>,
    /// How long somebody may have one before that is reported.
    pub lent: Option<Duration>,
}

/// The reference implementation's.
impl Default for Lifetimes {
    fn default() -> Self {
        Self {
            idle: Some(Duration::from_secs(600)),
            oldest: Some(Duration::from_secs(1800)),
            lent: Some(Duration::from_secs(20)),
        }
    }
}

impl Lifetimes {
    /// How long to leave between two looks.
    fn round(self) -> Duration {
        let limits = [self.idle, self.oldest, self.lent].into_iter().flatten();
        let soonest = limits.min().and_then(|limit| limit.checked_div(2));
        soonest.unwrap_or(ROUND).clamp(SHORTEST, ROUND)
    }

    fn is_old(self, made: Instant) -> bool {
        self.oldest.is_some_and(|oldest| made.elapsed() >= oldest)
    }
}

/// A connection nobody has.
struct Idle {
    conn: Conn,
    made: Instant,
    since: Instant,
}

/// A connection somebody has.
struct Lent {
    since: Instant,
    thread: String,
    place: &'static Location<'static>,
    is_reported: bool,
}

#[derive(Default)]
struct State {
    /// The one that was used last is the last, and the first to be used again, so that the others are left alone if they are
    /// not needed.
    idle: Vec<Idle>,
    /// How many there are, with those that are lent and being made.
    open: usize,
    lent: HashMap<u64, Lent>,
    next: u64,
}

/// All of the connections to one database.
pub(crate) struct Pool {
    opts: Opts,
    sizes: PoolSizes,
    waits: Duration,
    lifetimes: Lifetimes,
    state: Mutex<State>,
    freed: Condvar,
    waiting: AtomicUsize,
}

impl std::fmt::Debug for Pool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Pool").field(&self.now()).finish()
    }
}

impl Pool {
    /// Makes as many as there have to be, and looks after them for as long as the pool is there.
    pub(crate) fn open(
        opts: Opts,
        sizes: PoolSizes,
        waits: Duration,
        lifetimes: Lifetimes,
    ) -> Result<Arc<Self>, Error> {
        let pool = Arc::new(Self {
            opts,
            sizes,
            waits,
            lifetimes,
            state: Mutex::default(),
            freed: Condvar::new(),
            waiting: AtomicUsize::new(0),
        });
        for _ in 0..sizes.idle {
            pool.add()?;
        }
        let (watched, round) = (Arc::downgrade(&pool), lifetimes.round());
        let keeper = std::thread::Builder::new().name("database-pool".to_owned());
        if let Err(error) = keeper.spawn(move || look_after(&watched, round)) {
            tracing::warn!(%error, "nobody closes connections to the database that are not needed");
        }
        Ok(pool)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Makes one more, for whoever needs one next.
    fn add(&self) -> Result<(), Error> {
        let conn = Conn::new(self.opts.clone())?;
        let now = Instant::now();
        let mut state = self.state();
        state.open = state.open.saturating_add(1);
        state.idle.push(Idle {
            conn,
            made: now,
            since: now,
        });
        drop(state);
        self.freed.notify_one();
        Ok(())
    }

    /// There is one less, and so room for another.
    fn is_gone(&self) {
        let mut state = self.state();
        state.open = state.open.saturating_sub(1);
        drop(state);
        self.freed.notify_one();
    }

    /// Lends one, and waits for it as long as anybody waits.
    pub(crate) fn take(
        self: &Arc<Self>,
        place: &'static Location<'static>,
    ) -> Result<PooledConn, Error> {
        self.waiting.fetch_add(1, Ordering::Relaxed);
        let taken = self.find();
        self.waiting.fetch_sub(1, Ordering::Relaxed);
        let (conn, made) = taken?;
        let lent = Lent {
            since: Instant::now(),
            thread: std::thread::current()
                .name()
                .unwrap_or("unknown")
                .to_owned(),
            place,
            is_reported: false,
        };
        let mut state = self.state();
        let number = state.next;
        state.next = number.wrapping_add(1);
        state.lent.insert(number, lent);
        drop(state);
        Ok(PooledConn {
            conn: Some(conn),
            made,
            number,
            pool: Arc::clone(self),
        })
    }

    /// One that works, with when it was made.
    fn find(&self) -> Result<(Conn, Instant), Error> {
        let begun = Instant::now();
        loop {
            let Some(mut idle) = self.wait(begun)? else {
                let conn = Conn::new(self.opts.clone()).inspect_err(|_| self.is_gone())?;
                return Ok((conn, Instant::now()));
            };
            // The server may have closed it meanwhile.
            if !self.lifetimes.is_old(idle.made) && idle.conn.ping().is_ok() {
                return Ok((idle.conn, idle.made));
            }
            self.is_gone();
        }
    }

    /// One nobody has, or `None` if another may be made, which is counted already.
    fn wait(&self, begun: Instant) -> Result<Option<Idle>, Error> {
        let mut state = self.state();
        loop {
            if let Some(idle) = state.idle.pop() {
                return Ok(Some(idle));
            }
            if state.open < self.sizes.maximum {
                state.open = state.open.saturating_add(1);
                return Ok(None);
            }
            let left = self.waits.saturating_sub(begun.elapsed());
            if left.is_zero() {
                return Err(DriverError::Timeout.into());
            }
            let woken = self.freed.wait_timeout(state, left);
            state = woken.unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    fn give_back(&self, number: u64, conn: Conn, made: Instant) {
        let is_old = self.lifetimes.is_old(made);
        let mut state = self.state();
        let lent = state.lent.remove(&number);
        let mut conn = Some(conn);
        if is_old {
            state.open = state.open.saturating_sub(1);
        } else if let Some(conn) = conn.take() {
            state.idle.push(Idle {
                conn,
                made,
                since: Instant::now(),
            });
        }
        drop(state);
        self.freed.notify_one();
        // Only now, as the server is told that it is over.
        drop(conn);
        if let Some(lent) = lent.filter(|lent| lent.is_reported) {
            tracing::info!(
                held_ms = lent.since.elapsed().as_millis(),
                place = %lent.place,
                "a connection to the database that was kept for long has come back"
            );
        }
    }

    pub(crate) fn now(&self) -> PoolUse {
        let state = self.state();
        PoolUse {
            active: state.lent.len(),
            open: state.open,
            waiting: self.waiting.load(Ordering::Relaxed),
            maximum: self.sizes.maximum,
        }
    }

    /// Closes what is not to be kept, sees to it that there are enough, and reports who has had one for too long.
    fn tidy(&self) {
        let (over, late) = {
            let mut state = self.state();
            (self.over(&mut state), self.late(&mut state))
        };
        drop(over);
        for (thread, place, held) in late {
            tracing::warn!(
                thread,
                %place,
                held_ms = held.as_millis(),
                "somebody has kept a connection to the database for long"
            );
        }
        while self.state().open < self.sizes.idle {
            if let Err(error) = self.add() {
                // Whoever needs one is told of it.
                tracing::debug!(%error, "no connection to the database could be made ahead");
                break;
            }
        }
    }

    /// Takes those out that are old, and those nobody has needed if more are there than have to be.
    fn over(&self, state: &mut State) -> Vec<Idle> {
        let lifetimes = self.lifetimes;
        let mut spare = state.open.saturating_sub(self.sizes.idle);
        let over: Vec<Idle> = state
            .idle
            .extract_if(.., |idle| {
                let is_unused = lifetimes
                    .idle
                    .is_some_and(|most| idle.since.elapsed() >= most);
                let is_over = lifetimes.is_old(idle.made) || (is_unused && spare > 0);
                spare = spare.saturating_sub(usize::from(is_over));
                is_over
            })
            .collect();
        state.open = state.open.saturating_sub(over.len());
        over
    }

    fn late(&self, state: &mut State) -> Vec<(String, &'static Location<'static>, Duration)> {
        let Some(most) = self.lifetimes.lent else {
            return Vec::new();
        };
        let late = state.lent.values_mut().filter_map(|lent| {
            let held = lent.since.elapsed();
            let is_late = held >= most && !lent.is_reported;
            lent.is_reported |= is_late;
            is_late.then(|| (lent.thread.clone(), lent.place, held))
        });
        late.collect()
    }
}

/// Tidies up once a round, until the pool is gone.
fn look_after(pool: &Weak<Pool>, round: Duration) {
    while let Some(pool) = pool.upgrade() {
        pool.tidy();
        drop(pool);
        std::thread::sleep(round);
    }
}

/// A connection somebody has. It goes back when this is dropped.
#[derive(Debug)]
pub struct PooledConn {
    /// There until it is dropped.
    conn: Option<Conn>,
    made: Instant,
    number: u64,
    pool: Arc<Pool>,
}

impl Deref for PooledConn {
    type Target = Conn;

    #[expect(
        clippy::expect_used,
        reason = "it is only taken out when this is dropped"
    )]
    fn deref(&self) -> &Conn {
        self.conn.as_ref().expect("a connection that is lent")
    }
}

impl DerefMut for PooledConn {
    #[expect(
        clippy::expect_used,
        reason = "it is only taken out when this is dropped"
    )]
    fn deref_mut(&mut self) -> &mut Conn {
        self.conn.as_mut().expect("a connection that is lent")
    }
}

impl Drop for PooledConn {
    fn drop(&mut self) {
        if let Some(conn) = self.conn.take() {
            self.pool.give_back(self.number, conn, self.made);
        }
    }
}

impl Queryable for PooledConn {
    fn query_iter<Q: AsRef<str>>(
        &mut self,
        query: Q,
    ) -> Result<QueryResult<'_, '_, '_, Text>, Error> {
        (**self).query_iter(query)
    }

    fn prep<Q: AsRef<str>>(&mut self, query: Q) -> Result<Statement, Error> {
        (**self).prep(query)
    }

    fn close(&mut self, statement: Statement) -> Result<(), Error> {
        (**self).close(statement)
    }

    fn exec_iter<S, P>(
        &mut self,
        statement: S,
        params: P,
    ) -> Result<QueryResult<'_, '_, '_, Binary>, Error>
    where
        S: AsStatement,
        P: Into<Params>,
    {
        (**self).exec_iter(statement, params)
    }

    fn exec_batch<S, P, I>(&mut self, statement: S, params: I) -> Result<(), Error>
    where
        Self: Sized,
        S: AsStatement,
        P: Into<Params>,
        I: IntoIterator<Item = P>,
    {
        (**self).exec_batch(statement, params)
    }
}
