//! The connection pool the hotel reads and writes through.
//!
//! # This pool blocks, and that is on purpose
//!
//! A query here waits for the server. The game core is synchronous for its own reasons — a room
//! cycle is work on state one thread owns — and a blocking driver fits that without making every
//! call site that touches the database `async`.
//!
//! The price is a rule that has to be kept: **a query must never run on a room's shard worker**. A
//! worker owns dozens of rooms and cycles them every 500 ms; a query that takes 40 ms on it has
//! stopped all of them for 40 ms, and one that waits on a lock has stopped them until it does not.
//! Work that needs the database runs elsewhere and reaches the room as a command, the same way a
//! packet does. The reference implementation keeps the same rule with a separate execution group
//! for anything blocking.

use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use crate::slow::{self, Slowness};

use mysql::prelude::{FromRow, Queryable};
use mysql::{
    Binary, Conn, OptsBuilder, Params, Pool, PoolConstraints, PoolOpts, PooledConn, QueryResult,
    SslOpts, Transaction, TxOpts,
};

/// How many connections the pool holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoolSizes {
    /// How many connections are kept open when the hotel is quiet.
    pub idle: usize,
    /// How many connections may exist at once.
    pub maximum: usize,
}

impl Default for PoolSizes {
    fn default() -> Self {
        Self {
            idle: 10,
            maximum: 50,
        }
    }
}

/// Whether what goes to the database and back is encrypted, and how sure one is of who is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tls {
    /// Anybody on the way can read it.
    #[default]
    Off,
    /// It is encrypted, for whoever is there.
    Trust,
    /// Whoever is there has a certificate of somebody who is trusted.
    KnownIssuer,
    /// That certificate is for this host.
    KnownHost,
}

/// What a transaction sees of what others do meanwhile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Isolation {
    /// Whatever the server is set to.
    Usual,
    /// What they are still doing as well.
    Uncommitted,
    /// What they have done. A row can be read, and then be read once more to change it. `MariaDB` refuses that from 11.6 on
    /// with the next one, if somebody else has changed it in between.
    #[default]
    Committed,
    /// Nothing.
    Repeatable,
    /// Nothing, and nobody changes what it has read.
    Serializable,
}

impl Isolation {
    const fn statement(self) -> Option<&'static str> {
        Some(match self {
            Self::Usual => return None,
            Self::Uncommitted => "SET SESSION TRANSACTION ISOLATION LEVEL READ UNCOMMITTED",
            Self::Committed => "SET SESSION TRANSACTION ISOLATION LEVEL READ COMMITTED",
            Self::Repeatable => "SET SESSION TRANSACTION ISOLATION LEVEL REPEATABLE READ",
            Self::Serializable => "SET SESSION TRANSACTION ISOLATION LEVEL SERIALIZABLE",
        })
    }
}

/// Where the database is and how to talk to it.
///
/// The defaults are the reference implementation's: fifty connections at most, ten kept idle, ten
/// seconds to connect, thirty for a query, five hundred prepared statements cached.
#[derive(Debug, Clone)]
pub struct DatabaseConfig {
    /// The host it is on.
    pub host: String,
    /// The port it listens on.
    pub port: u16,
    /// The user to connect as.
    pub user: String,
    /// That user's password.
    pub password: String,
    /// The database to use.
    pub database: String,
    /// How many connections to hold.
    pub pool: PoolSizes,
    /// How long to wait for a connection to be made.
    pub connect_timeout: Duration,
    /// How long to wait on a query before giving up.
    pub socket_timeout: Duration,
    /// How many prepared statements to keep per connection.
    pub statement_cache: usize,
    /// Whether it is encrypted.
    pub tls: Tls,
    /// A file with the certificates that are trusted, beside those everybody trusts.
    pub trusts: Option<PathBuf>,
    /// How long to wait for a connection when all are being used.
    pub waits: Duration,
    /// What a transaction sees of others.
    pub isolation: Isolation,
    /// Which statements are reported for being slow, if any are.
    pub slowness: Option<Slowness>,
}

impl DatabaseConfig {
    fn ssl(&self) -> Option<SslOpts> {
        let certificates = self.trusts.clone().map(Cow::Owned);
        let opts = SslOpts::default().with_root_cert_path(certificates);
        match self.tls {
            Tls::Off => None,
            Tls::Trust => Some(
                opts.with_danger_accept_invalid_certs(true)
                    .with_danger_skip_domain_validation(true),
            ),
            Tls::KnownIssuer => Some(opts.with_danger_skip_domain_validation(true)),
            Tls::KnownHost => Some(opts),
        }
    }
}

impl Default for DatabaseConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_owned(),
            port: 3306,
            user: String::new(),
            password: String::new(),
            database: String::new(),
            pool: PoolSizes::default(),
            connect_timeout: Duration::from_secs(10),
            socket_timeout: Duration::from_secs(30),
            statement_cache: 500,
            tls: Tls::Off,
            trusts: None,
            waits: Duration::from_secs(10),
            isolation: Isolation::default(),
            slowness: Some(Slowness::default()),
        }
    }
}

/// Why the database could not be reached or used.
#[derive(Debug, thiserror::Error)]
pub enum DatabaseError {
    /// The pool sizes do not make sense.
    #[error("the pool holds at most {maximum} connections but is asked to keep {idle} idle")]
    PoolSizes {
        /// What was asked to be kept idle.
        idle: usize,
        /// What the maximum was.
        maximum: usize,
    },
    /// The driver refused the settings or the server refused us.
    #[error("the database could not be reached: {0}")]
    Driver(#[from] mysql::Error),
}

/// A pool of connections to one database.
#[derive(Debug, Clone)]
pub struct Database {
    pool: Pool,
    uses: Arc<Uses>,
}

/// Who has connections of the pool, which the driver does not tell.
#[derive(Debug)]
struct Uses {
    sizes: PoolSizes,
    waiting: AtomicUsize,
    lent: AtomicUsize,
    most: AtomicUsize,
    waits: Duration,
    slowness: Option<Slowness>,
}

impl Uses {
    /// Reports a statement that was begun then, if it took long.
    fn judge(&self, how: &str, statement: &str, begun: Instant, trouble: Option<&mysql::Error>) {
        let took = begun.elapsed();
        let Some(slowness) = self.slowness.filter(|slowness| took >= slowness.from) else {
            return;
        };
        let (state, code) = match trouble {
            Some(mysql::Error::MySqlError(error)) => (error.state.as_str(), error.code),
            _ => ("-", 0),
        };
        let pool = self.now();
        tracing::warn!(
            target: "database.slow_query",
            duration_ms = took.as_millis(),
            operation = how,
            success = trouble.is_none(),
            sql_state = state,
            vendor_code = code,
            fingerprint = slow::fingerprint(statement),
            thread = std::thread::current().name().unwrap_or("unknown"),
            pool_active = pool.active,
            pool_idle = pool.open.saturating_sub(pool.active),
            pool_total = pool.open,
            pool_awaiting = pool.waiting,
            sql = slow::bare(statement, slowness.longest),
            "the database took long"
        );
    }

    fn now(&self) -> PoolUse {
        let PoolSizes { idle, maximum } = self.sizes;
        PoolUse {
            active: self.lent.load(Ordering::Relaxed),
            open: self.most.load(Ordering::Relaxed).max(idle),
            waiting: self.waiting.load(Ordering::Relaxed),
            maximum,
        }
    }
}

/// How busy the pool is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PoolUse {
    /// How many connections are being used.
    pub active: usize,
    /// How many there are. The pool makes them as they are needed and keeps them.
    pub open: usize,
    /// How many are waited for.
    pub waiting: usize,
    /// How many there may be.
    pub maximum: usize,
}

/// A connection that is out of the pool, for as long as this lives.
#[derive(Debug)]
struct Loan(Arc<Uses>);

impl Drop for Loan {
    fn drop(&mut self) {
        self.0.lent.fetch_sub(1, Ordering::Relaxed);
    }
}

impl Database {
    /// Opens the pool.
    ///
    /// The pool is lazy about filling itself, so this failing means the settings are wrong rather
    /// than that the server is down.
    ///
    /// # Errors
    ///
    /// [`DatabaseError::PoolSizes`] if the sizes contradict each other, [`DatabaseError::Driver`]
    /// if the driver refuses them.
    pub fn connect(config: &DatabaseConfig) -> Result<Self, DatabaseError> {
        if config.pool.idle > config.pool.maximum || config.pool.maximum == 0 {
            return Err(DatabaseError::PoolSizes {
                idle: config.pool.idle,
                maximum: config.pool.maximum,
            });
        }

        let constraints = PoolConstraints::new(config.pool.idle, config.pool.maximum).ok_or(
            DatabaseError::PoolSizes {
                idle: config.pool.idle,
                maximum: config.pool.maximum,
            },
        )?;

        let opts = OptsBuilder::new()
            .ip_or_hostname(Some(config.host.clone()))
            .tcp_port(config.port)
            .user(Some(config.user.clone()))
            .pass(Some(config.password.clone()))
            .db_name(Some(config.database.clone()))
            .ssl_opts(config.ssl())
            .tcp_connect_timeout(Some(config.connect_timeout))
            .read_timeout(Some(config.socket_timeout))
            .write_timeout(Some(config.socket_timeout))
            .stmt_cache_size(config.statement_cache)
            .init(config.isolation.statement().into_iter().collect::<Vec<_>>())
            // Nothing is left behind on a connection that the next one could trip over, and it keeps the statements it
            // knows.
            .pool_opts(
                PoolOpts::new()
                    .with_constraints(constraints)
                    .with_reset_connection(false),
            );

        Ok(Self {
            pool: Pool::new(opts)?,
            uses: Arc::new(Uses {
                sizes: config.pool,
                waiting: AtomicUsize::new(0),
                lent: AtomicUsize::new(0),
                most: AtomicUsize::new(0),
                waits: config.waits,
                slowness: config.slowness,
            }),
        })
    }

    /// Opens one connection for running migrations, outside the pool.
    ///
    /// A migration file holds many statements and is sent whole, because splitting SQL on
    /// semicolons is a trap: one inside a string literal, or a `DELIMITER` block around a trigger,
    /// and the file is cut in the wrong place. Sending it whole needs the server's permission to
    /// accept several statements in one request, which this driver asks for on every connection it
    /// makes and offers no way to decline — see [`Prepared`] for what follows from that.
    ///
    /// This connection is separate from the pool for the ordinary reasons rather than that one: a
    /// migration may run for minutes, where a query the game makes must not, and it has no business
    /// holding one of the connections the hotel is serving players through.
    ///
    /// # Errors
    ///
    /// [`DatabaseError::Driver`] if the connection cannot be made.
    pub fn migration_conn(config: &DatabaseConfig) -> Result<Conn, DatabaseError> {
        let opts = OptsBuilder::new()
            .ip_or_hostname(Some(config.host.clone()))
            .tcp_port(config.port)
            .user(Some(config.user.clone()))
            .pass(Some(config.password.clone()))
            .db_name(Some(config.database.clone()))
            .ssl_opts(config.ssl())
            .tcp_connect_timeout(Some(config.connect_timeout))
            // A migration may legitimately take far longer than a query the game makes.
            .read_timeout(None)
            .write_timeout(None);

        Ok(Conn::new(opts)?)
    }

    /// Takes a connection from the pool.
    ///
    /// Blocks until one is free, or for as long as it may wait. Not to be called from a room's shard worker — see the note at the
    /// top of this module.
    ///
    /// # Errors
    ///
    /// [`DatabaseError::Driver`] if no connection could be had.
    pub fn conn(&self) -> Result<Prepared<PooledConn>, DatabaseError> {
        self.uses.waiting.fetch_add(1, Ordering::Relaxed);
        let conn = self.pool.try_get_conn(self.uses.waits);
        self.uses.waiting.fetch_sub(1, Ordering::Relaxed);
        let conn = conn?;
        let lent = self.uses.lent.fetch_add(1, Ordering::Relaxed);
        let loan = Loan(Arc::clone(&self.uses));
        self.uses
            .most
            .fetch_max(lent.saturating_add(1), Ordering::Relaxed);
        Ok(Prepared {
            conn,
            uses: Arc::clone(&self.uses),
            _loan: Some(loan),
        })
    }

    /// How busy the pool is.
    #[must_use]
    pub fn in_use(&self) -> PoolUse {
        self.uses.now()
    }
}

/// A connection that can only run one statement at a time, with its values sent apart from its
/// text.
///
/// # Why this type exists
///
/// Every connection this driver makes asks the server for permission to accept several statements
/// in one request, and there is no way to decline: the flag is set unconditionally when the
/// connection is made, and the one method that takes extra capabilities lists it among those it
/// refuses to touch. So the hotel cannot be protected by withholding that permission, and a
/// comment claiming the game's pool withholds it would be false. A test against a real server said
/// so before this type existed.
///
/// What does hold, and what this type makes structural, is the other half. A statement sent with
/// its values apart from its text is prepared first, and the prepare step accepts exactly one
/// statement whatever the connection is allowed to do. So a value that arrives from a player cannot
/// become a second statement, because it never reaches the text the server parses.
///
/// This wrapper therefore offers the parameterised calls and nothing else. Writing a query by
/// pasting a value into its text is not a thing a caller can forget not to do here; it is a thing
/// the type does not let them write. Migrations, which must send whole files, use
/// [`Database::migration_conn`] instead, and nothing a client sends reaches it.
#[derive(Debug)]
pub struct Prepared<C> {
    conn: C,
    uses: Arc<Uses>,
    /// Not read: that it lasts as long as the connection is what counts.
    _loan: Option<Loan>,
}

impl<C: Queryable> Prepared<C> {
    /// Runs a statement and reads its rows.
    ///
    /// # Errors
    ///
    /// Whatever the database says.
    pub fn exec<T, S, P>(&mut self, statement: S, params: P) -> Result<Vec<T>, mysql::Error>
    where
        T: FromRow,
        S: AsRef<str>,
        P: Into<Params>,
    {
        let begun = Instant::now();
        let answer = self.conn.exec(statement.as_ref(), params);
        self.uses.judge(
            "executeQuery",
            statement.as_ref(),
            begun,
            answer.as_ref().err(),
        );
        answer
    }

    /// Runs a statement and reads its first row, if it has one.
    ///
    /// # Errors
    ///
    /// Whatever the database says.
    pub fn exec_first<T, S, P>(
        &mut self,
        statement: S,
        params: P,
    ) -> Result<Option<T>, mysql::Error>
    where
        T: FromRow,
        S: AsRef<str>,
        P: Into<Params>,
    {
        let begun = Instant::now();
        let answer = self.conn.exec_first(statement.as_ref(), params);
        self.uses.judge(
            "executeQuery",
            statement.as_ref(),
            begun,
            answer.as_ref().err(),
        );
        answer
    }

    /// Runs a statement and throws its rows away.
    ///
    /// # Errors
    ///
    /// Whatever the database says.
    pub fn exec_drop<S, P>(&mut self, statement: S, params: P) -> Result<(), mysql::Error>
    where
        S: AsRef<str>,
        P: Into<Params>,
    {
        let begun = Instant::now();
        let answer = self.conn.exec_drop(statement.as_ref(), params);
        self.uses.judge(
            "executeUpdate",
            statement.as_ref(),
            begun,
            answer.as_ref().err(),
        );
        answer
    }

    /// Runs one statement once per set of values, preparing it once.
    ///
    /// # Errors
    ///
    /// Whatever the database says.
    pub fn exec_batch<S, P, I>(&mut self, statement: S, params: I) -> Result<(), mysql::Error>
    where
        S: AsRef<str>,
        P: Into<Params>,
        I: IntoIterator<Item = P>,
    {
        let mut count = 0_usize;
        let params = params
            .into_iter()
            .inspect(|_| count = count.saturating_add(1));
        let begun = Instant::now();
        let answer = self.conn.exec_batch(statement.as_ref(), params);
        let said = format!("BATCH size={count} first={}", statement.as_ref());
        self.uses
            .judge("executeBatch", &said, begun, answer.as_ref().err());
        answer
    }

    /// Runs a statement and turns each row into something else.
    ///
    /// # Errors
    ///
    /// Whatever the database says.
    pub fn exec_map<T, S, P, F, U>(
        &mut self,
        statement: S,
        params: P,
        f: F,
    ) -> Result<Vec<U>, mysql::Error>
    where
        T: FromRow,
        S: AsRef<str>,
        P: Into<Params>,
        F: FnMut(T) -> U,
    {
        let begun = Instant::now();
        let answer = self.conn.exec_map(statement.as_ref(), params, f);
        self.uses.judge(
            "executeQuery",
            statement.as_ref(),
            begun,
            answer.as_ref().err(),
        );
        answer
    }

    /// Runs a statement and folds its rows, without holding them all at once.
    ///
    /// # Errors
    ///
    /// Whatever the database says.
    pub fn exec_fold<T, S, P, U, F>(
        &mut self,
        statement: S,
        params: P,
        init: U,
        f: F,
    ) -> Result<U, mysql::Error>
    where
        T: FromRow,
        S: AsRef<str>,
        P: Into<Params>,
        F: FnMut(U, T) -> U,
    {
        let begun = Instant::now();
        let answer = self.conn.exec_fold(statement.as_ref(), params, init, f);
        self.uses.judge(
            "executeQuery",
            statement.as_ref(),
            begun,
            answer.as_ref().err(),
        );
        answer
    }

    /// Runs a statement and hands back its rows to be read as they come.
    ///
    /// # Errors
    ///
    /// Whatever the database says.
    pub fn exec_iter<S, P>(
        &mut self,
        statement: S,
        params: P,
    ) -> Result<QueryResult<'_, '_, '_, Binary>, mysql::Error>
    where
        S: AsRef<str>,
        P: Into<Params>,
    {
        let begun = Instant::now();
        let answer = self.conn.exec_iter(statement.as_ref(), params);
        self.uses.judge(
            "executeQuery",
            statement.as_ref(),
            begun,
            answer.as_ref().err(),
        );
        answer
    }
}

impl Prepared<PooledConn> {
    /// Begins a transaction, which carries the same restriction.
    ///
    /// # Errors
    ///
    /// [`DatabaseError::Driver`] if the transaction cannot be begun.
    pub fn transaction(
        &mut self,
        options: TxOpts,
    ) -> Result<Prepared<Transaction<'_>>, DatabaseError> {
        Ok(Prepared {
            uses: Arc::clone(&self.uses),
            conn: self.conn.start_transaction(options)?,
            _loan: None,
        })
    }
}

impl Prepared<Transaction<'_>> {
    /// Keeps what the transaction did.
    ///
    /// # Errors
    ///
    /// [`DatabaseError::Driver`] if the commit fails.
    pub fn commit(self) -> Result<(), DatabaseError> {
        Ok(self.conn.commit()?)
    }

    /// Undoes what the transaction did.
    ///
    /// Dropping a transaction without committing undoes it too; this says so on purpose.
    ///
    /// # Errors
    ///
    /// [`DatabaseError::Driver`] if the rollback fails.
    pub fn rollback(self) -> Result<(), DatabaseError> {
        Ok(self.conn.rollback()?)
    }
}
