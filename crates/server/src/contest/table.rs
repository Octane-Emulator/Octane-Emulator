//! The same in the database.

use mysql::{Row, TxOpts};

use super::records::ContestRecords;
use super::{Candidate, Contest};
use crate::navigator::trimmed;
use crate::store::{Columns, MySqlStore, StoreError};

fn contest(row: Row) -> Result<Contest, StoreError> {
    let mut row = Columns(row);
    let needs: String = row.get("required_furni")?;
    let needs = needs.split(',').map(trimmed);
    Ok(Contest {
        id: row.get("id")?,
        code: row.get("code")?,
        needs: needs
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect(),
        votes: row.get("votes_per_user")?,
        entering: (row.get("submit_starts")?, row.get("submit_ends")?),
        voting: (row.get("vote_starts")?, row.get("vote_ends")?),
        made_after: row.get("rooms_created_after")?,
    })
}

impl ContestRecords for MySqlStore {
    fn contest(&self, now: i64) -> Result<Option<Contest>, StoreError> {
        let row: Option<Row> = self.conn()?.exec_first(
            "SELECT id, code, required_furni, votes_per_user, submit_starts, submit_ends, vote_starts, vote_ends, \
                 rooms_created_after \
             FROM room_competitions WHERE enabled = 1 AND submit_starts <= ? AND vote_ends > ? \
             ORDER BY submit_starts DESC LIMIT 1",
            (now, now),
        )?;
        row.map(contest).transpose()
    }

    fn candidate(&self, room: i32) -> Result<Option<Candidate>, StoreError> {
        let mut conn = self.conn()?;
        let found: Option<(i32, String, i64)> = conn.exec_first(
            "SELECT owner_id, state, date_created FROM rooms WHERE id = ?",
            (room,),
        )?;
        let Some((owner, state, made)) = found else {
            return Ok(None);
        };
        let furniture: Vec<String> = conn.exec(
            "SELECT DISTINCT base.item_name FROM items i INNER JOIN items_base base ON base.id = i.item_id \
             WHERE i.room_id = ?",
            (room,),
        )?;
        Ok(Some(Candidate {
            owner,
            is_open: state.eq_ignore_ascii_case("open"),
            made,
            furniture: furniture.iter().map(|name| name.to_lowercase()).collect(),
        }))
    }

    fn own_rooms(&self, user: i32) -> Result<Vec<i32>, StoreError> {
        Ok(self.conn()?.exec(
            "SELECT id FROM rooms WHERE owner_id = ? ORDER BY id DESC",
            (user,),
        )?)
    }

    fn room_entered(&self, contest: i32, user: i32) -> Result<Option<i32>, StoreError> {
        Ok(self.conn()?.exec_first(
            "SELECT room_id FROM room_competition_entries WHERE competition_id = ? AND user_id = ?",
            (contest, user),
        )?)
    }

    fn entry(&self, contest: i32, room: i32) -> Result<Option<i32>, StoreError> {
        Ok(self.conn()?.exec_first(
            "SELECT id FROM room_competition_entries WHERE competition_id = ? AND room_id = ?",
            (contest, room),
        )?)
    }

    fn enter_contest(
        &self,
        contest: i32,
        room: i32,
        user: i32,
        now: i64,
    ) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        let entered = conn.exec_iter(
            "INSERT IGNORE INTO room_competition_entries (competition_id, room_id, user_id, submitted_at) \
             VALUES (?, ?, ?, ?)",
            (contest, room, user, now),
        )?;
        Ok(entered.affected_rows() > 0)
    }

    fn votes_since(&self, contest: i32, user: i32, since: i64) -> Result<i32, StoreError> {
        let votes: Option<i32> = self.conn()?.exec_first(
            "SELECT COUNT(*) FROM room_competition_votes \
             WHERE competition_id = ? AND user_id = ? AND voted_at > ?",
            (contest, user, since),
        )?;
        Ok(votes.unwrap_or(0))
    }

    fn has_voted(&self, contest: i32, entry: i32, user: i32) -> Result<bool, StoreError> {
        let vote: Option<i32> = self.conn()?.exec_first(
            "SELECT 1 FROM room_competition_votes \
             WHERE competition_id = ? AND entry_id = ? AND user_id = ?",
            (contest, entry, user),
        )?;
        Ok(vote.is_some())
    }

    fn vote_for_room(
        &self,
        contest: i32,
        entry: i32,
        user: i32,
        now: i64,
    ) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let vote = work.exec_iter(
            "INSERT IGNORE INTO room_competition_votes (competition_id, entry_id, user_id, voted_at) \
             VALUES (?, ?, ?, ?)",
            (contest, entry, user, now),
        )?;
        let counts = vote.affected_rows() > 0;
        drop(vote);
        if counts {
            work.exec_drop(
                "UPDATE room_competition_entries SET votes = votes + 1 WHERE id = ?",
                (entry,),
            )?;
        }
        work.commit()?;
        Ok(counts)
    }

    fn any_entered(&self, contest: i32, but: i32) -> Result<Option<i32>, StoreError> {
        Ok(self.conn()?.exec_first(
            "SELECT e.room_id FROM room_competition_entries e INNER JOIN rooms r ON r.id = e.room_id \
             WHERE e.competition_id = ? AND e.room_id <> ? ORDER BY RAND() LIMIT 1",
            (contest, but),
        )?)
    }

    fn entered_rooms(&self, contest: i32, page: i32, size: i32) -> Result<Vec<i32>, StoreError> {
        let before = i64::from(page).saturating_mul(i64::from(size));
        Ok(self.conn()?.exec(
            "SELECT e.room_id FROM room_competition_entries e INNER JOIN rooms r ON r.id = e.room_id \
             WHERE e.competition_id = ? ORDER BY e.votes DESC, e.submitted_at LIMIT ? OFFSET ?",
            (contest, size, before),
        )?)
    }

    fn count_entries(&self, contest: i32) -> Result<i32, StoreError> {
        let count: Option<i32> = self.conn()?.exec_first(
            "SELECT COUNT(*) FROM room_competition_entries e INNER JOIN rooms r ON r.id = e.room_id \
             WHERE e.competition_id = ?",
            (contest,),
        )?;
        Ok(count.unwrap_or(0))
    }
}
