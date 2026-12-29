//! The same in the database.

use mysql::prelude::Queryable;
use mysql::{Transaction, TxOpts};
use polaris_persistence::Prepared;

use super::records::{ComposerRecords, Composing};
use super::{EMPTY, EMPTY_LASTS, Refusal};
use crate::music::Song;
use crate::pet::Fauna;
use crate::purse::Verdict;
use crate::purse::table::book_within;
use crate::shop::till::{grant_within, id_of};
use crate::shop::{Good, Receipt};
use crate::store::{MySqlStore, StoreError};

fn is_theirs<C: Queryable>(
    conn: &mut Prepared<C>,
    user: i32,
    song: i32,
) -> Result<bool, StoreError> {
    let own: Option<i32> = conn.exec_first(
        "SELECT id FROM users_soundtracks WHERE user_id = ? AND soundtrack_id = ? LIMIT 1",
        (user, song),
    )?;
    Ok(own.is_some())
}

fn put_down(work: &mut Prepared<Transaction<'_>>, wish: &Composing) -> Result<Song, StoreError> {
    let mut song = Song {
        id: 0,
        code: "usr_pending".to_owned(),
        name: wish.name.clone(),
        author: wish.author.clone(),
        notes: EMPTY.to_owned(),
        lasts: EMPTY_LASTS,
    };
    song.id = id_of(&work.exec_iter(
        "INSERT INTO soundtracks (code, name, author, track, length) VALUES (?, ?, ?, ?, ?)",
        (
            &song.code,
            &song.name,
            &song.author,
            &song.notes,
            song.lasts,
        ),
    )?);
    song.code = format!("usr_{}", song.id);
    work.exec_drop(
        "UPDATE soundtracks SET code = ? WHERE id = ?",
        (&song.code, song.id),
    )?;
    work.exec_drop(
        "INSERT INTO users_soundtracks (user_id, soundtrack_id, created_at, updated_at) VALUES (?, ?, ?, ?)",
        (wish.user, song.id, wish.now, wish.now),
    )?;
    Ok(song)
}

impl ComposerRecords for MySqlStore {
    fn own_songs(&self, user: i32) -> Result<Vec<i32>, StoreError> {
        Ok(self.conn()?.exec(
            "SELECT soundtrack_id FROM users_soundtracks WHERE user_id = ? ORDER BY id",
            (user,),
        )?)
    }

    fn compose(&self, wish: &Composing) -> Result<Result<(Song, Receipt), Refusal>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        // Somebody who asks twice at once has the first by the time the second is looked at.
        let _: Option<i32> =
            work.exec_first("SELECT id FROM users WHERE id = ? FOR UPDATE", (wish.user,))?;
        let own: Option<i64> = work.exec_first(
            "SELECT COUNT(*) FROM users_soundtracks WHERE user_id = ?",
            (wish.user,),
        )?;
        if own.unwrap_or(0) >= i64::from(wish.most) {
            return Ok(Err(Refusal::Enough));
        }
        let mut receipt = Receipt::default();
        if let Some(price) = &wish.price {
            let Verdict::Done(lines) = book_within(&mut work, std::slice::from_ref(price))? else {
                work.rollback()?;
                return Ok(Err(Refusal::TooPoor));
            };
            let paid = lines.into_iter();
            receipt.paid = paid
                .map(|line| (price.currency, price.amount, line))
                .collect();
        }
        let song = put_down(&mut work, wish)?;
        if let Some(disc) = wish.disc {
            let disc = [Good::piece(disc, song.written(&wish.signed))];
            let to = (&mut receipt, wish.now);
            if !grant_within(&mut work, wish.user, &disc, &Fauna::default(), to)? {
                work.rollback()?;
                return Ok(Err(Refusal::Invalid));
            }
        }
        work.commit()?;
        Ok(Ok((song, receipt)))
    }

    fn rework(&self, user: i32, song: &Song, now: i64) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        if !is_theirs(&mut conn, user, song.id)? {
            return Ok(false);
        }
        let mut work = conn.transaction(TxOpts::default())?;
        work.exec_drop(
            "UPDATE soundtracks SET name = ?, track = ?, length = ? WHERE id = ?",
            (&song.name, &song.notes, song.lasts, song.id),
        )?;
        work.exec_drop(
            "UPDATE users_soundtracks SET updated_at = ? WHERE soundtrack_id = ?",
            (now, song.id),
        )?;
        work.commit()?;
        Ok(true)
    }

    fn give_up_song(&self, user: i32, song: i32) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        if !is_theirs(&mut conn, user, song)? {
            return Ok(false);
        }
        let mut work = conn.transaction(TxOpts::default())?;
        work.exec_drop(
            "DELETE FROM users_soundtracks WHERE user_id = ? AND soundtrack_id = ?",
            (user, song),
        )?;
        work.exec_drop("DELETE FROM soundtracks WHERE id = ?", (song,))?;
        work.commit()?;
        Ok(true)
    }
}
