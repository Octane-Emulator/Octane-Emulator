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

use std::time::Duration;

use mysql::prelude::{AsStatement, FromRow, Queryable};
use mysql::{
    Binary, Conn, OptsBuilder, Params, Pool, PoolConstraints, PoolOpts, PooledConn, QueryResult,
    Transaction, TxOpts,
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
            .tcp_connect_timeout(Some(config.connect_timeout))
            .read_timeout(Some(config.socket_timeout))
            .write_timeout(Some(config.socket_timeout))
            .stmt_cache_size(config.statement_cache)
            .pool_opts(PoolOpts::new().with_constraints(constraints));

        Ok(Self {
            pool: Pool::new(opts)?,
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
            .tcp_connect_timeout(Some(config.connect_timeout))
            // A migration may legitimately take far longer than a query the game makes.
            .read_timeout(None)
            .write_timeout(None);

        Ok(Conn::new(opts)?)
    }

    /// Takes a connection from the pool.
    ///
    /// Blocks until one is free. Not to be called from a room's shard worker — see the note at the
    /// top of this module.
    ///
    /// # Errors
    ///
    /// [`DatabaseError::Driver`] if no connection could be had.
    pub fn conn(&self) -> Result<Prepared<PooledConn>, DatabaseError> {
        Ok(Prepared(self.pool.get_conn()?))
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
pub struct Prepared<C>(C);

impl<C: Queryable> Prepared<C> {
    /// Runs a statement and reads its rows.
    ///
    /// # Errors
    ///
    /// Whatever the database says.
    pub fn exec<T, S, P>(&mut self, statement: S, params: P) -> Result<Vec<T>, mysql::Error>
    where
        T: FromRow,
        S: AsStatement,
        P: Into<Params>,
    {
        self.0.exec(statement, params)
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
        S: AsStatement,
        P: Into<Params>,
    {
        self.0.exec_first(statement, params)
    }

    /// Runs a statement and throws its rows away.
    ///
    /// # Errors
    ///
    /// Whatever the database says.
    pub fn exec_drop<S, P>(&mut self, statement: S, params: P) -> Result<(), mysql::Error>
    where
        S: AsStatement,
        P: Into<Params>,
    {
        self.0.exec_drop(statement, params)
    }

    /// Runs one statement once per set of values, preparing it once.
    ///
    /// # Errors
    ///
    /// Whatever the database says.
    pub fn exec_batch<S, P, I>(&mut self, statement: S, params: I) -> Result<(), mysql::Error>
    where
        S: AsStatement,
        P: Into<Params>,
        I: IntoIterator<Item = P>,
    {
        self.0.exec_batch(statement, params)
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
        S: AsStatement,
        P: Into<Params>,
        F: FnMut(T) -> U,
    {
        self.0.exec_map(statement, params, f)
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
        S: AsStatement,
        P: Into<Params>,
        F: FnMut(U, T) -> U,
    {
        self.0.exec_fold(statement, params, init, f)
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
        S: AsStatement,
        P: Into<Params>,
    {
        self.0.exec_iter(statement, params)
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
        Ok(Prepared(self.0.start_transaction(options)?))
    }
}

impl Prepared<Transaction<'_>> {
    /// Keeps what the transaction did.
    ///
    /// # Errors
    ///
    /// [`DatabaseError::Driver`] if the commit fails.
    pub fn commit(self) -> Result<(), DatabaseError> {
        Ok(self.0.commit()?)
    }

    /// Undoes what the transaction did.
    ///
    /// Dropping a transaction without committing undoes it too; this says so on purpose.
    ///
    /// # Errors
    ///
    /// [`DatabaseError::Driver`] if the rollback fails.
    pub fn rollback(self) -> Result<(), DatabaseError> {
        Ok(self.0.rollback()?)
    }
}
