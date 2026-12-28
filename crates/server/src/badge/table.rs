//! Badges in the table `users_badges`.

use mysql::{PooledConn, TxOpts};
use polaris_persistence::Prepared;

use super::records::BadgeRecords;
use super::{Badge, Owners, is_code};
use crate::shop::{NewBadge, till};
use crate::store::{MySqlStore, StoreError};

type Conn = Prepared<PooledConn>;

fn badge((id, code, slot): (i32, String, i32)) -> Badge {
    Badge { id, code, slot }
}

fn all(conn: &mut Conn, user: i32) -> Result<Vec<Badge>, StoreError> {
    let rows = conn.exec(
        "SELECT id, badge_code, slot_id FROM users_badges WHERE user_id = ? ORDER BY id",
        (user,),
    )?;
    Ok(rows.into_iter().map(badge).collect())
}

/// The badges somebody has. One that goes with a rank which is not theirs is taken from them.
pub(crate) fn of(conn: &mut Conn, user: i32, rank: i32) -> Result<Vec<Badge>, StoreError> {
    let mut badges = all(conn, user)?;
    let ranks: Vec<(i32, String)> = conn.exec(
        "SELECT id, badge FROM permission_ranks WHERE badge <> ''",
        (),
    )?;
    let is_theirs = |badge: &Badge| {
        let mut of = ranks.iter().filter(|(_, code)| *code == badge.code);
        of.clone().next().is_none() || of.any(|(id, _)| *id == rank)
    };
    for badge in badges.iter().filter(|badge| !is_theirs(badge)) {
        conn.exec_drop(
            "DELETE FROM users_badges WHERE id = ? AND user_id = ?",
            (badge.id, user),
        )?;
    }
    badges.retain(is_theirs);
    Ok(badges)
}

impl BadgeRecords for MySqlStore {
    fn badges_of(&self, user: i32) -> Result<Vec<Badge>, StoreError> {
        all(&mut self.conn()?, user)
    }

    fn badges_worn_by(&self, user: i32) -> Result<Vec<Badge>, StoreError> {
        let rows = self.conn()?.exec(
            "SELECT id, badge_code, slot_id FROM users_badges \
             WHERE slot_id > 0 AND user_id = ? ORDER BY slot_id, id",
            (user,),
        )?;
        Ok(rows.into_iter().map(badge).collect())
    }

    fn wear_badges(&self, user: i32, badges: &[Badge]) -> Result<(), StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        for badge in badges {
            work.exec_drop(
                "UPDATE users_badges SET slot_id = ? WHERE id = ? AND user_id = ?",
                (badge.slot, badge.id, user),
            )?;
        }
        Ok(work.commit()?)
    }

    fn badge_owners(&self) -> Result<Owners, StoreError> {
        let rows: Vec<(String, i32)> = self.conn()?.exec(
            "SELECT badge_code, COUNT(DISTINCT user_id) FROM users_badges GROUP BY badge_code",
            (),
        )?;
        Ok(rows.into_iter().collect())
    }

    fn award_badge(&self, user: i32, code: &str) -> Result<Option<NewBadge>, StoreError> {
        if !is_code(code) {
            return Ok(None);
        }
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let awarded = till::award(&mut work, user, code)?;
        work.commit()?;
        Ok(awarded)
    }

    fn take_badge(&self, user: i32, code: &str) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "DELETE FROM users_badges WHERE user_id = ? AND badge_code = ?",
            (user, code),
        )?)
    }
}
