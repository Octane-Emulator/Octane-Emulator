//! The same in the database.

use mysql::prelude::Queryable;
use mysql::{Row, TxOpts};
use polaris_persistence::Prepared;

use super::records::{Claim, SundryRecords};
use super::{Choice, Discord, Look, Outcome, RoomWith};
use crate::pet::Fauna;
use crate::shop::till;
use crate::shop::{Good, Receipt};
use crate::store::{Columns, MySqlStore, StoreError};

/// The most rooms a client is told of.
const MOST_ROOMS: i32 = 200;
/// The colour of a pet that is had for nothing.
const COLOUR: &str = "FFFFFF";

fn has_choices<C: Queryable>(conn: &mut Prepared<C>, claim: &str) -> Result<bool, StoreError> {
    let any: Option<i32> = conn.exec_first(
        "SELECT 1 FROM special_items_free_claim_choices WHERE claim_id = ? LIMIT 1",
        (claim,),
    )?;
    Ok(any.is_some())
}

/// The furniture behind something that is had for nothing, or 0 when there is only a choice. `None` when it is not to be had.
fn on_offer<C: Queryable>(conn: &mut Prepared<C>, claim: &str) -> Result<Option<i32>, StoreError> {
    let row: Option<Row> = conn.exec_first(
        "SELECT item_id, enabled FROM special_items_free_claims WHERE claim_id = ?",
        (claim,),
    )?;
    let item = match row.map(Columns) {
        None => 0,
        Some(mut row) => {
            if row.get::<i32>("enabled")? == 0 {
                return Ok(None);
            }
            row.get("item_id")?
        }
    };
    if item > 0 {
        return Ok(Some(item));
    }
    Ok(has_choices(conn, claim)?.then_some(0))
}

fn choice_of<C: Queryable>(
    conn: &mut Prepared<C>,
    claim: &str,
    choice: i32,
) -> Result<Option<Choice>, StoreError> {
    let row: Option<Row> = conn.exec_first(
        "SELECT item_id, pet_type, pet_breed, pet_name, badge_code \
         FROM special_items_free_claim_choices WHERE claim_id = ? AND choice = ?",
        (claim, choice),
    )?;
    let Some(mut row) = row.map(Columns) else {
        return Ok(None);
    };
    let name: String = row.get("pet_name")?;
    let badge: String = row.get("badge_code")?;
    let pet = (row.get("pet_type")?, row.get("pet_breed")?, name.as_str());
    Ok(Choice::new(row.get("item_id")?, pet, &badge))
}

/// What is handed over for a choice. A pet the hotel does not have is left out.
fn goods(choice: Choice, fauna: &Fauna) -> Vec<Good> {
    let mut goods = Vec::new();
    if choice.item > 0 {
        goods.push(Good::piece(choice.item, String::new()));
    }
    if let Some((species, breed, name)) = choice.pet {
        if fauna.knows(species) {
            goods.push(Good::Pet {
                name,
                species,
                breed,
                colour: COLOUR.to_owned(),
            });
        } else {
            tracing::warn!(species, "there is no such pet to have for nothing");
        }
    }
    if !choice.badge.is_empty() {
        goods.push(Good::Badge(choice.badge));
    }
    goods
}

impl SundryRecords for MySqlStore {
    fn first_looks(&self) -> Result<Vec<Look>, StoreError> {
        let rows: Vec<Row> = self.conn()?.exec(
            "SELECT gender, figure FROM hot_looks WHERE enabled = 1 ORDER BY sort_order, id",
            (),
        )?;
        let looks = rows.into_iter().map(|row| {
            let mut row = Columns(row);
            let (gender, figure): (String, String) = (row.get("gender")?, row.get("figure")?);
            Ok(Look::new(&gender, &figure))
        });
        looks.filter_map(Result::transpose).collect()
    }

    fn discord_of(&self, user: i32) -> Result<Discord, StoreError> {
        let row: Option<Row> = self.conn()?.exec_first(
            "SELECT preference_version, show_habbo, share_activity, hide_in_hidden_rooms, allow_joining \
             FROM users_discord_settings WHERE user_id = ?",
            (user,),
        )?;
        let Some(mut row) = row.map(Columns) else {
            return Ok(Discord::default());
        };
        Ok(Discord {
            version: row.get::<i32>("preference_version")?.max(0),
            shows_user: row.flag("show_habbo")?,
            shares_activity: row.flag("share_activity")?,
            hides_in_hidden_rooms: row.flag("hide_in_hidden_rooms")?,
            lets_join: row.flag("allow_joining")?,
        })
    }

    fn keep_discord(&self, user: i32, discord: &Discord) -> Result<(), StoreError> {
        let switch = |is_on| if is_on { "1" } else { "0" };
        Ok(self.conn()?.exec_drop(
            "INSERT INTO users_discord_settings \
             (user_id, preference_version, show_habbo, share_activity, hide_in_hidden_rooms, allow_joining) \
             VALUES (?, ?, ?, ?, ?, ?) ON DUPLICATE KEY UPDATE \
             preference_version = VALUES(preference_version), show_habbo = VALUES(show_habbo), \
             share_activity = VALUES(share_activity), \
             hide_in_hidden_rooms = VALUES(hide_in_hidden_rooms), \
             allow_joining = VALUES(allow_joining)",
            (
                user,
                discord.version,
                switch(discord.shows_user),
                switch(discord.shares_activity),
                switch(discord.hides_in_hidden_rooms),
                switch(discord.lets_join),
            ),
        )?)
    }

    fn rooms_with(&self, user: i32) -> Result<Vec<RoomWith>, StoreError> {
        let rows: Vec<Row> = self.conn()?.exec(
            "SELECT i.room_id, r.name, r.owner_name, COUNT(*) AS much \
             FROM items i INNER JOIN rooms r ON r.id = i.room_id \
             WHERE i.user_id = ? AND i.room_id > 0 \
             GROUP BY i.room_id, r.name, r.owner_name \
             ORDER BY much DESC, r.name, i.room_id LIMIT ?",
            (user, MOST_ROOMS),
        )?;
        let rooms = rows.into_iter().map(|row| {
            let mut row = Columns(row);
            Ok(RoomWith {
                room: row.get("room_id")?,
                name: row.get_or("name", String::new())?,
                owner: row.get_or("owner_name", String::new())?,
                count: row.get("much")?,
            })
        });
        rooms.collect()
    }

    fn much_in(&self, user: i32, room: i32) -> Result<i32, StoreError> {
        let much: Option<i32> = self.conn()?.exec_first(
            "SELECT COUNT(*) FROM items WHERE user_id = ? AND room_id = ?",
            (user, room),
        )?;
        Ok(much.unwrap_or_default())
    }

    fn has_claimed(&self, user: i32, name: &str) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        if on_offer(&mut conn, name)?.is_none() {
            return Ok(true);
        }
        let had: Option<i32> = conn.exec_first(
            "SELECT 1 FROM users_special_item_claims WHERE user_id = ? AND claim_id = ? LIMIT 1",
            (user, name),
        )?;
        Ok(had.is_some())
    }

    fn claim(
        &self,
        claim: &Claim,
        is_known: &dyn Fn(i32) -> bool,
        fauna: &Fauna,
    ) -> Result<(Outcome, Receipt), StoreError> {
        let nothing = |outcome| Ok((outcome, Receipt::default()));
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let Some(item) = on_offer(&mut work, &claim.name)? else {
            return nothing(Outcome::Unavailable);
        };
        let choice = match claim.choice {
            Some(choice) => choice_of(&mut work, &claim.name, choice)?,
            None if has_choices(&mut work, &claim.name)? => None,
            None => Some(Choice {
                item,
                ..Choice::default()
            }),
        };
        let Some(choice) = choice else {
            return nothing(Outcome::NoChoice);
        };
        if choice.item > 0 && !is_known(choice.item) {
            tracing::warn!(
                claim = claim.name,
                item = choice.item,
                "there is no such furniture"
            );
            return nothing(Outcome::Unavailable);
        }
        let is_first = {
            let noted = work.exec_iter(
                "INSERT IGNORE INTO users_special_item_claims (user_id, claim_id, item_id, claimed_at) \
                 VALUES (?, ?, ?, ?)",
                (claim.user, &claim.name, choice.item, claim.now),
            )?;
            noted.affected_rows() == 1
        };
        if !is_first {
            return nothing(Outcome::Had);
        }
        let mut receipt = Receipt::default();
        let goods = goods(choice, fauna);
        let got = (&mut receipt, claim.now);
        if !till::grant_within(&mut work, claim.user, &goods, fauna, got)? {
            work.rollback()?;
            return nothing(Outcome::Failed);
        }
        work.commit()?;
        Ok((Outcome::Claimed, receipt))
    }

    fn is_numbered(&self, article: i32) -> Result<bool, StoreError> {
        let any: Option<i32> = self.conn()?.exec_first(
            "SELECT 1 FROM items WHERE item_id = ? AND limited_data <> '0:0' LIMIT 1",
            (article,),
        )?;
        Ok(any.is_some())
    }
}
