//! Prizes in the table `recycler_prizes`, and what is in which box in `items_presents`.

use mysql::{PooledConn, TxOpts};
use polaris_persistence::Prepared;

use super::{Exchange, Exchanged, Opened, Prize};
use crate::furniture::table::one;
use crate::purse::Verdict;
use crate::purse::table::book_within;
use crate::shop::till::id_of;
use crate::store::StoreError;
use crate::wired::api::boxes;

type Conn = Prepared<PooledConn>;

/// Everything there is to win, each with its level.
pub(crate) fn all(conn: &mut Conn) -> Result<Vec<(i32, Prize)>, StoreError> {
    let rows: Vec<(i32, i32, i32)> = conn.exec(
        "SELECT rarity, item_id, chat_style_id FROM recycler_prizes",
        (),
    )?;
    let prize = |(level, article, bubble)| {
        let prize = if bubble > 0 {
            Prize::Bubble(bubble)
        } else {
            Prize::Furniture(article)
        };
        (level, prize)
    };
    Ok(rows.into_iter().map(prize).collect())
}

/// Takes what somebody gives and what they pay, and gives them a box for it, or nothing of it. `None` when they do not have
/// all of that.
pub(crate) fn exchange(
    conn: &mut Conn,
    exchange: &Exchange,
) -> Result<Option<Exchanged>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let mut paid = None;
    if let Some(booking) = &exchange.booking {
        let Verdict::Done(lines) = book_within(&mut work, std::slice::from_ref(booking))? else {
            work.rollback()?;
            return Ok(None);
        };
        paid = lines.into_iter().next();
    }
    for item in &exchange.spent {
        let gone = work
            .exec_iter(
                "DELETE FROM items WHERE id = ? AND user_id = ?",
                (item, exchange.user),
            )?
            .affected_rows();
        if gone != 1 {
            work.rollback()?;
            return Ok(None);
        }
    }
    let id = id_of(&work.exec_iter(
        "INSERT INTO items (user_id, item_id, extra_data) VALUES (?, ?, ?)",
        (exchange.user, exchange.gives, &exchange.day),
    )?);
    work.exec_drop(
        "INSERT INTO items_presents (item_id, base_item_reward) VALUES (?, ?)",
        (id, exchange.prize.number()),
    )?;
    let gives = one(&mut work, id)?.into_iter().collect();
    work.commit()?;
    Ok(Some(Exchanged { gives, paid }))
}

/// Opens somebody's box: they have what was in it, and the box is gone, or neither.
pub(crate) fn open(conn: &mut Conn, gift: i32, user: i32, now: i64) -> Result<Opened, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let gone = work
        .exec_iter(
            "DELETE FROM items WHERE id = ? AND user_id = ?",
            (gift, user),
        )?
        .affected_rows();
    if gone != 1 {
        work.rollback()?;
        return Ok(Opened::Shut);
    }
    let number: Option<i32> = work.exec_first(
        "SELECT base_item_reward FROM items_presents WHERE item_id = ? LIMIT 1 FOR UPDATE",
        (gift,),
    )?;
    let opened = match number.and_then(Prize::in_box) {
        None => Opened::Empty,
        Some(Prize::Bubble(bubble)) => {
            let given = work.exec_iter(
                "INSERT IGNORE INTO users_chat_styles (user_id, style_id, timestamp) VALUES (?, ?, ?)",
                (user, bubble, now),
            )?;
            Opened::Bubble(bubble, given.affected_rows() > 0)
        }
        Some(Prize::Furniture(article)) => {
            let known: Option<i32> =
                work.exec_first("SELECT id FROM items_base WHERE id = ?", (article,))?;
            if known.is_none() || !boxes::may_have(&mut work, user, article)? {
                work.rollback()?;
                return Ok(Opened::Shut);
            }
            let id = id_of(&work.exec_iter(
                "INSERT INTO items (user_id, item_id) VALUES (?, ?)",
                (user, article),
            )?);
            Opened::Furniture(one(&mut work, id)?.into_iter().collect())
        }
    };
    work.exec_drop(
        "DELETE FROM items_presents WHERE item_id = ? LIMIT 1",
        (gift,),
    )?;
    work.commit()?;
    Ok(opened)
}
