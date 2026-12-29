//! What is written on the boards for the best scores, in the table `items_highscore_data`.

use std::collections::{BTreeSet, HashMap};

use mysql::prelude::Queryable;
use mysql::{Params, PooledConn};
use polaris_game::ItemId;
use polaris_game::furniture::highscore::{Mark, Marking, Marks};
use polaris_persistence::Prepared;

use crate::store::StoreError;

const ADD: &str = "INSERT INTO items_highscore_data (item_id, user_ids, score, is_win, timestamp) \
                   VALUES (?, ?, ?, ?, ?)";

/// How many boards, users or rows one statement is about.
const AT_ONCE: usize = 500;

/// How long the column with the users of a team is.
const LONGEST: usize = 500;

type Row = (i32, Option<String>, i32, Option<i32>, i32);

fn mark_of((users, score, has_won, at): (Option<String>, i32, Option<i32>, i32)) -> Mark {
    Mark {
        users: users_of(&users.unwrap_or_default()),
        score,
        has_won: has_won == Some(1),
        at,
    }
}

/// The boards among the copies that some condition holds for, by their numbers. One that nothing is written on is not
/// among them.
pub(crate) fn marks<C: Queryable>(
    conn: &mut Prepared<C>,
    which: &str,
    of: Params,
) -> Result<HashMap<i32, Marks>, StoreError> {
    // Not every database can look for the rows of a board. So they are only looked for if there is one.
    let ids: Vec<i32> = conn.exec(
        format!(
            "SELECT i.id FROM items i INNER JOIN items_base b ON b.id = i.item_id \
             WHERE {which} AND 'wf_highscore' IN (b.interaction_type, b.public_name)"
        ),
        of,
    )?;
    let mut boards: HashMap<i32, Marks> = HashMap::new();
    for ids in ids.chunks(AT_ONCE) {
        let rows: Vec<Row> = conn.exec(
            format!(
                "SELECT item_id, user_ids, score, is_win, timestamp FROM items_highscore_data \
                 WHERE item_id IN ({}) ORDER BY id",
                places(ids.len())
            ),
            ids.to_vec(),
        )?;
        for (board, users, score, has_won, at) in rows {
            let mark = mark_of((users, score, has_won, at));
            boards.entry(board).or_default().all.push(mark);
        }
    }
    let everybody = boards.values().flat_map(|marks| &marks.all);
    let everybody: BTreeSet<i32> = everybody.flat_map(|mark| &mark.users).copied().collect();
    let everybody: Vec<i32> = everybody.into_iter().collect();
    let mut names: HashMap<i32, std::sync::Arc<str>> = HashMap::new();
    for users in everybody.chunks(AT_ONCE) {
        let places = places(users.len());
        let query = format!("SELECT id, username FROM users WHERE id IN ({places})");
        let known: Vec<(i32, String)> = conn.exec(query, users.to_vec())?;
        names.extend(known.into_iter().map(|(user, name)| (user, name.into())));
    }
    for marks in boards.values_mut() {
        let users = marks.all.iter().flat_map(|mark| &mark.users);
        let known = users.filter_map(|user| Some((*user, names.get(user)?.clone())));
        marks.names = known.collect();
    }
    Ok(boards)
}

fn places(count: usize) -> String {
    vec!["?"; count].join(", ")
}

/// Reads `5,8`. What is no number is nobody.
fn users_of(text: &str) -> Vec<i32> {
    let users = text.split(',');
    users.filter_map(|user| user.trim().parse().ok()).collect()
}

fn text_of(users: &[i32]) -> String {
    let users: Vec<String> = users.iter().map(i32::to_string).collect();
    users.join(",")
}

/// Writes down how what is on a board has changed.
pub(crate) fn write(
    conn: &mut Prepared<PooledConn>,
    board: ItemId,
    marking: &Marking,
) -> Result<(), StoreError> {
    let board = board.get();
    match marking {
        Marking::Added(mark) => add(conn, board, mark)?,
        Marking::Raised { users, from, to } => {
            let known: Option<i32> = conn.exec_first(
                "SELECT id FROM items_highscore_data \
                 WHERE item_id = ? AND user_ids = ? AND score = ? ORDER BY id LIMIT 1",
                (board, text_of(users), from),
            )?;
            if let Some(known) = known {
                conn.exec_drop(
                    "UPDATE items_highscore_data SET score = ?, is_win = ?, timestamp = ? WHERE id = ?",
                    (to.score, to.has_won, to.at, known),
                )?;
            } else {
                add(conn, board, to)?;
            }
        }
        Marking::Dropped(marks) => drop_marks(conn, board, marks)?,
        Marking::Wiped => conn.exec_drop(
            "DELETE FROM items_highscore_data WHERE item_id = ?",
            (board,),
        )?,
    }
    Ok(())
}

/// Writes one more mark on a board. One of more people than the column can take is only there as long as the room is open,
/// as part of a number would be somebody else.
fn add(conn: &mut Prepared<PooledConn>, board: i32, mark: &Mark) -> Result<(), StoreError> {
    let users = text_of(&mark.users);
    if users.len() > LONGEST {
        tracing::warn!(
            board,
            people = mark.users.len(),
            "too many in a team to be written down"
        );
        return Ok(());
    }
    let row = (board, users, mark.score, mark.has_won, mark.at);
    Ok(conn.exec_drop(ADD, row)?)
}

/// Takes marks off a board, each of them once.
fn drop_marks(
    conn: &mut Prepared<PooledConn>,
    board: i32,
    marks: &[Mark],
) -> Result<(), StoreError> {
    let mut gone: HashMap<&Mark, usize> = HashMap::new();
    for mark in marks {
        *gone.entry(mark).or_default() += 1;
    }
    let rows: Vec<Row> = conn.exec(
        "SELECT id, user_ids, score, is_win, timestamp FROM items_highscore_data WHERE item_id = ? ORDER BY id",
        (board,),
    )?;
    let is_gone = |(id, users, score, has_won, at)| {
        let left = gone.get_mut(&mark_of((users, score, has_won, at)))?;
        *left = left.checked_sub(1)?;
        Some(id)
    };
    let ids: Vec<i32> = rows.into_iter().filter_map(is_gone).collect();
    for ids in ids.chunks(AT_ONCE) {
        let places = places(ids.len());
        let query = format!("DELETE FROM items_highscore_data WHERE id IN ({places})");
        conn.exec_drop(query, ids.to_vec())?;
    }
    Ok(())
}

/// Drops what is written on boards that are gone. One in a chest is not.
pub(crate) fn clear_lost(conn: &mut Prepared<PooledConn>) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "DELETE h FROM items_highscore_data h LEFT JOIN items i ON i.id = h.item_id \
         WHERE i.id IS NULL \
             AND NOT EXISTS (SELECT 1 FROM wired_chest_items s WHERE s.id = h.item_id)",
        (),
    )?)
}

#[cfg(test)]
mod tests {
    use super::{text_of, users_of};

    #[test]
    fn users_are_numbers_with_commas_between_them() {
        assert_eq!(users_of("5, 8,,x,-3"), [5, 8, -3]);
        assert_eq!(users_of(""), Vec::<i32>::new());
        assert_eq!(text_of(&[5, 8]), "5,8");
    }
}
