//! Looking after the hotel, in the database.

use mysql::params;
use octane_persistence::{PooledConn, Prepared};

use super::records::{Caution, Deed, Log, ModerationRecords, NewBan, Sanction, Tally};
use super::{
    Appeal, Banishment, Condition, Dossier, Double, Drawer, Handling, Heading, Kind, Line, Manual,
    Outcome, Portrait, Preset, Record, Step, Subject, Ticket, Topic, Visit, until,
};
use crate::shop::till::id_of;
use crate::store::{Columns, MySqlStore, StoreError};

type Conn = Prepared<PooledConn>;

/// How many lines of the evidence were said before the call for help, and how many after it.
const LINES_BEFORE: i32 = 120;
const LINES_AFTER: i32 = 30;

/// How much of a text fits in these columns. That of a call for help is shorter in older databases.
const TICKET_TEXT: usize = 2_000;
const BAN_REASON: usize = 200;
const REASON: usize = 255;
const LABEL: usize = 128;
const DETAIL: usize = 500;

/// How a line of chat is read: when, who, what they are called, and what.
type Said = (i64, i32, String, String);

/// As much of a text as fits.
fn first(text: &str, most: usize) -> String {
    text.chars().take(most).collect()
}

fn line((at, user, name, text): Said) -> Line {
    Line {
        at,
        user,
        name,
        text,
        is_marked: false,
    }
}

/// When something ends: 0 for what never does, or has long wrapped around.
fn end(stored: i64) -> i64 {
    if stored <= 0 || stored == i64::from(i32::MAX) {
        0
    } else {
        stored
    }
}

/// Puts what was read under its headings, which are in the order they were come by.
fn under<T>(rows: impl IntoIterator<Item = (i32, String, Option<T>)>) -> Vec<Heading<T>> {
    let mut headings: Vec<Heading<T>> = Vec::new();
    for (id, name, one) in rows {
        if let Some(heading) = headings.iter_mut().find(|heading| heading.id == id) {
            heading.under.extend(one);
        } else {
            headings.push(Heading {
                id,
                name,
                under: one.into_iter().collect(),
            });
        }
    }
    headings
}

fn presets(conn: &mut Conn) -> Result<Vec<Heading<Preset>>, StoreError> {
    type Row = (
        i32,
        String,
        Option<i32>,
        Option<String>,
        Option<String>,
        Option<i32>,
        Option<i32>,
    );
    let rows: Vec<Row> = conn.exec(
        "SELECT c.id, c.name, p.id, p.name, p.message, p.ban_for, p.mute_for \
         FROM support_issue_categories c \
         LEFT JOIN support_issue_presets p ON p.category = c.id \
         ORDER BY c.id, p.id",
        (),
    )?;
    Ok(under(rows.into_iter().map(
        |(heading, title, id, name, message, ban, mute)| {
            let preset = id.map(|id| Preset {
                id,
                name: name.unwrap_or_default(),
                message: message.unwrap_or_default(),
                ban: ban.unwrap_or(0),
                mute: mute.unwrap_or(0),
            });
            (heading, title, preset)
        },
    )))
}

fn topics(conn: &mut Conn) -> Result<Vec<Heading<Topic>>, StoreError> {
    type Row = (i32, String, i32, String, Option<String>, String, i32);
    let rows: Vec<Row> = conn.exec(
        "SELECT COALESCE(c.id, 0), COALESCE(c.name_internal, ''), t.id, \
             COALESCE(t.name_internal, ''), t.action, COALESCE(t.auto_reply, ''), \
             t.default_sanction \
         FROM support_cfh_topics t \
         LEFT JOIN support_cfh_categories c ON c.id = t.category_id \
         ORDER BY t.id",
        (),
    )?;
    Ok(under(rows.into_iter().map(
        |(heading, title, id, name, handling, reply, preset)| {
            let topic = Topic {
                id,
                name,
                handling: Handling::named(handling.as_deref().unwrap_or("")),
                reply,
                preset,
            };
            (heading, title, Some(topic))
        },
    )))
}

/// What was done to somebody, the oldest first.
pub(crate) fn sanctions(conn: &mut Conn, user: i32) -> Result<Vec<Sanction>, StoreError> {
    type Row = (i32, i32, i64, String, i64, bool, i64);
    let rows: Vec<Row> = conn.exec(
        "SELECT id, sanction_level, probation_timestamp, reason, trade_locked_until, is_muted, \
             mute_duration \
         FROM sanctions WHERE habbo_id = ? ORDER BY id",
        (user,),
    )?;
    Ok(rows
        .into_iter()
        .map(
            |(id, level, counts_until, reason, trade_locked_until, is_mute, muted_until)| {
                Sanction {
                    id,
                    level,
                    counts_until,
                    reason,
                    trade_locked_until,
                    is_mute,
                    muted_until,
                }
            },
        )
        .collect())
}

fn ticket(row: &mut Columns) -> Result<Ticket, StoreError> {
    let named = |row: &mut Columns, id, name| -> Result<(i32, String), StoreError> {
        Ok((row.get(id)?, row.get_or(name, String::new())?))
    };
    let mut ticket = Ticket {
        id: row.get("id")?,
        condition: Condition::numbered(row.get("state")?),
        kind: Kind(row.get("type")?),
        topic: row.get("category")?,
        made: row.get("timestamp")?,
        priority: row.get("score")?,
        sender: named(row, "sender_id", "sender_name")?,
        reported: named(row, "reported_id", "reported_name")?,
        moderator: named(row, "mod_id", "mod_name")?,
        room: row.get("room_id")?,
        text: row.get("issue")?,
        picked: Vec::new(),
        guild: row.get("group_id")?,
        thread: row.get("thread_id")?,
        post: row.get("comment_id")?,
        photo: row.get("photo_item_id")?,
        closed: row.get("closed_timestamp")?,
        is_acted_on: row.flag("sanctioned")?,
        appeal: Appeal::numbered(row.get("appeal_state")?),
        appeal_closed: row.get("appeal_resolved_timestamp")?,
    };
    // An appeal from before the emulator opened a ticket again for it.
    if ticket.is_appealed() && ticket.condition == Condition::Closed {
        ticket.reopen();
    }
    // Nobody has it.
    if ticket.moderator.0 <= 0 {
        ticket.moderator.1.clear();
        ticket.condition = Condition::Open;
    }
    Ok(ticket)
}

const TICKETS: &str = "SELECT t.*, sender.username AS sender_name, \
         reported.username AS reported_name, staff.username AS mod_name \
     FROM support_tickets t \
     LEFT JOIN users sender ON sender.id = t.sender_id \
     LEFT JOIN users reported ON reported.id = t.reported_id \
     LEFT JOIN users staff ON staff.id = t.mod_id ";

const BANS: &str = "SELECT bans.timestamp, COALESCE(target.username, ''), \
         COALESCE(staff.username, ''), CONVERT(bans.type USING utf8mb4), bans.ban_reason, \
         CAST(bans.ban_expire AS SIGNED) ";

fn bans(conn: &mut Conn, user: i32, drawer: Drawer) -> Result<Vec<Record>, StoreError> {
    let which = if drawer == Drawer::Bans {
        "FROM bans LEFT JOIN users target ON target.id = bans.user_id \
         LEFT JOIN users staff ON staff.id = bans.user_staff_id \
         WHERE bans.user_id = ?"
    } else {
        // The last there of everybody else who was banned on this machine.
        "FROM users me JOIN bans \
             ON bans.machine_id = CONVERT(me.machine_id USING utf8mb4) COLLATE utf8mb4_unicode_ci \
         LEFT JOIN users target ON target.id = bans.user_id \
         LEFT JOIN users staff ON staff.id = bans.user_staff_id \
         WHERE me.id = ? AND me.machine_id <> '' AND bans.user_id <> me.id \
         AND bans.id = (SELECT MAX(newest.id) FROM bans newest \
             WHERE newest.user_id = bans.user_id \
             AND newest.machine_id = CONVERT(me.machine_id USING utf8mb4) COLLATE utf8mb4_unicode_ci)"
    };
    let rows: Vec<(i64, String, String, String, String, i64)> = conn.exec(
        format!("{BANS}{which} ORDER BY bans.timestamp DESC, bans.id DESC LIMIT 100"),
        (user,),
    )?;
    let records = rows
        .into_iter()
        .map(|(at, name, staff, kind, reason, ends)| Record {
            at,
            name,
            staff,
            kind,
            reason,
            ends: end(ends),
        });
    Ok(records.collect())
}

fn cautions(conn: &mut Conn, user: i32) -> Result<(i32, Vec<Record>), StoreError> {
    let rows: Vec<(i64, String, String, String, String, i32)> = conn.exec(
        "SELECT c.created_at, COALESCE(target.username, ''), COALESCE(staff.username, ''), \
             c.type, c.reason, c.length_hours \
         FROM user_cautions c \
         LEFT JOIN users target ON target.id = c.user_id \
         LEFT JOIN users staff ON staff.id = c.staff_id \
         WHERE c.user_id = ? ORDER BY c.id DESC LIMIT 100",
        (user,),
    )?;
    let counted: Option<(i32, i32)> = conn.exec_first(
        "SELECT COALESCE((SELECT cfh_warnings FROM users_settings WHERE user_id = ? LIMIT 1), 0), \
             (SELECT COUNT(*) FROM user_cautions WHERE user_id = ?)",
        (user, user),
    )?;
    let (counted, written) = counted.unwrap_or_default();
    let records = rows
        .into_iter()
        .map(|(at, name, staff, kind, reason, hours)| Record {
            at,
            name,
            staff,
            kind,
            reason,
            ends: if at > 0 && hours > 0 {
                end(until(at, hours.saturating_mul(3600)))
            } else {
                0
            },
        });
    Ok((counted.saturating_sub(written).max(0), records.collect()))
}

fn subject(
    conn: &mut Conn,
    which: &str,
    whom: impl Into<mysql::Value>,
) -> Result<Option<Subject>, StoreError> {
    let found: Option<(i32, String, i32, String, String)> = conn.exec_first(
        format!(
            "SELECT id, username, `rank`, ip_current, machine_id FROM users WHERE {which} LIMIT 1"
        ),
        (whom.into(),),
    )?;
    Ok(found.map(|(user, name, rank, address, machine)| Subject {
        user,
        name,
        rank,
        address,
        machine,
    }))
}

/// What keeps somebody out by their own name.
fn ban(conn: &mut Conn, user: i32, now: i64) -> Result<Option<Banishment>, StoreError> {
    let row: Option<mysql::Row> = conn.exec_first(
        "SELECT * FROM bans WHERE user_id = ? AND ban_expire >= ? AND type IN ('account', 'super') \
         ORDER BY timestamp LIMIT 1",
        (user, now),
    )?;
    let Some(row) = row else {
        return Ok(None);
    };
    let mut row = Columns(row);
    Ok(Some(Banishment {
        reach: row.get("type")?,
        reason: row.get("ban_reason")?,
        staff: row.get("user_staff_id")?,
        at: row.get("timestamp")?,
        until: row.get("ban_expire")?,
        address: row.get("ip")?,
        machine: row.get("machine_id")?,
        topic: row.get("cfh_topic")?,
    }))
}

fn portrait(conn: &mut Conn, name: &str, now: i64) -> Result<Option<Portrait>, StoreError> {
    let row: Option<mysql::Row> = conn.exec_first(
        "SELECT id, username, motto, `rank` AS rank_id, mail, ip_register, ip_current, credits, \
             (SELECT COUNT(*) FROM bans WHERE user_id = users.id) AS bans \
         FROM users WHERE username = ? LIMIT 1",
        (name,),
    )?;
    let Some(row) = row else {
        return Ok(None);
    };
    let mut row = Columns(row);
    let user = row.get("id")?;
    let first_address: String = row.get("ip_register")?;
    let address: String = row.get("ip_current")?;
    let mut others: Vec<(i32, String, i64, i64)> = conn.exec(
        "SELECT id, username, account_created, last_online FROM users \
         WHERE (ip_register = ? OR ip_current = ?) AND id <> ? ORDER BY id DESC LIMIT 10",
        (&first_address, &address, user),
    )?;
    others.reverse();
    let others = others
        .into_iter()
        .map(|(user, name, joined, last_here)| Double {
            user,
            name,
            joined,
            last_here,
        });
    Ok(Some(Portrait {
        user,
        name: row.get("username")?,
        motto: row.get("motto")?,
        rank: row.get("rank_id")?,
        mail: row.get_or("mail", String::new())?,
        first_address,
        address,
        credits: row.get("credits")?,
        money: conn.exec(
            "SELECT type, amount FROM users_currency WHERE user_id = ? ORDER BY type",
            (user,),
        )?,
        bans: row.get("bans")?,
        ban: ban(conn, user, now)?,
        names: conn.exec(
            "SELECT timestamp, new_name FROM namechange_log WHERE user_id = ? \
             ORDER BY timestamp DESC LIMIT 3",
            (user,),
        )?,
        others: others.collect(),
    }))
}

impl ModerationRecords for MySqlStore {
    fn manual(&self) -> Result<Manual, StoreError> {
        let mut conn = self.conn()?;
        let clicks: Vec<(String, String)> = conn.exec(
            "SELECT CONVERT(type USING utf8mb4), preset FROM support_presets ORDER BY id",
            (),
        )?;
        let (for_people, for_rooms): (Vec<_>, Vec<_>) =
            clicks.into_iter().partition(|(kind, _)| kind == "user");
        let texts = |all: Vec<(String, String)>| all.into_iter().map(|(_, text)| text).collect();
        let steps: Vec<(i32, String, i32, i32)> = conn.exec(
            "SELECT level, CONVERT(type USING utf8mb4), hour_length, probation_days \
             FROM sanction_levels",
            (),
        )?;
        Ok(Manual {
            for_people: texts(for_people),
            for_rooms: texts(for_rooms),
            presets: presets(&mut conn)?,
            topics: topics(&mut conn)?,
            steps: steps
                .into_iter()
                .map(|(level, kind, hours, probation)| Step {
                    level,
                    kind,
                    hours,
                    probation,
                })
                .collect(),
        })
    }

    fn open_tickets(&self) -> Result<Vec<Ticket>, StoreError> {
        let which = "WHERE t.state <> 0 OR t.appeal_state = 1 ORDER BY t.id";
        let rows: Vec<mysql::Row> = self.conn()?.exec(format!("{TICKETS}{which}"), ())?;
        rows.into_iter()
            .map(|row| ticket(&mut Columns(row)))
            .collect()
    }

    fn file_ticket(&self, ticket: &Ticket) -> Result<i32, StoreError> {
        let mut conn = self.conn()?;
        let written = conn.exec_iter(
            "INSERT INTO support_tickets (state, type, timestamp, score, sender_id, reported_id, \
                 room_id, mod_id, issue, category, group_id, thread_id, comment_id, photo_item_id) \
             VALUES (:state, :type, :made, :score, :sender, :reported, :room, :moderator, \
                 LEFT(:text, COALESCE((SELECT character_maximum_length FROM information_schema.columns \
                     WHERE table_schema = DATABASE() AND table_name = 'support_tickets' \
                         AND column_name = 'issue'), 500)), \
                 :topic, :guild, :thread, :post, :photo)",
            params! {
                "state" => ticket.condition.number(),
                "type" => ticket.kind.0,
                "made" => ticket.made,
                "score" => ticket.priority,
                "sender" => ticket.sender.0,
                "reported" => ticket.reported.0,
                "room" => ticket.room,
                "moderator" => ticket.moderator.0,
                "text" => first(&ticket.text, TICKET_TEXT),
                "topic" => ticket.topic,
                "guild" => ticket.guild,
                "thread" => ticket.thread,
                "post" => ticket.post,
                "photo" => ticket.photo,
            },
        )?;
        let id = id_of(&written);
        drop(written);
        conn.exec_drop(
            "UPDATE users_settings SET cfh_send = cfh_send + 1 WHERE user_id = ?",
            (ticket.sender.0,),
        )?;
        Ok(id)
    }

    fn set_ticket(&self, ticket: &Ticket) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE support_tickets SET state = ?, mod_id = ?, category = ?, \
                 closed_timestamp = ?, sanctioned = ?, appeal_state = ?, \
                 appeal_resolved_timestamp = ? WHERE id = ?",
            (
                ticket.condition.number(),
                ticket.moderator.0,
                ticket.topic,
                ticket.closed,
                ticket.is_acted_on,
                ticket.appeal.number(),
                ticket.appeal_closed,
                ticket.id,
            ),
        )?)
    }

    fn subject(&self, user: i32) -> Result<Option<Subject>, StoreError> {
        subject(&mut self.conn()?, "id = ?", user)
    }

    fn subject_called(&self, name: &str) -> Result<Option<Subject>, StoreError> {
        subject(&mut self.conn()?, "username = ?", name)
    }

    fn portrait(&self, name: &str, now: i64) -> Result<Option<Portrait>, StoreError> {
        portrait(&mut self.conn()?, name, now)
    }

    fn lift_bans(
        &self,
        name: &str,
        (staff, rank): (i32, i32),
        remark: &str,
        now: i64,
    ) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        let lifted = conn.exec_iter(
            "UPDATE bans INNER JOIN users ON bans.user_id = users.id \
                 LEFT JOIN users staff ON staff.id = bans.user_staff_id \
             SET bans.ban_expire = :now, \
                 bans.ban_reason = LEFT(CONCAT(:remark, ': ', bans.ban_reason), :longest) \
             WHERE users.username = :name AND bans.ban_expire > :now \
                 AND (staff.id IS NULL OR staff.id = :staff OR staff.`rank` <= :rank)",
            params! {
                "now" => now,
                "remark" => remark,
                "longest" => BAN_REASON,
                "name" => name,
                "staff" => staff,
                "rank" => rank,
            },
        )?;
        Ok(lifted.affected_rows() > 0)
    }

    fn dossier(&self, user: i32, now: i64) -> Result<Option<Dossier>, StoreError> {
        let row: Option<mysql::Row> = self.conn()?.exec_first(
            "SELECT u.id, u.username, u.look, u.account_created, u.last_online, u.online, u.mail, \
                 u.`rank` AS rank_id, s.cfh_send, s.cfh_abusive, s.cfh_warnings, s.tradelock_amount, \
                 (SELECT COUNT(*) FROM bans WHERE user_id = u.id) AS bans, \
                 COALESCE((SELECT MAX(trade_locked_until) FROM sanctions \
                     WHERE habbo_id = u.id AND trade_locked_until > :now), 0) AS locked_until, \
                 COALESCE((SELECT MAX(timestamp) FROM logs_shop_purchases \
                     WHERE user_id = u.id), 0) AS last_purchase, \
                 (SELECT COUNT(DISTINCT user_id) FROM bans \
                     WHERE machine_id = CONVERT(u.machine_id USING utf8mb4) COLLATE utf8mb4_unicode_ci \
                         AND u.machine_id <> '' AND user_id <> u.id) \
                     AS linked_bans, \
                 GREATEST( \
                     COALESCE((SELECT MAX(created_at) FROM user_cautions WHERE user_id = u.id), 0), \
                     COALESCE((SELECT MAX(timestamp) FROM bans WHERE user_id = u.id), 0)) \
                     AS last_penalty \
             FROM users u INNER JOIN users_settings s ON s.user_id = u.id \
             WHERE u.id = :user LIMIT 1",
            params! { "user" => user, "now" => now },
        )?;
        let Some(row) = row else {
            return Ok(None);
        };
        let mut row = Columns(row);
        Ok(Some(Dossier {
            user: row.get("id")?,
            name: row.get("username")?,
            figure: row.get("look")?,
            joined: row.get("account_created")?,
            last_here: row.get("last_online")?,
            is_here: row.flag("online")?,
            calls: row.get("cfh_send")?,
            abusive_calls: row.get("cfh_abusive")?,
            cautions: row.get("cfh_warnings")?,
            bans: row.get("bans")?,
            trade_locks: row.get("tradelock_amount")?,
            trade_locked_until: row.get("locked_until")?,
            last_purchase: row.get("last_purchase")?,
            linked_bans: row.get("linked_bans")?,
            mail: row.get_or("mail", String::new())?,
            rank: row.get("rank_id")?,
            last_penalty: row.get("last_penalty")?,
        }))
    }

    fn records_on(&self, user: i32, drawer: Drawer) -> Result<(i32, Vec<Record>), StoreError> {
        let mut conn = self.conn()?;
        match drawer {
            Drawer::Cautions => cautions(&mut conn, user),
            Drawer::Bans | Drawer::LinkedBans => Ok((0, bans(&mut conn, user, drawer)?)),
            Drawer::TradeLocks => {
                let rows: Vec<(String, String, i64)> = conn.exec(
                    "SELECT COALESCE(u.username, ''), s.reason, s.trade_locked_until \
                     FROM sanctions s LEFT JOIN users u ON u.id = s.habbo_id \
                     WHERE s.habbo_id = ? AND s.trade_locked_until > 0 \
                     ORDER BY s.id DESC LIMIT 100",
                    (user,),
                )?;
                let records = rows.into_iter().map(|(name, reason, ends)| Record {
                    name,
                    kind: "TRADE_LOCK".to_owned(),
                    reason,
                    ends: end(ends),
                    ..Record::default()
                });
                Ok((0, records.collect()))
            }
        }
    }

    fn room_log(&self, room: i32) -> Result<Vec<Line>, StoreError> {
        let lines: Vec<Said> = self.conn()?.exec(
            "SELECT l.timestamp, u.id, u.username, l.message \
             FROM chatlogs_room l INNER JOIN users u ON u.id = l.user_from_id \
             WHERE l.room_id = ? ORDER BY l.timestamp DESC, l.id DESC LIMIT 150",
            (room,),
        )?;
        Ok(lines.into_iter().map(line).collect())
    }

    fn log_around(&self, log: Log, at: i64) -> Result<Vec<Line>, StoreError> {
        let (table, whose, one, other) = match log {
            Log::Room(room) => ("chatlogs_room", "l.room_id = :one", room, 0),
            Log::User(user) => ("chatlogs_room", "l.user_from_id = :one", user, 0),
            Log::Letters(one, other) => (
                "chatlogs_private",
                "((l.user_from_id = :one AND l.user_to_id = :other) \
                  OR (l.user_from_id = :other AND l.user_to_id = :one))",
                one,
                other,
            ),
        };
        let mut conn = self.conn()?;
        let select = format!(
            "SELECT l.timestamp, l.user_from_id, u.username, l.message \
             FROM {table} l INNER JOIN users u ON u.id = l.user_from_id WHERE {whose}"
        );
        let mut ask = |when: &str, most: i32| -> Result<Vec<Said>, StoreError> {
            let mut what = params! { "one" => one, "at" => at, "most" => most };
            if matches!(log, Log::Letters(..)) {
                what = params! { "one" => one, "other" => other, "at" => at, "most" => most };
            }
            Ok(conn.exec(format!("{select} {when} LIMIT :most"), what)?)
        };
        let after = ask(
            "AND l.timestamp > :at ORDER BY l.timestamp, l.id",
            LINES_AFTER,
        )?;
        let before = ask(
            "AND l.timestamp <= :at ORDER BY l.timestamp DESC, l.id DESC",
            LINES_BEFORE,
        )?;
        Ok(after.into_iter().rev().chain(before).map(line).collect())
    }

    fn visits_of(&self, user: i32) -> Result<Vec<Visit>, StoreError> {
        let visits: Vec<(i32, String, i64, i64)> = self.conn()?.exec(
            "SELECT v.room_id, r.name, v.timestamp, v.exit_timestamp \
             FROM room_enter_log v INNER JOIN rooms r ON r.id = v.room_id \
             WHERE v.user_id = ? ORDER BY v.timestamp DESC, v.id DESC LIMIT 50",
            (user,),
        )?;
        let visits = visits.into_iter().map(|(room, name, came, left)| Visit {
            room,
            name,
            came,
            left,
            lines: Vec::new(),
        });
        Ok(visits.collect())
    }

    fn said_on_visits(&self, user: i32) -> Result<Vec<Visit>, StoreError> {
        type Row = (i32, i32, String, i64, i64, i64, String, String);
        let rows: Vec<Row> = self.conn()?.exec(
            "SELECT l.id, r.id, r.name, v.timestamp, v.exit_timestamp, l.timestamp, u.username, \
                 l.message \
             FROM room_enter_log v \
             INNER JOIN rooms r ON r.id = v.room_id \
             INNER JOIN users u ON u.id = v.user_id \
             INNER JOIN chatlogs_room l ON l.user_from_id = v.user_id AND l.room_id = v.room_id \
                 AND l.timestamp >= v.timestamp \
                 AND (v.exit_timestamp = 0 OR l.timestamp < v.exit_timestamp) \
             WHERE l.user_from_id = ? \
             ORDER BY v.timestamp DESC, l.timestamp DESC, l.id DESC LIMIT 500",
            (user,),
        )?;
        let mut placed = std::collections::HashSet::new();
        let mut visits: Vec<Visit> = Vec::new();
        for (id, room, name, came, left, at, by, text) in rows {
            // Of a visit nobody saw the end of, the next has the same lines.
            if !placed.insert(id) {
                continue;
            }
            let said = line((at, user, by, text));
            let known = visits
                .iter_mut()
                .rev()
                .find(|visit| visit.room == room && visit.came == came && visit.left == left);
            if let Some(visit) = known {
                visit.lines.push(said);
            } else {
                visits.push(Visit {
                    room,
                    name,
                    came,
                    left,
                    lines: vec![said],
                });
            }
        }
        Ok(visits)
    }

    fn sanctions_on(&self, user: i32) -> Result<Vec<Sanction>, StoreError> {
        sanctions(&mut self.conn()?, user)
    }

    fn sanction(&self, user: i32, sanction: &Sanction) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "INSERT INTO sanctions (habbo_id, sanction_level, probation_timestamp, reason, \
                 trade_locked_until, is_muted, mute_duration) VALUES (?, ?, ?, ?, ?, ?, ?)",
            (
                user,
                sanction.level,
                sanction.counts_until,
                first(&sanction.reason, REASON),
                sanction.trade_locked_until,
                sanction.is_mute,
                sanction.muted_until,
            ),
        )?)
    }

    fn set_sanction(&self, sanction: &Sanction) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE sanctions SET probation_timestamp = ?, trade_locked_until = ?, \
                 mute_duration = ? WHERE id = ?",
            (
                sanction.counts_until,
                sanction.trade_locked_until,
                sanction.muted_until,
                sanction.id,
            ),
        )?)
    }

    fn count_up(&self, user: i32, what: Tally) -> Result<(), StoreError> {
        let column = match what {
            Tally::Cautions => "cfh_warnings",
            Tally::Bans => "cfh_bans",
            Tally::AbusiveCalls => "cfh_abusive",
            Tally::TradeLocks => "tradelock_amount",
        };
        Ok(self.conn()?.exec_drop(
            format!("UPDATE users_settings SET {column} = {column} + 1 WHERE user_id = ?"),
            (user,),
        )?)
    }

    fn caution(&self, caution: &Caution, now: i64) -> Result<(), StoreError> {
        self.count_up(caution.user, Tally::Cautions)?;
        Ok(self.conn()?.exec_drop(
            "INSERT INTO user_cautions (user_id, staff_id, type, reason, length_hours, created_at) \
             VALUES (?, ?, ?, ?, ?, ?)",
            (
                caution.user,
                caution.staff,
                caution.penalty.name(),
                first(&caution.reason, REASON),
                caution.hours,
                now,
            ),
        )?)
    }

    fn mute_absent(&self, user: i32, seconds: i32, now: i64) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE users_settings SET mute_end_timestamp = \
                 LEAST(GREATEST(mute_end_timestamp, ?) + ?, 2147483647) WHERE user_id = ?",
            (now, seconds, user),
        )?)
    }

    fn lock_trading(&self, user: i32, reason: &str, until: i64) -> Result<(), StoreError> {
        let mut conn = self.conn()?;
        conn.exec_drop(
            "UPDATE users_settings SET can_trade = '0' WHERE user_id = ?",
            (user,),
        )?;
        Ok(conn.exec_drop(
            "INSERT INTO sanctions (habbo_id, sanction_level, probation_timestamp, reason, \
                 trade_locked_until, is_muted, mute_duration) \
             SELECT ?, COALESCE(MAX(latest.sanction_level), 0), \
                 COALESCE(MAX(latest.probation_timestamp), 0), ?, ?, 0, 0 \
             FROM (SELECT sanction_level, probation_timestamp FROM sanctions \
                 WHERE habbo_id = ? ORDER BY id DESC LIMIT 1) latest",
            (user, first(reason, REASON), until, user),
        )?)
    }

    fn banish(&self, ban: &NewBan) -> Result<(), StoreError> {
        let mut conn = self.conn()?;
        conn.exec_drop(
            "INSERT INTO bans (user_id, ip, machine_id, user_staff_id, timestamp, ban_expire, \
                 ban_reason, type, cfh_topic) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            (
                ban.whom.user,
                &ban.whom.address,
                &ban.whom.machine,
                ban.staff,
                ban.at,
                ban.until,
                first(&ban.reason, BAN_REASON),
                ban.reach.name(),
                ban.topic,
            ),
        )?;
        // What websites let them in with counts no more.
        Ok(conn.exec_drop(
            "UPDATE users SET access_token_version = access_token_version + 1 WHERE id = ?",
            (ban.whom.user,),
        )?)
    }

    fn move_window(&self, user: i32, [x, y, width, height]: [i32; 4]) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE users_settings SET modtool_window_x = ?, modtool_window_y = ?, \
                 modtool_window_width = ?, modtool_window_height = ? WHERE user_id = ?",
            (x, y, width, height, user),
        )?)
    }

    fn calls_of(&self, user: i32) -> Result<Vec<Outcome>, StoreError> {
        let rows: Vec<mysql::Row> = self.conn()?.exec(
            "SELECT t.*, reported.username AS reported_name FROM support_tickets t \
             LEFT JOIN users reported ON reported.id = t.reported_id \
             WHERE t.sender_id = ? ORDER BY t.timestamp DESC, t.id DESC LIMIT 50",
            (user,),
        )?;
        rows.into_iter()
            .map(|row| {
                let mut row = Columns(row);
                let is_closed = row.get::<i32>("state")? == 0;
                let closed: i64 = row.get("closed_timestamp")?;
                let appeal_closed: i64 = row.get("appeal_resolved_timestamp")?;
                Ok(Outcome {
                    id: row.get("id")?,
                    made: row.get("timestamp")?,
                    text: row.get("issue")?,
                    topic: row.get("category")?,
                    reported: row.get_or("reported_name", String::new())?,
                    closed: (is_closed && closed > 0).then_some(closed),
                    is_acted_on: row.flag("sanctioned")?,
                    is_automatic: row.flag("sanction_auto")?,
                    appeal: row.get("appeal_state")?,
                    appealed: row.get("appeal_timestamp")?,
                    appeal_closed: (appeal_closed > 0).then_some(appeal_closed),
                })
            })
            .collect()
    }

    fn appeal(&self, user: i32, number: i32, now: i64) -> Result<Option<Ticket>, StoreError> {
        let mut conn = self.conn()?;
        let written = conn.exec_iter(
            "UPDATE support_tickets SET appeal_state = 1, appeal_timestamp = ?, \
                 appeal_resolved_timestamp = 0, state = 1, mod_id = -1 \
             WHERE id = ? AND sender_id = ? AND appeal_state = 0 AND state = 0 AND sanctioned = 0",
            (now, number, user),
        )?;
        let is_back = written.affected_rows() > 0;
        drop(written);
        if !is_back {
            return Ok(None);
        }
        let row = conn.exec_first(format!("{TICKETS}WHERE t.id = ?"), (number,))?;
        row.map(|row| ticket(&mut Columns(row))).transpose()
    }

    fn enter(&self, deed: &Deed) -> Result<(), StoreError> {
        let mut conn = self.conn()?;
        // Only a hotel that has written something in it before has the book.
        conn.exec_drop(
            "CREATE TABLE IF NOT EXISTS housekeeping_log (id INT NOT NULL AUTO_INCREMENT, \
                 timestamp INT NOT NULL, actor_id INT NOT NULL, \
                 actor_name VARCHAR(64) NOT NULL DEFAULT '', \
                 target_type VARCHAR(16) NOT NULL DEFAULT 'user', \
                 target_id INT NOT NULL DEFAULT 0, \
                 target_label VARCHAR(128) NOT NULL DEFAULT '', \
                 action VARCHAR(64) NOT NULL DEFAULT '', \
                 detail VARCHAR(500) NOT NULL DEFAULT '', \
                 success TINYINT NOT NULL DEFAULT 1, \
                 PRIMARY KEY (id), KEY timestamp (timestamp)) \
             ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci",
            (),
        )?;
        Ok(conn.exec_drop(
            "INSERT INTO housekeeping_log (timestamp, actor_id, actor_name, target_type, \
                 target_id, target_label, action, detail, success) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, 1)",
            (
                deed.at,
                deed.staff.0,
                &deed.staff.1,
                &deed.target,
                deed.id,
                first(&deed.label, LABEL),
                &deed.action,
                first(&deed.detail, DETAIL),
            ),
        )?)
    }
}
