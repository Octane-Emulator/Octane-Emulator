//! What the staff's own window asks, in the database.

use mysql::{Params, Row, TxOpts, Value, params};
use octane_persistence::{PooledConn, Prepared};

use super::records::{HousekeepingRecords, Permission, Permissions, RankChange, TEMPORARY};
use super::{Citizen, LogLine, Sheet, Tallies};
use crate::club::table::membership;
use crate::club::{Club, Membership};
use crate::moderation::records::{Deed, ModerationRecords as _};
use crate::reception::table::END_RESETS;
use crate::shop::NewBadge;
use crate::shop::till;
use crate::store::{Columns, MySqlStore, StoreError, escaped};
use crate::wired::api::{Enough, boxes};

type Conn = Prepared<PooledConn>;

/// How many pictures are on a page.
const A_PAGE: i32 = 60;
/// How far back the hours and the days go, the one that has begun with them.
const HOURS: i64 = 24;
const DAYS: i64 = 14;
const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;
/// How many ranks are ended at once.
const RANKS_AT_ONCE: i32 = 100;
/// The column how much a rank has of a permission is in begins like this.
const RANK_COLUMN: &str = "rank_";

/// How often anything was done to somebody. A moderator's usual is a sanction, and a caution or a ban as well. A hotel has had
/// sanctions for longer than cautions, so whichever there are more of counts. Locks on trading are sanctions only, and what is
/// done from the staff's own window is only in the book, but for bans.
const PUNISHMENTS: &str = "SELECT GREATEST((SELECT COUNT(*) FROM bans WHERE user_id = :target) \
             + (SELECT COUNT(*) FROM user_cautions WHERE user_id = :target AND type <> 'BAN'), \
         (SELECT COUNT(*) FROM sanctions \
             WHERE habbo_id = :target AND trade_locked_until = 0)) \
         + (SELECT COUNT(*) FROM sanctions \
             WHERE habbo_id = :target AND trade_locked_until > 0) \
         + (SELECT COUNT(*) FROM housekeeping_log \
             WHERE target_type = 'user' AND target_id = :target AND success = 1 \
                 AND action IN ('user.mute', 'user.kick'))";

/// What a sheet is asked with, by who or what it is of and the time.
const fn question(sheet: Sheet) -> &'static str {
    match sheet {
        Sheet::SaidBy => {
            "SELECT l.timestamp, l.message FROM chatlogs_room l \
             INNER JOIN users ON users.id = l.user_from_id \
             WHERE l.user_from_id = :target ORDER BY l.timestamp DESC LIMIT 150"
        }
        Sheet::SaidIn => {
            "SELECT l.timestamp, users.username, l.message FROM chatlogs_room l \
             INNER JOIN users ON users.id = l.user_from_id \
             WHERE l.room_id = :target ORDER BY l.timestamp DESC LIMIT 150"
        }
        Sheet::VisitsOf => {
            "SELECT v.timestamp, rooms.name, v.room_id FROM room_enter_log v \
             INNER JOIN rooms ON rooms.id = v.room_id \
             WHERE v.user_id = :target ORDER BY v.timestamp DESC LIMIT 50"
        }
        Sheet::VisitsTo => {
            "SELECT v.timestamp, users.username FROM room_enter_log v \
             INNER JOIN users ON users.id = v.user_id \
             WHERE v.room_id = :target AND users.username <> '' ORDER BY v.timestamp DESC LIMIT 100"
        }
        Sheet::Doubles => {
            "SELECT u.id, u.username, u.last_online, u.ip_current FROM users u \
             INNER JOIN users them ON them.id = :target \
             WHERE (u.ip_register = them.ip_register OR u.ip_current = them.ip_current) \
                 AND u.id <> them.id ORDER BY u.id DESC LIMIT 50"
        }
        Sheet::Names => {
            "SELECT timestamp, new_name FROM namechange_log WHERE user_id = :target \
             ORDER BY timestamp DESC LIMIT 50"
        }
        Sheet::Sanctions => {
            "SELECT sanction_level, reason, probation_timestamp, trade_locked_until, \
                 IF(is_muted, mute_duration, 0) \
             FROM sanctions WHERE habbo_id = :target ORDER BY id"
        }
        Sheet::Punishments => PUNISHMENTS,
        Sheet::Notes => {
            "SELECT id, note, author_name, author_id, created_at FROM housekeeping_user_notes \
             WHERE user_id = :target ORDER BY id DESC LIMIT 100"
        }
        Sheet::TemporaryRank => {
            "SELECT rank_id, '', previous_rank_id, '', expires_at, set_by_name, reason \
             FROM user_temporary_ranks WHERE user_id = :target LIMIT 1"
        }
        Sheet::ToursOf => {
            "SELECT g.ended_at, IF(g.helper_id = :target, 'helper', 'newcomer'), \
                 IF(g.helper_id = :target, g.noob_id, g.helper_id), \
                 IF(g.helper_id = :target, newcomer.username, helper.username), g.recommended, \
                 IF(g.started_at > 0 AND g.ended_at >= g.started_at, g.ended_at - g.started_at, 0), \
                 g.messages, g.help_request \
             FROM guide_tours g LEFT JOIN users helper ON helper.id = g.helper_id \
                 LEFT JOIN users newcomer ON newcomer.id = g.noob_id \
             WHERE g.helper_id = :target OR g.noob_id = :target ORDER BY g.id DESC LIMIT 100"
        }
        Sheet::Private => {
            "SELECT ip_current, ip_register, mail, `rank` FROM users WHERE id = :target LIMIT 1"
        }
        Sheet::Bans => {
            "SELECT bans.user_id, target.username, bans.type, bans.ban_reason, bans.ban_expire, \
                 staff.username, bans.timestamp, bans.ip, bans.id \
             FROM bans LEFT JOIN users target ON target.id = bans.user_id \
                 LEFT JOIN users staff ON staff.id = bans.user_staff_id \
             WHERE bans.ban_expire > :now ORDER BY bans.timestamp DESC LIMIT 200"
        }
        Sheet::Guides => {
            "SELECT g.helper_id, MAX(u.username), COUNT(*) AS tours, SUM(g.recommended = 'yes'), \
                 SUM(g.recommended = 'no'), MAX(g.ended_at) AS last_tour \
             FROM guide_tours g LEFT JOIN users u ON u.id = g.helper_id WHERE g.helper_id > 0 \
             GROUP BY g.helper_id ORDER BY tours DESC, last_tour DESC LIMIT 100"
        }
        Sheet::Pictures => {
            "SELECT p.id, p.user_id, u.username, p.kind, p.file_name, p.created_at \
             FROM users_profile_images p JOIN users u ON u.id = p.user_id \
             WHERE p.removed_at IS NULL ORDER BY p.created_at DESC, p.id DESC \
             LIMIT :most OFFSET :first"
        }
        Sheet::Statistics => {
            "(SELECT 'activity' AS series, FLOOR(`timestamp` / 3600) * 3600 AS bucket, \
                 COUNT(DISTINCT user_id) AS value \
             FROM room_enter_log WHERE `timestamp` >= :hours_from GROUP BY bucket) \
             UNION ALL \
             (SELECT 'bans', FLOOR(`timestamp` / 86400) * 86400 AS bucket, COUNT(*) \
             FROM bans WHERE `timestamp` >= :days_from GROUP BY bucket) \
             ORDER BY series, bucket"
        }
        Sheet::Words => {
            "SELECT `key`, replacement, hide, report, mute, prefix_only FROM wordfilter \
             ORDER BY `key`"
        }
    }
}

fn answers(sheet: Sheet, target: i32, now: i64) -> Params {
    match sheet {
        Sheet::Pictures => params! {
            "most" => A_PAGE,
            "first" => target.max(0).saturating_mul(A_PAGE),
        },
        Sheet::Statistics => {
            let from = |each: i64, count: i64| (now.div_euclid(each) - (count - 1)) * each;
            params! { "hours_from" => from(HOUR, HOURS), "days_from" => from(DAY, DAYS) }
        }
        Sheet::Bans => params! { now },
        Sheet::Guides | Sheet::Words => Params::Empty,
        _ => params! { target },
    }
}

/// What is in a row, whatever that is, as a text.
fn texts(row: Row) -> Vec<String> {
    let text = |value| match value {
        Value::NULL => String::new(),
        Value::Bytes(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Value::Int(number) => number.to_string(),
        Value::UInt(number) => number.to_string(),
        Value::Float(number) => number.to_string(),
        Value::Double(number) => number.to_string(),
        value => value.as_sql(true),
    };
    row.unwrap().into_iter().map(text).collect()
}

fn permission(row: Row) -> Result<Permission, StoreError> {
    let ranks: Vec<(i32, usize)> = row
        .columns_ref()
        .iter()
        .enumerate()
        .filter_map(|(index, column)| {
            let name = column.name_str().to_lowercase();
            let rank = name.strip_prefix(RANK_COLUMN)?.parse().ok()?;
            Some((rank, index))
        })
        .collect();
    let ranks = ranks
        .into_iter()
        .map(|(rank, index)| {
            let value = row.get::<Option<i32>, _>(index).flatten();
            (rank, value.unwrap_or(0))
        })
        .collect();
    let mut row = Columns(row);
    Ok(Permission {
        name: row.get("permission_key")?,
        comment: row.get_or("comment", String::new())?,
        most: row.get("max_value")?,
        ranks,
    })
}

fn citizen(conn: &mut Conn, user: i32, now: i64) -> Result<Option<Citizen>, StoreError> {
    let row: Option<Row> = conn.exec_first(
        "SELECT u.id, u.username, u.motto, u.look, u.`rank` AS rank_id, u.online, u.last_online, \
             u.credits, u.mail, u.ip_current, u.account_created, s.achievement_score, \
             s.mute_end_timestamp, s.can_trade, \
             COALESCE((SELECT amount FROM users_currency WHERE user_id = u.id AND type = 0 LIMIT 1), 0) \
                 AS duckets, \
             COALESCE((SELECT amount FROM users_currency WHERE user_id = u.id AND type = 5 LIMIT 1), 0) \
                 AS diamonds, \
             COALESCE((SELECT MAX(trade_locked_until) FROM sanctions WHERE habbo_id = u.id), 0) \
                 AS locked_until, \
             EXISTS(SELECT 1 FROM bans WHERE user_id = u.id AND ban_expire >= :now \
                 AND type IN ('account', 'super')) AS is_banned, \
             (SELECT COUNT(*) FROM messenger_friendships WHERE user_one_id = u.id) AS friends, \
             (SELECT COUNT(*) FROM guilds_members m INNER JOIN guilds ON guilds.id = m.guild_id \
                 WHERE m.user_id = u.id AND m.level_id <= 2) AS guilds \
         FROM users u LEFT JOIN users_settings s ON s.user_id = u.id WHERE u.id = :user LIMIT 1",
        params! { user, now },
    )?;
    let Some(row) = row else {
        return Ok(None);
    };
    let mut row = Columns(row);
    Ok(Some(Citizen {
        id: row.get("id")?,
        name: row.get("username")?,
        motto: row.get("motto")?,
        figure: row.get("look")?,
        rank: row.get("rank_id")?,
        is_here: row.flag("online")?,
        last_here: row.get("last_online")?,
        money: [
            row.get("credits")?,
            row.get("duckets")?,
            row.get("diamonds")?,
        ],
        mail: row.get_or("mail", String::new())?,
        address: row.get("ip_current")?,
        is_banned: row.flag("is_banned")?,
        muted_until: row.get_or("mute_end_timestamp", 0)?,
        may_trade: row.get_or("can_trade", "1".to_owned())? != "0",
        trade_locked_until: row.get("locked_until")?,
        joined: row.get("account_created")?,
        achievement_score: row.get_or("achievement_score", 0)?,
        friends: row.get("friends")?,
        guilds: row.get("guilds")?,
        badges: conn.exec(
            "SELECT slot_id, badge_code FROM users_badges WHERE slot_id > 0 AND user_id = ? \
             ORDER BY slot_id",
            (user,),
        )?,
    }))
}

impl HousekeepingRecords for MySqlStore {
    fn deeds(&self, most: i32) -> Result<Vec<LogLine>, StoreError> {
        let rows: Vec<Row> = self.conn()?.exec(
            "SELECT id, timestamp, actor_id, actor_name, target_type, target_id, target_label, \
                 action, detail, success FROM housekeeping_log ORDER BY id DESC LIMIT ?",
            (most,),
        )?;
        let line = |row| {
            let mut row = Columns(row);
            Ok(LogLine {
                id: row.get("id")?,
                deed: Deed {
                    at: row.get("timestamp")?,
                    staff: (row.get("actor_id")?, row.get("actor_name")?),
                    target: row.get("target_type")?,
                    id: row.get("target_id")?,
                    label: row.get("target_label")?,
                    action: row.get("action")?,
                    detail: row.get("detail")?,
                },
                is_done: row.flag("success")?,
            })
        };
        rows.into_iter().map(line).collect()
    }

    fn citizen(&self, user: i32, now: i64) -> Result<Option<Citizen>, StoreError> {
        citizen(&mut self.conn()?, user, now)
    }

    fn tallies(&self, now: i64) -> Result<Tallies, StoreError> {
        let counts: Option<(i32, i32, i32, i32)> = self.conn()?.exec_first(
            "SELECT (SELECT COUNT(*) FROM users), (SELECT COUNT(*) FROM rooms), \
                 (SELECT COUNT(*) FROM support_tickets WHERE state IN (1, 2)), \
                 (SELECT COUNT(*) FROM bans WHERE timestamp > ?)",
            (now.saturating_sub(DAY),),
        )?;
        Ok(
            counts.map_or_else(Tallies::default, |(users, rooms, tickets, bans)| Tallies {
                users,
                rooms,
                tickets,
                bans,
            }),
        )
    }

    fn sheet(
        &self,
        sheet: Sheet,
        target: i32,
        now: i64,
    ) -> Result<Option<Vec<Vec<String>>>, StoreError> {
        let mut conn = self.conn()?;
        let whether_there = match sheet {
            Sheet::VisitsTo => Some("SELECT id FROM rooms WHERE id = ? LIMIT 1"),
            Sheet::Doubles | Sheet::Private => Some("SELECT id FROM users WHERE id = ? LIMIT 1"),
            _ => None,
        };
        if let Some(question) = whether_there {
            let there: Option<i32> = conn.exec_first(question, (target,))?;
            if there.is_none() {
                return Ok(None);
            }
        }
        let rows: Vec<Row> = conn.exec(question(sheet), answers(sheet, target, now))?;
        let mut rows: Vec<Vec<String>> = rows.into_iter().map(texts).collect();
        if sheet == Sheet::Words {
            // The database does not tell small letters from capitals.
            rows.sort();
        }
        Ok(Some(rows))
    }

    fn rooms_called(&self, name: &str, is_whole: bool, most: i32) -> Result<Vec<i32>, StoreError> {
        let mut conn = self.conn()?;
        Ok(if is_whole {
            conn.exec("SELECT id FROM rooms WHERE name = ? LIMIT ?", (name, most))?
        } else {
            let beginning = format!("{}%", escaped(name));
            conn.exec(
                "SELECT id FROM rooms WHERE name LIKE ? LIMIT ?",
                (beginning, most),
            )?
        })
    }

    fn room_made(&self, room: i32) -> Result<i64, StoreError> {
        let made: Option<i64> = self
            .conn()?
            .exec_first("SELECT date_created FROM rooms WHERE id = ?", (room,))?;
        Ok(made.unwrap_or(0))
    }

    fn hand_over_room(&self, room: i32, user: i32, name: &str) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        conn.exec_drop(
            "UPDATE rooms SET owner_id = ?, owner_name = ? WHERE id = ? LIMIT 1",
            (user, name, room),
        )?;
        // A room that was theirs already is not counted among those that were changed.
        let there: Option<i32> =
            conn.exec_first("SELECT id FROM rooms WHERE id = ? LIMIT 1", (room,))?;
        Ok(there.is_some())
    }

    fn give_items(
        &self,
        user: i32,
        article: i32,
        count: i32,
    ) -> Result<Result<(), Enough>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        if let Some(enough) = boxes::refuses(&mut work, user, article, count.into())? {
            work.rollback()?;
            return Ok(Err(enough));
        }
        for _ in 0..count {
            work.exec_drop(
                "INSERT INTO items (user_id, item_id, extra_data) VALUES (?, ?, '')",
                (user, article),
            )?;
        }
        work.commit()?;
        Ok(Ok(()))
    }

    fn end_club(&self, user: i32, now: i64) -> Result<Membership, StoreError> {
        let mut conn = self.conn()?;
        conn.exec_drop(
            "UPDATE users_subscriptions SET duration = GREATEST(0, ? - timestamp_start) \
             WHERE user_id = ? AND subscription_type = ? AND active = 1 \
                 AND timestamp_start + duration > ? \
             ORDER BY timestamp_start + duration DESC, id DESC LIMIT 1",
            (now, user, Club::Habbo.name(), now),
        )?;
        membership(&mut conn, user, Club::Habbo)
    }

    fn forbid_trading(&self, user: i32, reason: &str, until: i64) -> Result<bool, StoreError> {
        let there: Option<i32> = self.conn()?.exec_first(
            "SELECT user_id FROM users_settings WHERE user_id = ? LIMIT 1",
            (user,),
        )?;
        if there.is_none() {
            return Ok(false);
        }
        self.lock_trading(user, reason, until)?;
        Ok(true)
    }

    fn set_password(&self, user: i32, hash: &str) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        let changed = conn.exec_iter(
            "UPDATE users SET password = ?, auth_ticket = '', \
                 access_token_version = access_token_version + 1 WHERE id = ? LIMIT 1",
            (hash, user),
        )?;
        let is_there = changed.affected_rows() > 0;
        drop(changed);
        if is_there {
            conn.exec_drop(
                "UPDATE users_remember_families SET revoked = 1 WHERE user_id = ?",
                (user,),
            )?;
            conn.exec_drop(END_RESETS, (user,))?;
        }
        Ok(is_there)
    }

    fn rank_to_return_to(&self, user: i32) -> Result<Option<i32>, StoreError> {
        Ok(self.conn()?.exec_first(
            "SELECT previous_rank_id FROM user_temporary_ranks WHERE user_id = ? LIMIT 1",
            (user,),
        )?)
    }

    fn set_rank(&self, change: &RankChange) -> Result<Option<NewBadge>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let RankChange { user, rank, .. } = *change;
        let before: Option<i32> = work.exec_first(
            "SELECT `rank` FROM users WHERE id = ? LIMIT 1 FOR UPDATE",
            (user,),
        )?;
        work.exec_drop(
            "UPDATE users SET `rank` = ? WHERE id = ? LIMIT 1",
            (rank, user),
        )?;
        if let Some(term) = &change.term {
            work.exec_drop(
                "INSERT INTO user_temporary_ranks (user_id, rank_id, previous_rank_id, expires_at, \
                     set_by, set_by_name, reason, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?) \
                 ON DUPLICATE KEY UPDATE rank_id = VALUES(rank_id), \
                     expires_at = VALUES(expires_at), set_by = VALUES(set_by), \
                     set_by_name = VALUES(set_by_name), reason = VALUES(reason)",
                (
                    user,
                    rank,
                    term.then,
                    term.until,
                    change.by.0,
                    &change.by.1,
                    &term.why,
                    change.at,
                ),
            )?;
        } else {
            // Whatever they had for a while is not undone any more.
            work.exec_drop(
                "DELETE FROM user_temporary_ranks WHERE user_id = ? LIMIT 1",
                (user,),
            )?;
        }
        let badge = if let Some((old, new)) = &change.badges {
            if !old.is_empty() {
                work.exec_drop(
                    "DELETE FROM users_badges WHERE user_id = ? AND badge_code = ?",
                    (user, old),
                )?;
            }
            if new.is_empty() {
                None
            } else {
                till::award(&mut work, user, new)?
            }
        } else {
            None
        };
        let via = if change.term.is_some() {
            format!("{TEMPORARY} {}", change.via)
        } else {
            change.via.clone()
        };
        let before = before.filter(|before| *before > 0);
        work.exec_drop(
            "INSERT INTO permission_audit (timestamp, actor_id, actor_name, action, target_type, \
                 target_id, subject, old_value, new_value, via) \
             VALUES (?, ?, ?, 'rank_set', 'user', ?, 'rank', ?, ?, ?)",
            (
                change.at,
                change.by.0,
                &change.by.1,
                user,
                before.map_or_else(|| "-".to_owned(), |before| before.to_string()),
                rank.to_string(),
                via,
            ),
        )?;
        work.commit()?;
        Ok(badge)
    }

    fn ranks_over(&self, now: i64) -> Result<Vec<(i32, i32)>, StoreError> {
        Ok(self.conn()?.exec(
            "SELECT user_id, previous_rank_id FROM user_temporary_ranks WHERE expires_at <= ? \
             ORDER BY expires_at LIMIT ?",
            (now, RANKS_AT_ONCE),
        )?)
    }

    fn permissions(&self) -> Result<Permissions, StoreError> {
        let mut conn = self.conn()?;
        let ranks = conn.exec("SELECT id, rank_name FROM permission_ranks ORDER BY id", ())?;
        let rows: Vec<Row> = conn.exec(
            "SELECT * FROM permission_definitions ORDER BY permission_key",
            (),
        )?;
        let permissions: Result<_, _> = rows.into_iter().map(permission).collect();
        Ok((ranks, permissions?))
    }

    fn permission(&self, name: &str) -> Result<Option<Permission>, StoreError> {
        let row: Option<Row> = self.conn()?.exec_first(
            "SELECT * FROM permission_definitions WHERE permission_key = ? LIMIT 1",
            (name,),
        )?;
        row.map(permission).transpose()
    }

    fn count_ranked(&self, ranks: &[i32], except: i32) -> Result<i32, StoreError> {
        if ranks.is_empty() {
            return Ok(0);
        }
        // They are numbers, and so can be nothing else.
        let ranks: Vec<String> = ranks.iter().map(ToString::to_string).collect();
        let count: Option<i32> = self.conn()?.exec_first(
            format!(
                "SELECT COUNT(*) FROM users WHERE `rank` IN ({}) AND id <> ?",
                ranks.join(",")
            ),
            (except,),
        )?;
        Ok(count.unwrap_or(0))
    }

    fn set_permission(&self, name: &str, rank: i32, value: i32) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            format!(
                "UPDATE permission_definitions SET `{RANK_COLUMN}{rank}` = ? WHERE permission_key = ?"
            ),
            (value, name),
        )?)
    }

    fn banned_by(&self, ban: i32, now: i64) -> Result<Option<i32>, StoreError> {
        Ok(self.conn()?.exec_first(
            "SELECT user_id FROM bans WHERE id = ? AND ban_expire > ? LIMIT 1",
            (ban, now),
        )?)
    }

    fn revoke_ban(&self, ban: i32, now: i64) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        let changed = conn.exec_iter(
            "UPDATE bans SET ban_expire = ? WHERE id = ? AND ban_expire > ?",
            (now, ban, now),
        )?;
        Ok(changed.affected_rows() > 0)
    }

    fn add_note(&self, user: i32, by: (i32, &str), text: &str, now: i64) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "INSERT INTO housekeeping_user_notes (user_id, author_id, author_name, note, created_at) \
             VALUES (?, ?, ?, ?, ?)",
            (user, by.0, by.1, text, now),
        )?)
    }

    fn drop_note(&self, note: i32, user: i32, by: Option<i32>) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        let dropped = conn.exec_iter(
            "DELETE FROM housekeeping_user_notes \
             WHERE id = ? AND user_id = ? AND author_id = COALESCE(?, author_id)",
            (note, user, by),
        )?;
        Ok(dropped.affected_rows() > 0)
    }

    fn add_word(&self, word: &str, replacement: &str) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "INSERT INTO wordfilter (`key`, replacement) VALUES (?, ?) \
             ON DUPLICATE KEY UPDATE replacement = VALUES(replacement)",
            (word, replacement),
        )?)
    }

    fn coin_word(
        &self,
        word: &str,
        replacement: &str,
        is_for_prefixes: bool,
    ) -> Result<(), StoreError> {
        let is_for_prefixes = if is_for_prefixes { "1" } else { "0" };
        Ok(self.conn()?.exec_drop(
            "INSERT INTO wordfilter (`key`, replacement, prefix_only) VALUES (?, ?, ?)",
            (word, replacement, is_for_prefixes),
        )?)
    }

    fn drop_word(&self, word: &str) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        let dropped = conn.exec_iter("DELETE FROM wordfilter WHERE `key` = ?", (word,))?;
        Ok(dropped.affected_rows() > 0)
    }

    fn keep_settings(&self, settings: &[(&'static str, String)]) -> Result<(), StoreError> {
        let mut conn = self.conn()?;
        for (name, value) in settings {
            conn.exec_drop(
                "INSERT INTO emulator_settings (`key`, `value`) VALUES (?, ?) \
                 ON DUPLICATE KEY UPDATE `value` = VALUES(`value`)",
                (name, value),
            )?;
        }
        Ok(())
    }
}
