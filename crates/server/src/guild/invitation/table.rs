//! Invitations in the database.

use mysql::{TxOpts, params};
use octane_persistence::{PooledConn, Prepared};

use super::super::{Leaf, PER_PAGE, Tie};
use super::records::InvitationRecords;
use super::{Invitation, Invited, Openness, PER_CHUNK, Search};
use crate::shop::till::id_of;
use crate::store::{MySqlStore, StoreError, escaped};

/// What is read of an invitation: number, group, user, inviter, room and time.
type Columns = (i32, i32, i32, i32, i32, i64);

/// The same with what whoever asked is called, if there is such a one.
type FromWhom = (i32, i32, i32, i32, i32, i64, Option<String>);

/// The same with what whoever was asked is called and looks like.
type ToWhom = (i32, i32, i32, i32, i32, i64, String, String);

const COLUMNS: &str = "i.id, i.guild_id, i.user_id, i.inviter_id, i.room_id, i.created_at";

fn invitation(
    (id, guild, user, inviter, room, since): Columns,
    inviter_name: Option<String>,
) -> Invitation {
    Invitation {
        id,
        guild,
        user,
        inviter,
        inviter_name: inviter_name.unwrap_or_default(),
        room,
        since,
    }
}

/// How many invitations somebody has.
pub(crate) fn count(conn: &mut Prepared<PooledConn>, user: i32) -> Result<i32, StoreError> {
    let count: Option<i32> = conn.exec_first(
        "SELECT COUNT(*) FROM group_invitations WHERE user_id = ?",
        (user,),
    )?;
    Ok(count.unwrap_or(0))
}

/// What the name of a group has to be like to be found.
fn pattern(query: &str) -> String {
    format!("%{}%", escaped(query))
}

impl InvitationRecords for MySqlStore {
    fn invite(&self, asked: &Invitation) -> Result<i32, StoreError> {
        let mut conn = self.conn()?;
        let written = conn.exec_iter(
            "INSERT INTO group_invitations (guild_id, user_id, inviter_id, room_id, created_at) \
             VALUES (?, ?, ?, ?, ?)",
            (
                asked.guild,
                asked.user,
                asked.inviter,
                asked.room,
                asked.since,
            ),
        )?;
        Ok(id_of(&written))
    }

    fn renew_invitation(&self, asked: &Invitation) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE group_invitations SET inviter_id = ?, room_id = ?, created_at = ? WHERE id = ?",
            (asked.inviter, asked.room, asked.since, asked.id),
        )?)
    }

    fn invitation(&self, id: i32) -> Result<Option<Invitation>, StoreError> {
        let found: Option<Columns> = self.conn()?.exec_first(
            format!("SELECT {COLUMNS} FROM group_invitations i WHERE i.id = ?"),
            (id,),
        )?;
        Ok(found.map(|found| invitation(found, None)))
    }

    fn invitation_to(&self, guild: i32, user: i32) -> Result<Option<Invitation>, StoreError> {
        let found: Option<Columns> = self.conn()?.exec_first(
            format!(
                "SELECT {COLUMNS} FROM group_invitations i WHERE i.guild_id = ? AND i.user_id = ?"
            ),
            (guild, user),
        )?;
        Ok(found.map(|found| invitation(found, None)))
    }

    fn invitations_of(&self, user: i32) -> Result<Vec<Invitation>, StoreError> {
        let rows: Vec<FromWhom> = self.conn()?.exec(
            format!(
                "SELECT {COLUMNS}, u.username FROM group_invitations i \
                 LEFT JOIN users u ON u.id = i.inviter_id WHERE i.user_id = ? ORDER BY i.id DESC"
            ),
            (user,),
        )?;
        let rows = rows.into_iter().map(|(a, b, c, inviter, e, f, name)| {
            invitation((a, b, c, inviter, e, f), name.filter(|_| inviter != 0))
        });
        Ok(rows.collect())
    }

    fn asked_to_join(&self, guild: i32) -> Result<Vec<(i32, i32)>, StoreError> {
        Ok(self.conn()?.exec(
            "SELECT id, user_id FROM group_invitations WHERE guild_id = ? ORDER BY id",
            (guild,),
        )?)
    }

    fn count_invitations(&self, user: i32) -> Result<i32, StoreError> {
        count(&mut self.conn()?, user)
    }

    fn drop_invitation(&self, id: i32) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        let written = conn.exec_iter("DELETE FROM group_invitations WHERE id = ?", (id,))?;
        Ok(written.affected_rows() > 0)
    }

    fn drop_invitations_of(&self, user: i32) -> Result<(), StoreError> {
        Ok(self
            .conn()?
            .exec_drop("DELETE FROM group_invitations WHERE user_id = ?", (user,))?)
    }

    fn accept_invitation(
        &self,
        invitation: &Invitation,
        was: Option<Tie>,
        now: i64,
    ) -> Result<(), StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let statement = if was.is_some() {
            "UPDATE guilds_members SET level_id = 2, member_since = ? \
             WHERE guild_id = ? AND user_id = ? AND level_id = 3"
        } else {
            "INSERT INTO guilds_members (member_since, guild_id, user_id, level_id) \
             VALUES (?, ?, ?, 2)"
        };
        work.exec_drop(statement, (now, invitation.guild, invitation.user))?;
        work.exec_drop(
            "DELETE FROM group_invitations WHERE id = ?",
            (invitation.id,),
        )?;
        Ok(work.commit()?)
    }

    fn invited(&self, guild: i32, leaf: &Leaf) -> Result<(Vec<Invited>, i32), StoreError> {
        let query = pattern(&leaf.query);
        let mut conn = self.conn()?;
        let rows: Vec<ToWhom> = conn.exec(
            format!(
                "SELECT {COLUMNS}, u.username, u.look FROM group_invitations i \
                 JOIN users u ON u.id = i.user_id \
                 WHERE i.guild_id = :guild AND u.username LIKE :query \
                 ORDER BY i.id DESC LIMIT :from, :most"
            ),
            params! {
                "guild" => guild,
                "query" => &query,
                "from" => leaf.page.saturating_mul(PER_PAGE),
                "most" => PER_PAGE,
            },
        )?;
        let count: Option<i32> = conn.exec_first(
            "SELECT COUNT(*) FROM group_invitations i JOIN users u ON u.id = i.user_id \
             WHERE i.guild_id = ? AND u.username LIKE ?",
            (guild, query),
        )?;
        let rows = rows
            .into_iter()
            .map(|(a, b, c, d, e, f, name, figure)| Invited {
                invitation: invitation((a, b, c, d, e, f), None),
                name,
                figure,
            });
        Ok((rows.collect(), count.unwrap_or(0)))
    }

    fn may_be_invited(&self, user: i32) -> Result<Openness, StoreError> {
        let found: Option<i32> = self.conn()?.exec_first(
            "SELECT group_invite_mode FROM users_settings WHERE user_id = ?",
            (user,),
        )?;
        Ok(found.and_then(Openness::numbered).unwrap_or_default())
    }

    fn set_may_be_invited(&self, user: i32, by: Openness) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        conn.exec_drop(
            "UPDATE users_settings SET group_invite_mode = ? WHERE user_id = ?",
            (by.number(), user),
        )?;
        let found: Option<i32> =
            conn.exec_first("SELECT 1 FROM users_settings WHERE user_id = ?", (user,))?;
        Ok(found.is_some())
    }

    fn is_close(&self, user: i32, friend: i32) -> Result<bool, StoreError> {
        let relation: Option<i32> = self.conn()?.exec_first(
            "SELECT relation FROM messenger_friendships \
             WHERE user_one_id = ? AND user_two_id = ? LIMIT 1",
            (user, friend),
        )?;
        Ok(relation.is_some_and(|relation| relation > 0))
    }

    fn is_blocked(&self, user: i32, other: i32) -> Result<bool, StoreError> {
        let found: Option<i32> = self.conn()?.exec_first(
            "SELECT 1 FROM users_blocked \
             WHERE (user_id = ? AND target_id = ?) OR (user_id = ? AND target_id = ?) LIMIT 1",
            (user, other, other, user),
        )?;
        Ok(found.is_some())
    }

    fn ties_of(&self, user: i32) -> Result<Vec<(i32, Tie, i64)>, StoreError> {
        let rows: Vec<(i32, i32, i64)> = self.conn()?.exec(
            "SELECT guild_id, level_id, member_since FROM guilds_members \
             WHERE user_id = ? AND level_id < 3 ORDER BY guild_id",
            (user,),
        )?;
        let rows = rows.into_iter();
        Ok(rows
            .map(|(guild, level, since)| (guild, Tie::numbered(level), since))
            .collect())
    }

    fn trending(&self, search: &Search, since: i64) -> Result<(Vec<(i32, i32)>, i32), StoreError> {
        let query = pattern(&search.query);
        let mut conn = self.conn()?;
        let rows = conn.exec(
            "SELECT g.id, COUNT(m.id) AS joined FROM guilds g \
             JOIN guilds_members m ON m.guild_id = g.id \
             WHERE m.member_since > ? AND m.level_id < 3 AND g.name LIKE ? \
             GROUP BY g.id ORDER BY joined DESC, g.id DESC LIMIT ?, ?",
            (
                since,
                &query,
                search.chunk.saturating_mul(PER_CHUNK),
                PER_CHUNK,
            ),
        )?;
        let count: Option<i32> = conn.exec_first(
            "SELECT COUNT(DISTINCT g.id) FROM guilds g \
             JOIN guilds_members m ON m.guild_id = g.id \
             WHERE m.member_since > ? AND m.level_id < 3 AND g.name LIKE ?",
            (since, query),
        )?;
        Ok((rows, count.unwrap_or(0)))
    }

    fn newest(&self, search: &Search) -> Result<(Vec<i32>, i32), StoreError> {
        let query = pattern(&search.query);
        let mut conn = self.conn()?;
        let rows = conn.exec(
            "SELECT id FROM guilds WHERE name LIKE ? \
             ORDER BY date_created DESC, id DESC LIMIT ?, ?",
            (&query, search.chunk.saturating_mul(PER_CHUNK), PER_CHUNK),
        )?;
        let count: Option<i32> =
            conn.exec_first("SELECT COUNT(*) FROM guilds WHERE name LIKE ?", (query,))?;
        Ok((rows, count.unwrap_or(0)))
    }
}
