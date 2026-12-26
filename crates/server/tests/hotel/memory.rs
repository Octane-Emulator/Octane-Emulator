//! A database that is not one.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;

use polaris_server::account::{Account, Ban};
use polaris_server::room::{RoomRecord, Standing};
use polaris_server::store::{Caller, Login, Store, StoreError};
use polaris_session::Ticket;

/// What is in it. A test says what it needs, and may change it while the hotel runs.
#[derive(Debug, Default)]
pub(crate) struct Memory {
    pub(crate) tables: Mutex<Tables>,
}

#[derive(Debug, Default)]
pub(crate) struct Tables {
    /// Whose tickets there are.
    pub(crate) tickets: HashMap<String, Account>,
    pub(crate) bans: HashMap<i32, Ban>,
    pub(crate) banned_machines: HashSet<String>,
    pub(crate) rooms: HashMap<i32, RoomRecord>,
    /// What users are to rooms, by room and user. The rest are strangers.
    pub(crate) standings: HashMap<(i32, i32), Standing>,
    /// Rooms that take this long to find.
    pub(crate) slow: HashMap<i32, Duration>,
    /// Whether it answers at all.
    pub(crate) is_down: bool,
    /// Whoever came in and went out, in order.
    pub(crate) book: Vec<String>,
}

impl Memory {
    fn tables(&self) -> Result<std::sync::MutexGuard<'_, Tables>, StoreError> {
        let tables = self.tables.lock().unwrap();
        if tables.is_down {
            return Err(StoreError::Column {
                column: "any",
                problem: "the database is down".to_owned(),
            });
        }
        Ok(tables)
    }
}

impl Store for Memory {
    fn redeem(&self, ticket: &Ticket, caller: &Caller, _now: i64) -> Result<Login, StoreError> {
        assert_ne!(ticket.as_str(), "trips-up-the-clerk");
        let mut tables = self.tables()?;
        let Some(account) = tables.tickets.remove(ticket.as_str()) else {
            return Ok(Login::UnknownTicket);
        };
        drop(tables);
        Ok(match self.ban(account.id, caller, 0)? {
            Some(ban) => Login::Banned(ban),
            None => Login::Known(Box::new(account)),
        })
    }

    fn ban(&self, user: i32, caller: &Caller, _now: i64) -> Result<Option<Ban>, StoreError> {
        let tables = self.tables()?;
        let on_machine = tables
            .banned_machines
            .contains(&caller.machine)
            .then(|| Ban {
                user: None,
                reason: String::new(),
                until: i64::MAX,
            });
        Ok(tables.bans.get(&user).cloned().or(on_machine))
    }

    fn came_in(&self, user: i32, _caller: &Caller, _now: i64) -> Result<(), StoreError> {
        self.tables()?.book.push(format!("{user} in"));
        Ok(())
    }

    fn is_on_machine(&self, user: i32, machine: &str) -> Result<(), StoreError> {
        self.tables()?.book.push(format!("{user} on {machine}"));
        Ok(())
    }

    fn went_out(&self, user: i32, _now: i64) -> Result<(), StoreError> {
        self.tables()?.book.push(format!("{user} out"));
        Ok(())
    }

    fn room(
        &self,
        room: i32,
        user: i32,
        _now: i64,
    ) -> Result<Option<(RoomRecord, Standing)>, StoreError> {
        let (found, slow) = {
            let tables = self.tables()?;
            let found = tables.rooms.get(&room).map(|record| {
                let standing = tables.standings.get(&(room, user)).copied();
                let stranger = Standing {
                    is_owner: record.owner_id == user,
                    ..Standing::default()
                };
                (record.clone(), standing.unwrap_or(stranger))
            });
            (found, tables.slow.get(&room).copied())
        };
        if let Some(slow) = slow {
            std::thread::sleep(slow);
        }
        Ok(found)
    }
}
