//! How rooms are protected from raids, as it is kept without a database.

use std::collections::BTreeMap;

use polaris_server::cinema::records::CinemaRecords;
use polaris_server::raid::records::RaidRecords;
use polaris_server::raid::{Guard, Summary, Trigger};
use polaris_server::store::StoreError;

use crate::memory::Memory;

/// How rooms are protected, and what raids there were: in which room, by what, and how each ended.
#[derive(Debug, Default)]
pub(crate) struct Raids {
    pub(crate) guards: BTreeMap<i32, (Guard, i32)>,
    pub(crate) seen: Vec<(i32, Trigger, Option<Summary>)>,
}

impl RaidRecords for Memory {
    fn guard_of(&self, room: i32) -> Result<(Guard, i32), StoreError> {
        let kept = self.tables()?.raids.guards.get(&room).copied();
        Ok(kept.unwrap_or_default())
    }

    fn protect(&self, room: i32, guard: &Guard, _: i64) -> Result<(), StoreError> {
        self.tables()?.raids.guards.entry(room).or_default().0 = *guard;
        Ok(())
    }

    fn raid_begins(&self, room: i32, _: &Guard, by: Trigger, _: i64) -> Result<i32, StoreError> {
        let seen = &mut self.tables()?.raids.seen;
        seen.push((room, by, None));
        Ok(i32::try_from(seen.len()).unwrap())
    }

    fn raid_ends(&self, raid: i32, summary: &Summary) -> Result<(), StoreError> {
        let place = usize::try_from(raid).unwrap() - 1;
        self.tables()?.raids.seen[place].2 = Some(*summary);
        Ok(())
    }
}

impl CinemaRecords for Memory {
    fn open_cinema(&self, room: i32, is_open: bool) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.rooms.get_mut(&room).unwrap().shows_videos = is_open;
        Ok(())
    }
}
