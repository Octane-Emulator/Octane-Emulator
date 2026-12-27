//! Friends, those who would like to be, and the headings they are kept under.

use mysql::{PooledConn, Row, TxOpts, params};
use polaris_game::room::profile::Gender;
use polaris_persistence::Prepared;

use super::{Asker, Friend, FriendList, Heading, Person, Prospect, Whom};
use crate::account::Rank;
use crate::store::{Columns, StoreError, escaped};

type Conn = Prepared<PooledConn>;

/// What a friend is, as somebody has them.
const FRIEND: &str = "SELECT u.id, u.username, u.gender, u.look, u.motto, f.relation, f.category \
     FROM messenger_friendships f JOIN users u ON u.id = f.user_two_id";

/// Somebody's friends, given how many they may have before their rank is looked at.
pub(crate) fn list(
    conn: &mut Conn,
    user: i32,
    most: i32,
    rank: &Rank,
) -> Result<FriendList, StoreError> {
    let rows: Vec<Row> = conn.exec(
        format!("{FRIEND} WHERE f.user_one_id = ? AND f.user_two_id <> f.user_one_id"),
        (user,),
    )?;
    let friends = rows.into_iter().map(friend).collect::<Result<_, _>>()?;
    let headings: Vec<(i32, String)> = conn.exec(
        "SELECT id, name FROM messenger_categories WHERE user_id = ? ORDER BY id",
        (user,),
    )?;
    let headings = headings
        .into_iter()
        .map(|(id, name)| Heading { id, name })
        .collect();
    Ok(FriendList::new(friends, headings, most, rank))
}

/// Somebody, as this user has them in their list. `None` when they are not in it.
pub(crate) fn friend_in(
    conn: &mut Conn,
    user: i32,
    other: i32,
) -> Result<Option<Friend>, StoreError> {
    let row: Option<Row> = conn.exec_first(
        format!("{FRIEND} WHERE f.user_one_id = ? AND f.user_two_id = ? LIMIT 1"),
        (user, other),
    )?;
    row.map(friend).transpose()
}

fn friend(row: Row) -> Result<Friend, StoreError> {
    let mut row = Columns(row);
    Ok(Friend {
        id: row.get("id")?,
        name: row.get("username")?,
        gender: if row.get::<String>("gender")? == "F" {
            Gender::Female
        } else {
            Gender::Male
        },
        figure: row.get("look")?,
        motto: row.get("motto")?,
        relation: row.get("relation")?,
        heading: row.get("category")?,
    })
}

/// Who would like to be a friend of somebody's, those who asked first at the front.
pub(crate) fn askers(conn: &mut Conn, user: i32) -> Result<Vec<Asker>, StoreError> {
    let askers: Vec<(i32, String, String)> = conn.exec(
        "SELECT u.id, u.username, u.look FROM messenger_friendrequests r \
         JOIN users u ON u.id = r.user_from_id WHERE r.user_to_id = ? ORDER BY r.id",
        (user,),
    )?;
    let asker = |(id, name, figure)| Asker { id, name, figure };
    Ok(askers.into_iter().map(asker).collect())
}

/// What is to be known of somebody before they become a friend of `asker`.
pub(crate) fn prospect(
    conn: &mut Conn,
    whom: &Whom,
    asker: i32,
) -> Result<Option<Prospect>, StoreError> {
    let (condition, value) = match whom {
        Whom::User(id) => ("u.id = :whom", id.to_string()),
        Whom::Called(name) => ("u.username = :whom", name.clone()),
    };
    let row: Option<Row> = conn.exec_first(
        format!(
            "SELECT u.id, u.`rank`, s.max_friends, s.block_friendrequests, \
                 (SELECT COUNT(*) FROM messenger_friendships WHERE user_one_id = u.id) AS friends, \
                 EXISTS(SELECT 1 FROM users_blocked \
                     WHERE user_id = u.id AND target_id = :asker) AS blocks_asker, \
                 EXISTS(SELECT 1 FROM messenger_friendrequests \
                     WHERE user_to_id = u.id AND user_from_id = :asker) AS is_asked, \
                 EXISTS(SELECT 1 FROM messenger_friendrequests \
                     WHERE user_to_id = :asker AND user_from_id = u.id) AS has_asked \
             FROM users u JOIN users_settings s ON s.user_id = u.id WHERE {condition} LIMIT 1"
        ),
        params! { "whom" => value, "asker" => asker },
    )?;
    let Some(row) = row else {
        return Ok(None);
    };
    let mut row = Columns(row);
    Ok(Some(Prospect {
        id: row.get("id")?,
        rank: row.get("rank")?,
        friends: row.get("friends")?,
        most: row.get_or("max_friends", 0)?,
        blocks_requests: row.flag("block_friendrequests")?,
        blocks_asker: row.flag("blocks_asker")?,
        is_asked: row.flag("is_asked")?,
        has_asked: row.flag("has_asked")?,
    }))
}

/// Writes down that somebody would like to be a friend.
pub(crate) fn ask(conn: &mut Conn, asker: i32, user: i32) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "INSERT IGNORE INTO messenger_friendrequests (user_to_id, user_from_id) VALUES (?, ?)",
        (user, asker),
    )?)
}

/// Takes what somebody has asked and makes the two friends, or does nothing. Says whether they had
/// asked: nobody says yes to what they have asked themselves.
pub(crate) fn befriend(
    conn: &mut Conn,
    asker: i32,
    acceptor: i32,
    now: i64,
) -> Result<bool, StoreError> {
    const TAKE: &str =
        "DELETE FROM messenger_friendrequests WHERE user_to_id = ? AND user_from_id = ?";
    let mut work = conn.transaction(TxOpts::default())?;
    let had_asked = work.exec_iter(TAKE, (acceptor, asker))?.affected_rows() > 0;
    if !had_asked {
        work.rollback()?;
        return Ok(false);
    }
    work.exec_drop(TAKE, (asker, acceptor))?;
    for (one, other) in [(asker, acceptor), (acceptor, asker)] {
        work.exec_drop(
            "INSERT IGNORE INTO messenger_friendships (user_one_id, user_two_id, friends_since) \
             VALUES (?, ?, ?)",
            (one, other, now),
        )?;
    }
    work.commit()?;
    Ok(true)
}

/// Forgets what two people have asked each other.
pub(crate) fn forget_requests(conn: &mut Conn, one: i32, other: i32) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "DELETE FROM messenger_friendrequests \
         WHERE (user_to_id = :one AND user_from_id = :other) \
            OR (user_to_id = :other AND user_from_id = :one)",
        params! { "one" => one, "other" => other },
    )?)
}

/// Forgets everybody who would like to be a friend of somebody's.
pub(crate) fn forget_all_requests(conn: &mut Conn, user: i32) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "DELETE FROM messenger_friendrequests WHERE user_to_id = ?",
        (user,),
    )?)
}

/// Writes down that two people are friends no longer.
pub(crate) fn unfriend(conn: &mut Conn, one: i32, other: i32) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "DELETE FROM messenger_friendships \
         WHERE (user_one_id = :one AND user_two_id = :other) \
            OR (user_one_id = :other AND user_two_id = :one)",
        params! { "one" => one, "other" => other },
    )?)
}

/// Writes down what a friend is to somebody.
pub(crate) fn set_relation(
    conn: &mut Conn,
    user: i32,
    friend: i32,
    relation: i32,
) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE messenger_friendships SET relation = ? WHERE user_one_id = ? AND user_two_id = ?",
        (relation, user, friend),
    )?)
}

/// Writes down under which heading somebody has a friend.
pub(crate) fn move_friend(
    conn: &mut Conn,
    user: i32,
    friend: i32,
    heading: i32,
) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE messenger_friendships SET category = ? WHERE user_one_id = ? AND user_two_id = ?",
        (heading, user, friend),
    )?)
}

/// Writes down a new heading, and says its number.
pub(crate) fn add_heading(conn: &mut Conn, user: i32, name: &str) -> Result<i32, StoreError> {
    let id = conn
        .exec_iter(
            "INSERT INTO messenger_categories (name, user_id) VALUES (?, ?)",
            (name, user),
        )?
        .last_insert_id();
    id.and_then(|id| i32::try_from(id).ok())
        .ok_or_else(|| StoreError::Column {
            column: "id",
            problem: "a heading has no number".to_owned(),
        })
}

/// Writes down what a heading says.
pub(crate) fn rename_heading(
    conn: &mut Conn,
    user: i32,
    heading: i32,
    name: &str,
) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE messenger_categories SET name = ? WHERE id = ? AND user_id = ?",
        (name, heading, user),
    )?)
}

/// Does away with a heading. Whoever was under it is under none.
pub(crate) fn drop_heading(conn: &mut Conn, user: i32, heading: i32) -> Result<(), StoreError> {
    conn.exec_drop(
        "UPDATE messenger_friendships SET category = 0 WHERE user_one_id = ? AND category = ?",
        (user, heading),
    )?;
    Ok(conn.exec_drop(
        "DELETE FROM messenger_categories WHERE id = ? AND user_id = ?",
        (heading, user),
    )?)
}

/// The first few people whose names begin like this.
pub(crate) fn people_called(
    conn: &mut Conn,
    beginning: &str,
    most: u32,
) -> Result<Vec<Person>, StoreError> {
    let people: Vec<(i32, String, String)> = conn.exec(
        "SELECT id, username, look FROM users WHERE username LIKE ? ORDER BY username LIMIT ?",
        (format!("{}%", escaped(beginning)), most),
    )?;
    let person = |(id, name, figure)| Person { id, name, figure };
    Ok(people.into_iter().map(person).collect())
}
