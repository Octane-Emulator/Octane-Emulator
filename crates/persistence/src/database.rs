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

use mysql::consts::CapabilityFlags;
use mysql::{Conn, OptsBuilder, Pool, PoolConstraints, PoolOpts, PooledConn};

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

    /// Opens one connection for running migrations, able to send a whole migration file at once.
    ///
    /// Separate from the pool on purpose, and the reason is worth stating. A migration file holds
    /// many statements, and splitting SQL on semicolons is a trap: one inside a string literal, or
    /// a `DELIMITER` block around a trigger, and the file is cut in the wrong place. Sending the
    /// file whole avoids writing that parser at all, which needs the server's permission to accept
    /// several statements in one request.
    ///
    /// That permission is exactly what turns a single SQL injection anywhere in the hotel from one
    /// statement into a script, so the pool the game reads through does not have it. Only this
    /// connection does, it exists for the length of a migration run, and nothing a client sends
    /// reaches it.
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
            .write_timeout(None)
            .additional_capabilities(CapabilityFlags::CLIENT_MULTI_STATEMENTS);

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
    pub fn conn(&self) -> Result<PooledConn, DatabaseError> {
        Ok(self.pool.get_conn()?)
    }
}
