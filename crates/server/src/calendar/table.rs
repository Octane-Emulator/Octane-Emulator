//! Calendars, as the database has them.

use mysql::{Row, TxOpts};

use super::records::{CalendarRecords, Found, Opening};
use super::{Campaign, Opened, Reward};
use crate::club::table as club;
use crate::pet::Fauna;
use crate::purse::Verdict;
use crate::purse::table::book_within;
use crate::shop::{Receipt, till};
use crate::store::{Columns, MySqlStore, StoreError};

impl CalendarRecords for MySqlStore {
    fn campaigns(&self) -> Result<Vec<Campaign>, StoreError> {
        let mut conn = self.conn()?;
        let rows: Vec<Row> = conn.exec(
            "SELECT id, name, image, start_timestamp, total_days, lock_expired FROM calendar_campaigns \
             WHERE enabled = '1' ORDER BY id",
            (),
        )?;
        let mut campaigns = rows
            .into_iter()
            .map(|row| {
                let mut row = Columns(row);
                Ok(Campaign {
                    id: row.get("id")?,
                    name: row.get("name")?,
                    image: row.get("image")?,
                    since: row.get("start_timestamp")?,
                    days: row.get("total_days")?,
                    closes: row.flag("lock_expired")?,
                    rewards: Vec::new(),
                })
            })
            .collect::<Result<Vec<_>, StoreError>>()?;
        let rows: Vec<Row> = conn.exec(
            "SELECT id, campaign_id, day, product_name, custom_image, credits, pixels, points, points_type, badge, \
                    item_id, subscription_type, subscription_days \
             FROM calendar_rewards ORDER BY id",
            (),
        )?;
        for row in rows {
            let mut row = Columns(row);
            let campaign: i32 = row.get("campaign_id")?;
            let Some(campaign) = campaigns.iter_mut().find(|other| other.id == campaign) else {
                continue;
            };
            campaign.rewards.push(Reward {
                id: row.get("id")?,
                day: row.get::<Option<i32>>("day")?.unwrap_or_default().max(0),
                name: row.get("product_name")?,
                image: row.get("custom_image")?,
                credits: row.get("credits")?,
                duckets: row.get("pixels")?,
                points: row.get("points")?,
                currency: row.get("points_type")?,
                badge: row.get_or("badge", String::new())?,
                item: row.get("item_id")?,
                club: row.get("subscription_type")?,
                club_days: row.get("subscription_days")?,
            });
        }
        Ok(campaigns)
    }

    fn opened_doors(&self, user: i32, campaign: i32) -> Result<Vec<Opened>, StoreError> {
        let doors: Vec<(i32, i32)> = self.conn()?.exec(
            "SELECT day, reward_id FROM calendar_rewards_claimed WHERE user_id = ? AND campaign_id = ? \
             ORDER BY timestamp, day",
            (user, campaign),
        )?;
        let doors = doors.into_iter();
        Ok(doors.map(|(day, reward)| Opened { day, reward }).collect())
    }

    fn open_door(&self, opening: &Opening, fauna: &Fauna) -> Result<Option<Found>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let opened = work.exec_iter(
            "INSERT IGNORE INTO calendar_rewards_claimed (user_id, campaign_id, day, reward_id, timestamp) \
             VALUES (?, ?, ?, ?, ?)",
            (
                opening.user,
                opening.campaign,
                opening.door.day,
                opening.door.reward,
                opening.now,
            ),
        )?;
        let is_first = opened.affected_rows() == 1;
        drop(opened);
        if !is_first {
            work.rollback()?;
            return Ok(None);
        }
        let mut receipt = Receipt::default();
        let is_given = till::grant_within(
            &mut work,
            opening.user,
            &opening.goods,
            fauna,
            (&mut receipt, opening.now),
        )?;
        if !is_given {
            work.rollback()?;
            return Ok(None);
        }
        let Verdict::Done(lines) = book_within(&mut work, &opening.pay)? else {
            work.rollback()?;
            return Ok(None);
        };
        let pay = opening.pay.iter().zip(lines);
        let pay = pay.map(|(booking, line)| (booking.currency, booking.amount, line));
        receipt.paid.extend(pay);
        let club = match &opening.club {
            Some(joining) => match club::join_within(&mut work, joining)? {
                Some((is_new, _)) => {
                    let standing = club::membership(&mut work, joining.user, joining.club)?;
                    Some((standing, is_new))
                }
                None => None,
            },
            None => None,
        };
        work.commit()?;
        Ok(Some((receipt, club)))
    }
}
