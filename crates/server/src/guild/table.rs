//! Groups in the database.

use mysql::prelude::Queryable;
use mysql::{Params, Transaction, TxOpts, params};
use octane_persistence::{PooledConn, Prepared};

use super::badge::{Part, PartKind};
use super::forum::{Reach, Rules};
use super::records::{GuildRecords, Made};
use super::{Candidate, Charter, Guild, Leaf, Member, Openness, PER_PAGE, Tie};
use crate::club::{Club, table::membership};
use crate::purse::{Booking, Currency, Verdict, table::book_within};
use crate::shop::till::id_of;
use crate::store::{Columns, MySqlStore, StoreError, escaped};

type Conn = Prepared<PooledConn>;
type Work<'a> = Prepared<Transaction<'a>>;

/// What is read of somebody who is something to a group.
const MEMBER: &str = "SELECT u.id, u.username, u.look, m.member_since, m.level_id \
     FROM guilds_members m JOIN users u ON u.id = m.user_id";

/// What goes with a group, and in which order it does.
const GOES_WITH_IT: [&str; 9] = [
    "UPDATE users_settings SET guild_id = 0 WHERE guild_id = ?",
    "DELETE FROM guild_forum_views WHERE guild_id = ?",
    "DELETE c FROM guilds_forums_comments c JOIN guilds_forums_threads t ON t.id = c.thread_id \
     WHERE t.guild_id = ?",
    "DELETE FROM guilds_forums_threads WHERE guild_id = ?",
    "DELETE FROM guilds_members WHERE guild_id = ?",
    "DELETE FROM group_invitations WHERE guild_id = ?",
    "UPDATE rooms SET guild_id = 0 WHERE guild_id = ?",
    "UPDATE items SET guild_id = 0 WHERE guild_id = ?",
    "DELETE FROM guilds WHERE id = ?",
];

/// What goes with its forum.
const GOES_WITH_FORUM: [&str; 3] = [
    "DELETE FROM guilds_forums_comments WHERE thread_id IN \
         (SELECT id FROM guilds_forums_threads WHERE guild_id = ?)",
    "DELETE FROM guilds_forums_threads WHERE guild_id = ?",
    "DELETE FROM guild_forum_views WHERE guild_id = ?",
];

fn member((user, name, figure, since, level): (i32, String, String, i64, i32)) -> Member {
    Member {
        user,
        name,
        figure,
        since,
        tie: Tie::numbered(level),
    }
}

fn guild(row: &mut Columns) -> Result<Guild, StoreError> {
    let openness = row.get("state")?;
    Ok(Guild {
        id: row.get("id")?,
        name: row.get("name")?,
        description: row.get("description")?,
        openness: Openness::numbered(openness).ok_or_else(|| StoreError::Column {
            column: "state",
            problem: format!("{openness} is nothing a group can be"),
        })?,
        room: row.get("room_id")?,
        room_name: row.get("room_name")?,
        room_owner: row.get("room_owner")?,
        owner: row.get("user_id")?,
        owner_name: row.get("username")?,
        colours: (row.get("color_one")?, row.get("color_two")?),
        badge: row.get("badge")?,
        made: row.get("date_created")?,
        members_decorate: row.flag("rights")?,
        has_forum: row.flag("forum")?,
        rules: Rules {
            read: reach(row, "read_forum")?,
            post: reach(row, "post_messages")?,
            start: reach(row, "post_threads")?,
            moderate: reach(row, "mod_forum")?,
        },
        members_invite: row.flag("allow_private_invitations")?,
        members: row.get("members")?,
        asking: row.get("asking")?,
    })
}

/// Who may do something in the forum of a group.
fn reach(row: &mut Columns, column: &'static str) -> Result<Reach, StoreError> {
    let name: String = row.get(column)?;
    Reach::named(&name).ok_or_else(|| StoreError::Column {
        column,
        problem: format!("{name} is nobody"),
    })
}

/// Which of those who are something to a group are on a page of this kind.
const fn level(level: i32) -> &'static str {
    match level {
        3 => "m.level_id = 4",
        2 => "m.level_id = 3",
        1 => "m.level_id IN (0, 1)",
        _ => "m.level_id BETWEEN 0 AND 2",
    }
}

/// Has a group made, if it can be paid for and its room still has none.
fn found(work: &mut Work<'_>, charter: &Charter, now: i64) -> Result<Option<Made>, StoreError> {
    let bookings: Vec<Booking> = (charter.price > 0)
        .then(|| {
            Booking::grant(
                charter.user,
                Currency::CREDITS,
                charter.price.saturating_neg(),
                "economy.api.credits",
            )
        })
        .into_iter()
        .collect();
    let paid = if bookings.is_empty() {
        Vec::new()
    } else {
        let Verdict::Done(lines) = book_within(work, &bookings)? else {
            return Ok(None);
        };
        let amounts = bookings.iter().map(|b| (b.currency, b.amount));
        amounts
            .zip(lines)
            .map(|((currency, amount), line)| (currency, amount, line))
            .collect()
    };

    let written = work.exec_iter(
        "INSERT INTO guilds (name, description, room_id, user_id, color_one, color_two, badge, \
             date_created) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        (
            &charter.name,
            &charter.description,
            charter.room,
            charter.user,
            charter.colours.0,
            charter.colours.1,
            &charter.badge,
            now,
        ),
    )?;
    let id = id_of(&written);
    drop(written);
    work.exec_drop(
        "INSERT INTO guilds_members (guild_id, user_id, level_id, member_since) \
         VALUES (?, ?, 0, ?)",
        (id, charter.user, now),
    )?;
    // The website may have given it one, or it may have been bought.
    let given = work.exec_iter(
        "UPDATE rooms SET guild_id = ? WHERE id = ? AND owner_id = ? AND guild_id = 0",
        (id, charter.room, charter.user),
    )?;
    let is_given = given.affected_rows() == 1;
    drop(given);
    if !is_given {
        return Ok(None);
    }
    Ok(one(work, id)?.map(|guild| (guild, paid)))
}

fn one<C: Queryable>(conn: &mut Prepared<C>, id: i32) -> Result<Option<Guild>, StoreError> {
    Ok(several(conn, &[id])?.pop())
}

/// Those of these groups that have an owner and a room, in this order.
fn several<C: Queryable>(conn: &mut Prepared<C>, ids: &[i32]) -> Result<Vec<Guild>, StoreError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let marks = vec!["?"; ids.len()].join(", ");
    let rows = conn.exec(
        format!(
            "SELECT g.id, g.name, g.description, g.state, g.room_id, r.name AS room_name, \
                 r.owner_id AS room_owner, g.read_forum, g.post_messages, g.post_threads, \
                 g.mod_forum, \
                 g.user_id, u.username, g.color_one, g.color_two, g.badge, g.date_created, \
                 g.rights, g.forum, g.allow_private_invitations, \
                 (SELECT COUNT(*) FROM guilds_members WHERE guild_id = g.id AND level_id < 3) \
                     AS members, \
                 (SELECT COUNT(*) FROM guilds_members WHERE guild_id = g.id AND level_id = 3) \
                     AS asking \
             FROM guilds g JOIN users u ON u.id = g.user_id JOIN rooms r ON r.id = g.room_id \
             WHERE g.id IN ({marks})"
        ),
        ids.to_vec(),
    )?;
    let guilds: Result<Vec<Guild>, StoreError> = rows
        .into_iter()
        .map(|row| guild(&mut Columns(row)))
        .collect();
    let mut guilds = guilds?;
    guilds.sort_by_key(|guild| ids.iter().position(|&id| id == guild.id));
    Ok(guilds)
}

/// Deletes what goes with a group, or a part of it, or nothing.
fn delete(conn: &mut Conn, guild: i32, statements: &[&str]) -> Result<(), StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    for &statement in statements {
        work.exec_drop(statement, (guild,))?;
    }
    Ok(work.commit()?)
}

/// Whether something was written about a row.
fn is_one(conn: &mut Conn, statement: &str, of: (i32, i32, i32)) -> Result<bool, StoreError> {
    Ok(conn.exec_iter(statement, of)?.affected_rows() > 0)
}

/// Has somebody be something else to a group, and no longer show it with their name. Says whether they were what they are said
/// to have been.
fn part(conn: &mut Conn, statement: &str, of: (i32, i32, i32)) -> Result<bool, StoreError> {
    let (guild, user, _) = of;
    let mut work = conn.transaction(TxOpts::default())?;
    if work.exec_iter(statement, of)?.affected_rows() == 0 {
        return Ok(false);
    }
    work.exec_drop(
        "UPDATE users_settings SET guild_id = 0 WHERE user_id = ? AND guild_id = ?",
        (user, guild),
    )?;
    work.commit()?;
    Ok(true)
}

impl GuildRecords for MySqlStore {
    fn guild_parts(&self) -> Result<Vec<Part>, StoreError> {
        let rows: Vec<(i32, String, String, String)> = self.conn()?.exec(
            "SELECT id, firstvalue, secondvalue, type FROM guilds_elements",
            (),
        )?;
        let parts = rows.into_iter().filter_map(|(id, first, second, kind)| {
            let Some(kind) = PartKind::named(&kind) else {
                tracing::warn!(id, kind, "a badge has no such part");
                return None;
            };
            Some(Part {
                kind,
                id,
                first,
                second,
            })
        });
        Ok(parts.collect())
    }

    fn guild_badges(&self) -> Result<Vec<String>, StoreError> {
        Ok(self.conn()?.exec("SELECT DISTINCT badge FROM guilds", ())?)
    }

    fn guilds(&self, guilds: &[i32]) -> Result<Vec<Guild>, StoreError> {
        several(&mut self.conn()?, guilds)
    }

    fn guild(&self, guild: i32) -> Result<Option<Guild>, StoreError> {
        one(&mut self.conn()?, guild)
    }

    fn guilds_of(&self, user: i32) -> Result<Vec<i32>, StoreError> {
        of(&mut self.conn()?, user)
    }

    fn guilds_owned_by(&self, owner: i32) -> Result<Vec<Guild>, StoreError> {
        let mut conn = self.conn()?;
        let guilds: Vec<i32> = conn.exec(
            "SELECT id FROM guilds WHERE user_id = ? ORDER BY id",
            (owner,),
        )?;
        several(&mut conn, &guilds)
    }

    fn count_guilds_of(&self, user: i32) -> Result<i32, StoreError> {
        let count: Option<i32> = self.conn()?.exec_first(
            "SELECT COUNT(*) FROM guilds_members WHERE user_id = ? AND level_id < 3",
            (user,),
        )?;
        Ok(count.unwrap_or(0))
    }

    fn tie(&self, guild: i32, user: i32) -> Result<Option<Member>, StoreError> {
        let found = self.conn()?.exec_first(
            format!("{MEMBER} WHERE m.guild_id = ? AND m.user_id = ? LIMIT 1"),
            (guild, user),
        )?;
        Ok(found.map(member))
    }

    fn guild_members(&self, guild: i32, leaf: &Leaf) -> Result<(Vec<Member>, i32), StoreError> {
        let level = level(leaf.level);
        let query = format!("%{}%", escaped(&leaf.query));
        let mut conn = self.conn()?;
        let members = conn.exec(
            format!(
                "{MEMBER} WHERE m.guild_id = :guild AND {level} AND u.username LIKE :query \
                 ORDER BY m.level_id, m.member_since LIMIT :from, :most"
            ),
            params! {
                "guild" => guild,
                "query" => &query,
                "from" => leaf.page.saturating_mul(PER_PAGE),
                "most" => PER_PAGE,
            },
        )?;
        let count: Option<i32> = conn.exec_first(
            format!(
                "SELECT COUNT(*) FROM guilds_members m JOIN users u ON u.id = m.user_id \
                 WHERE m.guild_id = ? AND {level} AND u.username LIKE ?"
            ),
            (guild, query),
        )?;
        let members = members.into_iter().map(member).collect();
        Ok((members, count.unwrap_or(0)))
    }

    fn asking(&self, guild: i32, most: i32) -> Result<Vec<i32>, StoreError> {
        Ok(self.conn()?.exec(
            "SELECT user_id FROM guilds_members WHERE guild_id = ? AND level_id = 3 \
             ORDER BY id LIMIT ?",
            (guild, most),
        )?)
    }

    fn rooms_without_guild(&self, owner: i32) -> Result<Vec<Candidate>, StoreError> {
        let rooms: Vec<(i32, String, bool)> = self.conn()?.exec(
            "SELECT r.id, r.name, EXISTS(SELECT 1 FROM room_rights WHERE room_id = r.id) \
             FROM rooms r WHERE r.owner_id = ? AND r.guild_id = 0 ORDER BY r.id DESC",
            (owner,),
        )?;
        let rooms = rooms
            .into_iter()
            .map(|(id, name, has_right_holders)| Candidate {
                id,
                name,
                has_right_holders,
            });
        Ok(rooms.collect())
    }

    fn guild_of_room(&self, room: i32) -> Result<Option<(i32, i32)>, StoreError> {
        Ok(self
            .conn()?
            .exec_first("SELECT owner_id, guild_id FROM rooms WHERE id = ?", (room,))?)
    }

    fn found_guild(&self, charter: &Charter, now: i64) -> Result<Option<Made>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let made = found(&mut work, charter, now)?;
        if made.is_some() {
            work.commit()?;
        } else {
            work.rollback()?;
        }
        Ok(made)
    }

    fn set_guild(&self, guild: &Guild) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE guilds SET name = ?, description = ?, state = ?, rights = ?, color_one = ?, \
                 color_two = ?, badge = ?, forum = ?, allow_private_invitations = ?, \
                 read_forum = ?, post_messages = ?, post_threads = ?, mod_forum = ? WHERE id = ?",
            Params::Positional(vec![
                (&guild.name).into(),
                (&guild.description).into(),
                guild.openness.number().into(),
                switch(guild.members_decorate).into(),
                guild.colours.0.into(),
                guild.colours.1.into(),
                (&guild.badge).into(),
                switch(guild.has_forum).into(),
                guild.members_invite.into(),
                guild.rules.read.name().into(),
                guild.rules.post.name().into(),
                guild.rules.start.name().into(),
                guild.rules.moderate.name().into(),
                guild.id.into(),
            ]),
        )?)
    }

    fn enter_guild(&self, guild: i32, user: i32, tie: Tie, now: i64) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "INSERT INTO guilds_members (guild_id, user_id, member_since, level_id) \
             VALUES (?, ?, ?, ?)",
            (guild, user, now, tie.number()),
        )?)
    }

    fn let_into_guild(&self, guild: i32, user: i32, now: i64) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        let written = conn.exec_iter(
            "UPDATE guilds_members SET level_id = 2, member_since = ? \
             WHERE guild_id = ? AND user_id = ? AND level_id = 3",
            (now, guild, user),
        )?;
        Ok(written.affected_rows() > 0)
    }

    fn change_tie(&self, guild: i32, user: i32, from: Tie, to: Tie) -> Result<bool, StoreError> {
        let change = if to.rank().is_some() { is_one } else { part };
        let to = to.number();
        change(
            &mut self.conn()?,
            &format!(
                "UPDATE guilds_members SET level_id = {to} \
                 WHERE guild_id = ? AND user_id = ? AND level_id = ? LIMIT 1"
            ),
            (guild, user, from.number()),
        )
    }

    fn leave_guild(&self, guild: i32, user: i32, was: Tie) -> Result<bool, StoreError> {
        part(
            &mut self.conn()?,
            "DELETE FROM guilds_members \
             WHERE guild_id = ? AND user_id = ? AND level_id = ? LIMIT 1",
            (guild, user, was.number()),
        )
    }

    fn wear_guild(&self, user: i32, guild: i32) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE users_settings SET guild_id = ? WHERE user_id = ?",
            (guild, user),
        )?)
    }

    fn delete_guild(&self, guild: i32) -> Result<(), StoreError> {
        delete(&mut self.conn()?, guild, &GOES_WITH_IT)
    }

    fn clear_forum(&self, guild: i32) -> Result<(), StoreError> {
        delete(&mut self.conn()?, guild, &GOES_WITH_FORUM)
    }

    fn count_furniture(&self, room: i32, user: i32) -> Result<i32, StoreError> {
        let count: Option<i32> = self.conn()?.exec_first(
            "SELECT COUNT(*) FROM items WHERE room_id = ? AND user_id = ?",
            (room, user),
        )?;
        Ok(count.unwrap_or(0))
    }

    fn is_in_room(&self, item: i32, room: i32) -> Result<bool, StoreError> {
        let found: Option<i32> = self.conn()?.exec_first(
            "SELECT id FROM items WHERE id = ? AND room_id = ?",
            (item, room),
        )?;
        Ok(found.is_some())
    }

    fn is_in_club(&self, user: i32, now: i64) -> Result<bool, StoreError> {
        Ok(membership(&mut self.conn()?, user, Club::Habbo)?.runs(now))
    }
}

/// The groups somebody is in, by their numbers. The emulator looks no further than a hundred.
pub(crate) fn of(conn: &mut Conn, user: i32) -> Result<Vec<i32>, StoreError> {
    let mut guilds: Vec<i32> = conn.exec(
        "SELECT guild_id FROM guilds_members WHERE user_id = ? AND level_id < 3 LIMIT 100",
        (user,),
    )?;
    guilds.sort_unstable();
    guilds.dedup();
    Ok(guilds)
}

/// How the database has a switch, which is a text in some hotels and a number in none.
const fn switch(is_on: bool) -> &'static str {
    if is_on { "1" } else { "0" }
}
