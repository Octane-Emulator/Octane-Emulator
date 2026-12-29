//! Events in `room_promotions`.

use mysql::{Transaction, TxOpts, params};
use polaris_persistence::Prepared;

use super::records::EventRecords;
use super::{Hosted, Hosting, RoomEvent};
use crate::chat::shorten;
use crate::shop::till::{Price, award, take};
use crate::store::{MySqlStore, StoreError};

/// How much of a title fits.
const TITLE_FITS: usize = 127;
/// How much of what is said of an event fits.
const TEXT_FITS: usize = 1024;

/// Writes down what is on in a room, in place of whatever was.
fn write_down(
    work: &mut Prepared<Transaction<'_>>,
    room: i32,
    event: &RoomEvent,
) -> Result<(), StoreError> {
    work.exec_drop(
        "INSERT INTO room_promotions \
             (room_id, title, description, end_timestamp, start_timestamp, category) \
         VALUES (:room, :title, :text, :until, :since, :category) \
         ON DUPLICATE KEY UPDATE title = :title, description = :text, \
             end_timestamp = :until, start_timestamp = :since, category = :category",
        params! {
            "room" => room,
            "title" => shorten(&event.title, TITLE_FITS),
            "text" => shorten(&event.text, TEXT_FITS),
            "until" => event.until,
            "since" => event.since,
            "category" => event.category,
        },
    )?;
    Ok(work.exec_drop("UPDATE rooms SET promoted = '1' WHERE id = ?", (room,))?)
}

impl EventRecords for MySqlStore {
    fn host(&self, hosting: &Hosting, now: i64) -> Result<Hosted, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        // Two who pay at once have it go on for longer, and do not each begin one.
        let _there: Option<i32> = work.exec_first(
            "SELECT id FROM rooms WHERE id = ? FOR UPDATE",
            (hosting.room,),
        )?;
        let price = Price {
            credits: hosting.credits,
            points: hosting.points,
            currency: hosting.currency,
        };
        let paid = if price.credits == 0 && price.points == 0 {
            Vec::new()
        } else {
            let name = format!("catalog-payment:{}", hosting.user);
            let Some(paid) = take(&mut work, hosting.user, price, &name, true)? else {
                work.rollback()?;
                return Ok(Hosted::TooPoor);
            };
            paid
        };
        let before: Option<(String, String, i64, i64, i32)> = work.exec_first(
            "SELECT title, description, start_timestamp, end_timestamp, category \
             FROM room_promotions WHERE room_id = ? AND end_timestamp > ? LIMIT 1",
            (hosting.room, now),
        )?;
        let is_new = before.is_none();
        let event = match before {
            Some((title, text, since, until, category)) => RoomEvent {
                title,
                text,
                since,
                until: until.saturating_add(hosting.lasts),
                category,
            },
            None => RoomEvent {
                title: shorten(&hosting.title, TITLE_FITS).to_owned(),
                text: shorten(&hosting.text, TEXT_FITS).to_owned(),
                since: now,
                until: now.saturating_add(hosting.lasts),
                category: hosting.category,
            },
        };
        write_down(&mut work, hosting.room, &event)?;
        let badge = match &hosting.badge {
            Some(code) => award(&mut work, hosting.user, code)?,
            None => None,
        };
        work.commit()?;
        Ok(Hosted::Done {
            event,
            is_new,
            paid,
            badge,
        })
    }

    fn advertise(&self, room: i32, event: &RoomEvent) -> Result<(), StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        write_down(&mut work, room, event)?;
        Ok(work.commit()?)
    }

    fn change_event(&self, room: i32, event: &RoomEvent) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE room_promotions SET title = ?, description = ?, category = ?, end_timestamp = ? \
             WHERE room_id = ?",
            (
                shorten(&event.title, TITLE_FITS),
                shorten(&event.text, TEXT_FITS),
                event.category,
                event.until,
                room,
            ),
        )?)
    }

    fn mark_event_over(&self, room: i32) -> Result<(), StoreError> {
        Ok(self
            .conn()?
            .exec_drop("UPDATE rooms SET promoted = '0' WHERE id = ?", (room,))?)
    }

    fn places_for_events(&self, user: i32) -> Result<Vec<(i32, String)>, StoreError> {
        let mut conn = self.conn()?;
        let mut places: Vec<(i32, String)> = Vec::new();
        for sql in [
            "SELECT id, name FROM rooms WHERE owner_id = ? ORDER BY id DESC",
            "SELECT r.id, r.name FROM rooms r JOIN room_rights own ON own.room_id = r.id \
             WHERE own.user_id = ? ORDER BY r.id DESC LIMIT 30",
            "SELECT r.id, r.name FROM rooms r JOIN guilds_members m ON m.guild_id = r.guild_id \
             WHERE m.user_id = ? AND m.level_id = 0 ORDER BY r.id",
        ] {
            let found: Vec<(i32, String)> = conn.exec(sql, (user,))?;
            for place in found {
                if !places.iter().any(|(room, _)| *room == place.0) {
                    places.push(place);
                }
            }
        }
        Ok(places)
    }
}
