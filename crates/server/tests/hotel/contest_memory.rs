//! A competition between rooms, as it is kept without a database.

use polaris_server::contest::records::ContestRecords;
use polaris_server::contest::{Candidate, Contest};
use polaris_server::store::StoreError;

use crate::memory::Memory;

/// The competition; which rooms are in it and who entered them, by number from 1; and who voted for which.
#[derive(Debug, Default)]
pub(crate) struct Contests {
    pub(crate) contest: Option<Contest>,
    pub(crate) entries: Vec<(i32, i32)>,
    pub(crate) votes: Vec<(i32, i32)>,
}

fn count(number: usize) -> i32 {
    i32::try_from(number).unwrap()
}

impl ContestRecords for Memory {
    fn contest(&self, _: i64) -> Result<Option<Contest>, StoreError> {
        Ok(self.tables()?.contest.contest.clone())
    }

    fn candidate(&self, room: i32) -> Result<Option<Candidate>, StoreError> {
        let tables = self.tables()?;
        Ok(tables.rooms.get(&room).map(|room| Candidate {
            owner: room.owner_id,
            is_open: true,
            ..Candidate::default()
        }))
    }

    fn own_rooms(&self, user: i32) -> Result<Vec<i32>, StoreError> {
        let tables = self.tables()?;
        let own = tables.rooms.values().filter(|room| room.owner_id == user);
        let mut own: Vec<i32> = own.map(|room| room.id).collect();
        own.sort_unstable_by(|one, other| other.cmp(one));
        Ok(own)
    }

    fn room_entered(&self, _: i32, user: i32) -> Result<Option<i32>, StoreError> {
        let entries = &self.tables()?.contest.entries;
        let entry = entries.iter().find(|(_, who)| *who == user);
        Ok(entry.map(|(room, _)| *room))
    }

    fn entry(&self, _: i32, room: i32) -> Result<Option<i32>, StoreError> {
        let entries = &self.tables()?.contest.entries;
        let place = entries.iter().position(|(which, _)| *which == room);
        Ok(place.map(|place| count(place) + 1))
    }

    fn enter_contest(&self, _: i32, room: i32, user: i32, _: i64) -> Result<bool, StoreError> {
        self.tables()?.contest.entries.push((room, user));
        Ok(true)
    }

    fn votes_since(&self, _: i32, user: i32, _: i64) -> Result<i32, StoreError> {
        let votes = &self.tables()?.contest.votes;
        Ok(count(votes.iter().filter(|(_, who)| *who == user).count()))
    }

    fn has_voted(&self, _: i32, entry: i32, user: i32) -> Result<bool, StoreError> {
        Ok(self.tables()?.contest.votes.contains(&(entry, user)))
    }

    fn vote_for_room(&self, _: i32, entry: i32, user: i32, _: i64) -> Result<bool, StoreError> {
        self.tables()?.contest.votes.push((entry, user));
        Ok(true)
    }

    fn any_entered(&self, _: i32, but: i32) -> Result<Option<i32>, StoreError> {
        let entries = &self.tables()?.contest.entries;
        let mut rooms = entries.iter().map(|(room, _)| *room);
        Ok(rooms.find(|&room| room != but))
    }

    fn entered_rooms(&self, _: i32, _: i32, _: i32) -> Result<Vec<i32>, StoreError> {
        let entries = &self.tables()?.contest.entries;
        Ok(entries.iter().map(|(room, _)| *room).collect())
    }

    fn count_entries(&self, _: i32) -> Result<i32, StoreError> {
        Ok(count(self.tables()?.contest.entries.len()))
    }
}
