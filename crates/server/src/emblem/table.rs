//! Badges that people have drawn, in the database.

use mysql::TxOpts;

use super::records::{Drawn, EmblemRecords};
use super::{Emblem, Terms};
use crate::purse::table::book_within;
use crate::purse::{Booking, Verdict};
use crate::shop::till::award;
use crate::store::{MySqlStore, StoreError};

const ALL: &str = "SELECT id, user_id, badge_id, badge_name, badge_description, date_created, date_edit \
     FROM user_custom_badge";

type Found = (i32, i32, String, String, String, i32, i32);

fn emblem((id, user, code, name, text, made, changed): Found) -> Emblem {
    Emblem {
        id,
        user,
        code,
        name,
        text,
        made,
        changed,
    }
}

impl EmblemRecords for MySqlStore {
    fn emblem_terms(&self) -> Result<Option<Terms>, StoreError> {
        let terms: Option<(String, String, i32, i32)> = self.conn()?.exec_first(
            "SELECT badge_path, badge_url, price_badge, currency_type \
             FROM users_custom_badge_settings ORDER BY id LIMIT 1",
            (),
        )?;
        Ok(terms.map(|(folder, address, price, currency)| Terms {
            folder,
            address,
            price,
            currency,
        }))
    }

    fn emblem_texts(&self) -> Result<Vec<(String, String, String)>, StoreError> {
        Ok(self.conn()?.exec(
            "SELECT badge_id, badge_name, badge_description FROM user_custom_badge",
            (),
        )?)
    }

    fn emblems(&self, user: i32) -> Result<Vec<Emblem>, StoreError> {
        let query = format!("{ALL} WHERE user_id = ? ORDER BY date_created, id");
        let all: Vec<Found> = self.conn()?.exec(query, (user,))?;
        Ok(all.into_iter().map(emblem).collect())
    }

    fn emblem(&self, code: &str) -> Result<Option<Emblem>, StoreError> {
        let query = format!("{ALL} WHERE badge_id = ? LIMIT 1");
        let one: Option<Found> = self.conn()?.exec_first(query, (code,))?;
        Ok(one.map(emblem))
    }

    fn draw_emblem(&self, emblem: &Emblem, price: Option<&Booking>) -> Result<Drawn, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let paid = match price {
            None => None,
            Some(price) => {
                let Verdict::Done(lines) = book_within(&mut work, std::slice::from_ref(price))?
                else {
                    work.rollback()?;
                    return Ok(Drawn::TooPoor);
                };
                lines.into_iter().next()
            }
        };
        work.exec_drop(
            "INSERT INTO user_custom_badge \
                 (user_id, badge_id, badge_name, badge_description, date_created, date_edit) \
             VALUES (?, ?, ?, ?, ?, ?)",
            (
                emblem.user,
                &emblem.code,
                &emblem.name,
                &emblem.text,
                emblem.made,
                emblem.changed,
            ),
        )?;
        award(&mut work, emblem.user, &emblem.code)?;
        work.commit()?;
        Ok(Drawn::Done(paid))
    }

    fn redraw_emblem(&self, emblem: &Emblem, before: &str) -> Result<(), StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        work.exec_drop(
            "UPDATE user_custom_badge \
             SET badge_id = ?, badge_name = ?, badge_description = ?, date_edit = ? WHERE id = ?",
            (
                &emblem.code,
                &emblem.name,
                &emblem.text,
                emblem.changed,
                emblem.id,
            ),
        )?;
        work.exec_drop(
            "UPDATE users_badges SET badge_code = ? WHERE user_id = ? AND badge_code = ?",
            (&emblem.code, emblem.user, before),
        )?;
        Ok(work.commit()?)
    }

    fn drop_emblem(&self, emblem: &Emblem) -> Result<(), StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        work.exec_drop("DELETE FROM user_custom_badge WHERE id = ?", (emblem.id,))?;
        work.exec_drop(
            "DELETE FROM users_badges WHERE user_id = ? AND badge_code = ?",
            (emblem.user, &emblem.code),
        )?;
        Ok(work.commit()?)
    }
}
