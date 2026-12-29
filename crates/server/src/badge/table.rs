//! Badges in the table `users_badges`.

use mysql::{PooledConn, TxOpts};
use polaris_persistence::Prepared;

use super::records::BadgeRecords;
use super::{Badge, is_code};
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
