//! Polls in the tables `polls` and `polls_questions`, and what people have said in `polls_answers`.

use mysql::{Row, TxOpts};
use octane_persistence::{PooledConn, Prepared};

use super::{Earned, Finish, Poll, Polls, Question, Reply, StoredQuestion};
use crate::shop::till::award;
use crate::store::{Columns, StoreError};

type Conn = Prepared<PooledConn>;

fn poll(row: Row) -> Result<Poll, StoreError> {
    let mut row = Columns(row);
    Ok(Poll::new(
        row.get("id")?,
        row.get("title")?,
        row.get("thanks_message")?,
        row.get("reward_badge")?,
    ))
}

fn question(row: Row) -> Result<StoredQuestion, StoreError> {
    let mut row = Columns(row);
    Ok(StoredQuestion {
        poll: row.get("poll_id")?,
        parent: row.get("parent_id")?,
        question: Question {
            id: row.get("id")?,
            place: row.get("order")?,
            kind: row.get("type")?,
            text: row.get("question")?,
            least: row.get("min_selections")?,
            choices: Vec::new(),
        },
        choices: row.get("options")?,
    })
}

/// Every poll with its questions.
pub(crate) fn all(conn: &mut Conn) -> Result<Polls, StoreError> {
    let polls: Vec<Row> = conn.exec(
        "SELECT id, title, thanks_message, reward_badge FROM polls",
        (),
    )?;
    let polls: Result<_, StoreError> = polls.into_iter().map(poll).collect();
    let questions: Vec<Row> = conn.exec(
        "SELECT id, parent_id, poll_id, `order`, question, type, min_selections, options \
         FROM polls_questions ORDER BY parent_id, `order`",
        (),
    )?;
    let questions: Result<_, StoreError> = questions.into_iter().map(question).collect();
    Ok(Polls::new(polls?, questions?))
}

/// Writes down what somebody says, instead of what they have said to it before. Whoever has said something to all of what
/// there is a badge for gets that.
pub(crate) fn answer(
    conn: &mut Conn,
    user: i32,
    reply: &Reply,
    finish: Option<&Finish>,
) -> Result<Option<Earned>, StoreError> {
    conn.exec_drop(
        "INSERT INTO polls_answers (poll_id, user_id, question_id, answer) VALUES (?, ?, ?, ?) \
         ON DUPLICATE KEY UPDATE answer = VALUES(answer)",
        (reply.poll, user, reply.question, reply.text()),
    )?;
    let Some(finish) = finish else {
        return Ok(None);
    };
    let answered: Vec<i32> = conn.exec(
        "SELECT question_id FROM polls_answers WHERE poll_id = ? AND user_id = ?",
        (reply.poll, user),
    )?;
    if !finish.questions.iter().all(|one| answered.contains(one)) {
        return Ok(None);
    }
    let mut work = conn.transaction(TxOpts::default())?;
    let badge = award(&mut work, user, &finish.badge)?;
    work.commit()?;
    Ok(Some(badge.map_or(Earned::Before, Earned::Badge)))
}

/// Writes down that somebody does not want to be asked.
pub(crate) fn decline(conn: &mut Conn, user: i32, poll: i32) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "INSERT INTO polls_answers (poll_id, user_id, question_id, answer) VALUES (?, ?, 0, '') \
         ON DUPLICATE KEY UPDATE question_id = question_id",
        (poll, user),
    )?)
}

/// Writes down which poll people are asked in a room.
pub(crate) fn put_in(conn: &mut Conn, room: i32, poll: i32) -> Result<(), StoreError> {
    Ok(conn.exec_drop("UPDATE rooms SET poll_id = ? WHERE id = ?", (poll, room))?)
}
