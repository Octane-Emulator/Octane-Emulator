//! Rooms, and what somebody is to one.

use std::cmp::Reverse;

use mysql::{TxOpts, params};
use octane_persistence::{PooledConn, Prepared};

use super::{
    Access, Chat, GroupRank, Idling, Model, Moderation, Papers, RoomGroup, RoomRecord, Standing,
    Surface,
};
use crate::bot::Visitor;
use crate::event::RoomEvent;
use crate::soundboard::Pressers;
use crate::store::{Columns, StoreError};
use crate::wired::Masks;

type Conn = Prepared<PooledConn>;

/// A paper that is none.
const NO_PAPER: &str = "0.0";

/// How many visits a doorman remembers.
const VISITS_TOLD: usize = 10;

/// How many visits are looked at at once to find them.
const VISITS_AT_ONCE: usize = 50;

/// A room as it stands. `None` when there is none, or none with a floor plan.
pub(crate) fn find(conn: &mut Conn, room: i32) -> Result<Option<RoomRecord>, StoreError> {
    // A room has a plan of its own, or one of the hotel's by name. Two tables of a hotel need not compare texts in the
    // same way, and the database refuses to choose, so it is said how. The same goes for every text that is held to another.
    let row = conn.exec_first(
        "SELECT r.*, \
             COALESCE(own.name, plan.name) AS model_name, \
             COALESCE(own.door_x, plan.door_x) AS door_x, \
             COALESCE(own.door_y, plan.door_y) AS door_y, \
             COALESCE(own.door_dir, plan.door_dir) AS door_dir, \
             COALESCE(own.heightmap, plan.heightmap) AS heightmap, \
             g.id AS group_id, g.name AS group_name, g.badge AS group_badge, \
             g.rights AS group_rights, \
             p.title AS event_title, p.description AS event_text, \
             p.start_timestamp AS event_since, p.end_timestamp AS event_until, \
             p.category AS event_category, \
             w.inspect_mask, w.modify_mask, w.timezone AS wired_timezone \
         FROM rooms r \
         LEFT JOIN room_models_custom own ON own.id = r.id AND r.override_model = '1' \
         LEFT JOIN room_models plan ON plan.name = CONVERT(r.model USING utf8mb4) COLLATE utf8mb4_unicode_ci \
         LEFT JOIN guilds g ON g.id = r.guild_id \
         LEFT JOIN room_promotions p ON p.room_id = r.id \
         LEFT JOIN room_wired_settings w ON w.room_id = r.id \
         WHERE r.id = ? LIMIT 1",
        (room,),
    )?;
    row.map(|row| record(&mut Columns(row)))
        .transpose()
        .map(Option::flatten)
}

/// Writes down how many people fit in a room.
pub(crate) fn set_max_users(conn: &mut Conn, room: i32, max_users: i32) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE rooms SET users_max = ? WHERE id = ?",
        (max_users, room),
    )?)
}

/// Writes down how many people there are in a room.
pub(crate) fn count_people(conn: &mut Conn, room: i32, people: i32) -> Result<(), StoreError> {
    Ok(conn.exec_drop("UPDATE rooms SET users = ? WHERE id = ?", (people, room))?)
}

/// Writes down whether people walk diagonally in a room.
pub(crate) fn allow_diagonals(
    conn: &mut Conn,
    room: i32,
    are_allowed: bool,
) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE rooms SET move_diagonally = ? WHERE id = ?",
        (if are_allowed { "1" } else { "0" }, room),
    )?)
}

/// Writes down whether nobody who comes in sees the wired of a room.
pub(crate) fn hide_wired(conn: &mut Conn, room: i32, are_hidden: bool) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE rooms SET hidewired = ? WHERE id = ?",
        (if are_hidden { "1" } else { "0" }, room),
    )?)
}

/// Writes down how fast rollers go in a room.
/// Puts a paper on something in a room. If a piece of furniture is used up by that, whose it is goes with it, and nothing
/// is done unless it is there and theirs. Says whether it is done.
pub(crate) fn put_paper(
    conn: &mut Conn,
    room: i32,
    (surface, paper): (Surface, &str),
    spent: Option<(i32, i32)>,
) -> Result<bool, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    if let Some((item, owner)) = spent {
        let gone = work
            .exec_iter(
                "DELETE FROM items WHERE id = ? AND user_id = ?",
                (item, owner),
            )?
            .affected_rows();
        if gone != 1 {
            work.rollback()?;
            return Ok(false);
        }
    }
    let sql = match surface {
        Surface::Wall => "UPDATE rooms SET paper_wall = ? WHERE id = ?",
        Surface::Floor => "UPDATE rooms SET paper_floor = ? WHERE id = ?",
        Surface::Landscape => "UPDATE rooms SET paper_landscape = ? WHERE id = ?",
    };
    work.exec_drop(sql, (paper, room))?;
    work.commit()?;
    Ok(true)
}

pub(crate) fn set_roller_speed(conn: &mut Conn, room: i32, speed: i32) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE rooms SET roller_speed = ? WHERE id = ?",
        (speed, room),
    )?)
}

/// What a user is to a room.
pub(crate) fn standing(
    conn: &mut Conn,
    room: &RoomRecord,
    user: i32,
    now: i64,
) -> Result<Standing, StoreError> {
    let group = room.group.as_ref().map_or(0, |group| group.id);
    let owner = room.owner_id;
    let row = conn.exec_first(
        "SELECT \
             EXISTS(SELECT 1 FROM room_rights WHERE room_id = :room AND user_id = :user) \
                 AS has_rights, \
             EXISTS(SELECT 1 FROM room_bans \
                 WHERE room_id = :room AND user_id = :user AND ends > :now) AS is_banned, \
             EXISTS(SELECT 1 FROM users_blocked \
                 WHERE user_id = :owner AND target_id = :user) AS is_blocked, \
             EXISTS(SELECT 1 FROM messenger_friendships \
                 WHERE (user_one_id = :owner AND user_two_id = :user) \
                    OR (user_one_id = :user AND user_two_id = :owner)) AS is_friend, \
             EXISTS(SELECT 1 FROM room_votes WHERE room_id = :room AND user_id = :user) \
                 AS has_voted, \
             EXISTS(SELECT 1 FROM polls_answers WHERE poll_id = :poll AND user_id = :user) \
                 AS has_answered, \
             (SELECT level_id FROM guilds_members \
                 WHERE guild_id = :group AND user_id = :user LIMIT 1) AS group_rank",
        params! {
            "room" => room.id,
            "user" => user,
            "owner" => owner,
            "group" => group,
            "poll" => room.poll,
            "now" => now,
        },
    )?;
    let Some(row) = row else {
        return Ok(Standing::default());
    };
    let mut row = Columns(row);
    Ok(Standing {
        is_owner: owner == user,
        has_rights: row.flag("has_rights")?,
        // The other two are somebody who has asked to join and somebody who may not.
        group: match row.get::<Option<i32>>("group_rank")? {
            Some(0) => Some(GroupRank::Owner),
            Some(1) => Some(GroupRank::Admin),
            Some(2) => Some(GroupRank::Member),
            _ => None,
        },
        is_banned: row.flag("is_banned")?,
        is_blocked: row.flag("is_blocked")?,
        is_friend: row.flag("is_friend")?,
        has_voted: row.flag("has_voted")?,
        has_answered: row.flag("has_answered")?,
    })
}

/// Writes down that somebody has come to a room.
pub(crate) fn entered(conn: &mut Conn, room: i32, user: i32, at: i64) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "INSERT INTO room_enter_log (room_id, user_id, timestamp) VALUES (?, ?, ?)",
        (room, user, at),
    )?)
}

/// Writes down that somebody is out of a room, who came to it at this time.
pub(crate) fn left(
    conn: &mut Conn,
    room: i32,
    user: i32,
    came_at: i64,
    now: i64,
) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE room_enter_log SET exit_timestamp = ? \
         WHERE room_id = ? AND user_id = ? AND timestamp = ? AND exit_timestamp = 0 \
         ORDER BY id LIMIT 1",
        (now, room, user, came_at),
    )?)
}

/// Who has come to a room since a time, but for one user: of the last few visits, the last of each.
pub(crate) fn visitors(
    conn: &mut Conn,
    room: i32,
    except: i32,
    since: i64,
) -> Result<Vec<Visitor>, StoreError> {
    let mut found: Vec<(i64, i32, Option<String>)> = Vec::new();
    let (mut before, mut left) = (i32::MAX, VISITS_TOLD);
    // From the last back to the first that counts. A room may have had very many before that, and the database would sort
    // them all if it was asked for the last few by when they were.
    'pages: loop {
        let page: Vec<(i32, i32, i64, Option<String>)> = conn.exec(
            "SELECT v.id, v.user_id, v.timestamp, u.username \
             FROM room_enter_log v LEFT JOIN users u ON u.id = v.user_id \
             WHERE v.room_id = ? AND v.id < ? ORDER BY v.id DESC LIMIT ?",
            (room, before, VISITS_AT_ONCE),
        )?;
        let is_last = page.len() < VISITS_AT_ONCE;
        for (id, user, at, name) in page {
            before = id;
            if at < since || left == 0 {
                break 'pages;
            }
            if user == except {
                continue;
            }
            left -= 1;
            if !found.iter().any(|&(_, known, _)| known == user) {
                found.push((at, user, name));
            }
        }
        if is_last {
            break;
        }
    }
    found.sort_by_key(|&(at, user, _)| (Reverse(at), user));
    let found = found.into_iter();
    Ok(found
        .filter_map(|(at, _, name)| Some(Visitor { name: name?, at }))
        .collect())
}

fn record(row: &mut Columns) -> Result<Option<RoomRecord>, StoreError> {
    let Some(model) = model(row)? else {
        return Ok(None);
    };
    let access: String = row.get("state")?;
    let tags: String = row.get("tags")?;
    Ok(Some(RoomRecord {
        id: row.get("id")?,
        name: row.get("name")?,
        description: row.get("description")?,
        owner_id: row.get("owner_id")?,
        owner_name: row.get("owner_name")?,
        access: Access::from_name(&access).ok_or_else(|| StoreError::Column {
            column: "state",
            problem: format!("{access:?} is no state of a room"),
        })?,
        password: row.get("password")?,
        max_users: row.get("users_max")?,
        category: row.get("category")?,
        score: row.get("score")?,
        tags: tags_of(&tags),
        is_public: row.flag("is_public")?,
        is_staff_pick: row.flag("is_staff_picked")?,
        allows_pets: row.flag("allow_other_pets")?,
        feeds_pets: row.flag("allow_other_pets_eat")?,
        silences_pets: row.flag("mute_all_pets")?,
        trade_mode: row.get("trade_mode")?,
        group: group(row)?,
        event: event(row)?,
        model,
        papers: Papers {
            wall: row.get_or("paper_wall", NO_PAPER.to_owned())?,
            floor: row.get_or("paper_floor", NO_PAPER.to_owned())?,
            landscape: row.get_or("paper_landscape", NO_PAPER.to_owned())?,
        },
        poll: row.get("poll_id")?,
        soundboard: Pressers::of(row.get_or("soundboard_enabled", 0)?),
        shows_videos: row.get_or::<i32>("youtube_enabled", 0)? != 0,
        hides_walls: row.flag("allow_hidewall")?,
        wall_thickness: row.get("thickness_wall")?,
        floor_thickness: row.get("thickness_floor")?,
        wall_height: row.get("wall_height")?,
        chat: Chat {
            mode: row.get("chat_mode")?,
            weight: row.get("chat_weight")?,
            speed: row.get("chat_speed")?,
            distance: row.get("chat_hearing_distance")?,
            protection: row.get("chat_protection")?,
        },
        moderation: Moderation {
            mute: row.get("who_can_mute")?,
            kick: row.get("who_can_kick")?,
            ban: row.get("who_can_ban")?,
        },
        allows_walkthrough: row.flag("allow_walkthrough")?,
        allows_diagonals: row.flag("move_diagonally")?,
        hides_wired: row.flag("hidewired")?,
        roller_speed: row.get("roller_speed")?,
        allows_underpass: row.flag("allow_underpass")?,
        leaves_by_door: row.flag("leave_on_door_tile")?,
        idling: Idling {
            sleeps: row.flag("idle_sleep_enabled")?,
            sleeps_after: row.get("idle_sleep_timeout_seconds")?,
            leaves: row.flag("idle_autokick_enabled")?,
            leaves_after: row.get("idle_autokick_timeout_seconds")?,
        },
        is_locked_for_loans: row.flag("builders_club_trial_locked")?,
        timezone: row.get_or("wired_timezone", String::new())?,
        wired: masks(row)?,
    }))
}

fn event(row: &mut Columns) -> Result<Option<RoomEvent>, StoreError> {
    let Some(until) = row.get("event_until")? else {
        return Ok(None);
    };
    Ok(Some(RoomEvent {
        title: row.get("event_title")?,
        text: row.get("event_text")?,
        since: row.get("event_since")?,
        until,
        category: row.get("event_category")?,
    }))
}

fn masks(row: &mut Columns) -> Result<Option<Masks>, StoreError> {
    let Some(inspect) = row.get("inspect_mask")? else {
        return Ok(None);
    };
    let masks = Masks {
        inspect,
        modify: row.get("modify_mask")?,
    };
    Ok(Some(masks.settled()))
}

fn model(row: &mut Columns) -> Result<Option<Model>, StoreError> {
    let Some(squares) = row.get("heightmap")? else {
        return Ok(None);
    };
    Ok(Some(Model {
        name: row.get("model_name")?,
        door_x: row.get("door_x")?,
        door_y: row.get("door_y")?,
        door_direction: row.get("door_dir")?,
        squares,
    }))
}

fn group(row: &mut Columns) -> Result<Option<RoomGroup>, StoreError> {
    let Some(id) = row.get("group_id")? else {
        return Ok(None);
    };
    Ok(Some(RoomGroup {
        id,
        name: row.get("group_name")?,
        badge: row.get("group_badge")?,
        members_decorate: row.flag("group_rights")?,
    }))
}

/// How many seconds a room has chosen, if it has.
/// `a;b` is two tags. One that is empty at the end is none, and one in the middle is one, as the
/// reference implementation splits them.
pub(crate) fn tags_of(tags: &str) -> Vec<String> {
    let tags = tags.trim_end_matches(';');
    if tags.is_empty() {
        return Vec::new();
    }
    tags.split(';').map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::tags_of;

    #[test]
    fn tags_are_split_as_the_reference_implementation_splits_them() {
        assert_eq!(tags_of("#roombundle;#2020"), ["#roombundle", "#2020"]);
        assert_eq!(tags_of("one;;two;"), ["one", "", "two"]);
        assert_eq!(tags_of(""), [""; 0]);
        assert_eq!(tags_of(";"), [""; 0]);
    }
}
