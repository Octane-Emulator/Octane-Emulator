//! What names are dressed up with, in the database.

use mysql::{Row, TxOpts};

use super::records::{Adornment, FineryRecords, Wearing};
use super::rules::Cost;
use super::{Finery, IconOffer, NickIcon, Offers, Prefix, order};
use crate::purse::table::book_within;
use crate::purse::{Booked, Booking, Name, Verdict};
use crate::store::{Columns, MySqlStore, StoreError};

/// What both a text that is for sale and one somebody has consist of.
fn prefix(row: &mut Columns) -> Result<Prefix, StoreError> {
    Ok(Prefix {
        text: row.get("text")?,
        colour: row.get("color")?,
        icon: row.get("icon")?,
        effect: row.get("effect")?,
        font: row.get("font")?,
        name: row.get("display_name")?,
        points: row.get("points")?,
        currency: row.get("points_type")?,
        ..Prefix::default()
    })
}

fn own(row: Row) -> Result<Prefix, StoreError> {
    let mut row = Columns(row);
    Ok(Prefix {
        id: row.get("id")?,
        offer: row.get("catalog_prefix_id")?,
        is_own: row.flag("is_custom")?,
        is_worn: row.flag("active")?,
        ..prefix(&mut row)?
    })
}

fn for_sale(row: Row) -> Result<Prefix, StoreError> {
    let mut row = Columns(row);
    Ok(Prefix {
        offer: row.get("id")?,
        ..prefix(&mut row)?
    })
}

/// How what somebody pays is written down.
fn booking(user: i32, what: &Adornment, (name, unique): (&str, &str), cost: Cost) -> Booking {
    let (currency, amount, part) = cost;
    let whole = format!("{name}:{unique}");
    let (kind, reason, note) = match what {
        Adornment::Prefix(prefix) if prefix.is_own => (
            "prefix_purchase",
            "inventory.prefix.purchase",
            whole.clone(),
        ),
        Adornment::Prefix(prefix) => (
            "catalog_prefix_purchase",
            "inventory.catalog_prefix.purchase",
            format!("catalogPrefixId={}", prefix.offer),
        ),
        Adornment::Icon(key) => (
            "nick_icon_purchase",
            "inventory.nick_icon.purchase",
            key.clone(),
        ),
    };
    Booking {
        name: Name::Only(format!("{whole}{part}")),
        what: kind,
        note,
        ..Booking::grant(user, currency, amount.saturating_neg(), reason)
    }
}

impl FineryRecords for MySqlStore {
    fn finery(&self, user: i32) -> Result<Finery, StoreError> {
        let mut conn = self.conn()?;
        let prefixes: Vec<Row> = conn.exec(
            "SELECT id, text, color, icon, effect, font, catalog_prefix_id, display_name, points, points_type, \
                 is_custom, active \
             FROM user_prefixes WHERE user_id = ? ORDER BY id",
            (user,),
        )?;
        let icons: Vec<(i32, String, bool)> = conn.exec(
            "SELECT id, icon_key, active FROM user_nick_icons WHERE user_id = ? ORDER BY id",
            (user,),
        )?;
        let asked: Option<String> = conn.exec_first(
            "SELECT display_order FROM user_visual_settings WHERE user_id = ? LIMIT 1",
            (user,),
        )?;
        let icon = |(id, key, is_worn)| NickIcon { id, key, is_worn };
        Ok(Finery {
            prefixes: prefixes.into_iter().map(own).collect::<Result<_, _>>()?,
            icons: icons.into_iter().map(icon).collect(),
            order: order(&asked.unwrap_or_default()),
        })
    }

    fn finery_offers(&self) -> Result<Offers, StoreError> {
        let mut conn = self.conn()?;
        let icons: Vec<(String, String, i32, i32)> = conn.exec(
            "SELECT icon_key, display_name, points, points_type FROM custom_nick_icons_catalog \
             WHERE enabled = 1 ORDER BY sort_order, id",
            (),
        )?;
        let prefixes: Vec<Row> = conn.exec(
            "SELECT id, display_name, text, color, icon, effect, font, points, points_type \
             FROM custom_prefixes_catalog WHERE enabled = 1 ORDER BY sort_order, id",
            (),
        )?;
        let settings: Vec<(String, String)> =
            conn.exec("SELECT key_name, `value` FROM custom_prefix_settings", ())?;
        let reserved: Vec<String> =
            conn.exec("SELECT word FROM custom_prefix_blacklist ORDER BY id", ())?;
        let icon = |(key, name, points, currency)| IconOffer {
            key,
            name,
            points,
            currency,
        };
        let settings = settings.into_iter();
        Ok(Offers {
            icons: icons.into_iter().map(icon).collect(),
            prefixes: prefixes
                .into_iter()
                .map(for_sale)
                .collect::<Result<_, _>>()?,
            // One that is no number is as if it were not there.
            settings: settings
                .filter_map(|(name, value)| Some((name, value.parse().ok()?)))
                .collect(),
            reserved,
        })
    }

    fn icon_for_sale(&self, key: &str) -> Result<Option<bool>, StoreError> {
        Ok(self.conn()?.exec_first(
            "SELECT enabled FROM custom_nick_icons_catalog WHERE icon_key = ? LIMIT 1",
            (key,),
        )?)
    }

    fn wear_finery(&self, user: i32, what: &Wearing) -> Result<(), StoreError> {
        let mut conn = self.conn()?;
        match what {
            Wearing::Prefix(id) => conn.exec_drop(
                "UPDATE user_prefixes SET active = (id = ?) WHERE user_id = ?",
                (id, user),
            )?,
            Wearing::Icon(id) => conn.exec_drop(
                "UPDATE user_nick_icons SET active = (id = ?) WHERE user_id = ?",
                (id, user),
            )?,
            Wearing::Order(order) => conn.exec_drop(
                "INSERT INTO user_visual_settings (user_id, display_order) VALUES (?, ?) \
                 ON DUPLICATE KEY UPDATE display_order = VALUES(display_order)",
                (user, order),
            )?,
        }
        Ok(())
    }

    fn drop_prefix(&self, user: i32, prefix: i32) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "DELETE FROM user_prefixes WHERE id = ? AND user_id = ?",
            (prefix, user),
        )?)
    }

    fn buy_finery(
        &self,
        user: i32,
        what: &Adornment,
        costs: &[Cost],
    ) -> Result<Option<(i32, Vec<Booked>)>, StoreError> {
        let mut conn = self.conn()?;
        let mut change = conn.transaction(TxOpts::default())?;
        let (name, made) = match what {
            Adornment::Prefix(prefix) => {
                let values = (
                    (
                        user,
                        &prefix.text,
                        &prefix.colour,
                        &prefix.icon,
                        &prefix.effect,
                        &prefix.font,
                    ),
                    (
                        prefix.offer,
                        &prefix.name,
                        prefix.points,
                        prefix.currency,
                        prefix.is_own,
                    ),
                );
                let ((user, text, colour, icon, effect, font), (offer, name, points, of, is_own)) =
                    values;
                let made = change.exec_iter(
                    "INSERT INTO user_prefixes (user_id, text, color, icon, effect, font, active, \
                         catalog_prefix_id, display_name, points, points_type, is_custom) \
                     VALUES (?, ?, ?, ?, ?, ?, 0, ?, ?, ?, ?, ?)",
                    (
                        user, text, colour, icon, effect, font, offer, name, points, of, is_own,
                    ),
                )?;
                let name = if prefix.is_own {
                    format!("prefix-purchase:{user}")
                } else {
                    format!("catalog-prefix:{user}:{offer}")
                };
                (name, made.last_insert_id())
            }
            Adornment::Icon(key) => {
                let made = change.exec_iter(
                    "INSERT INTO user_nick_icons (user_id, icon_key, active) VALUES (?, ?, 0)",
                    (user, key),
                )?;
                (format!("nick-icon:{user}:{key}"), made.last_insert_id())
            }
        };
        let id = i32::try_from(made.unwrap_or_default()).unwrap_or(i32::MAX);
        let unique: Option<String> = change.exec_first("SELECT UUID()", ())?;
        let unique = unique.unwrap_or_default();
        let bookings: Vec<Booking> = costs
            .iter()
            .map(|&cost| booking(user, what, (&name, &unique), cost))
            .collect();
        let Verdict::Done(lines) = book_within(&mut change, &bookings)? else {
            change.rollback()?;
            return Ok(None);
        };
        change.commit()?;
        Ok(Some((id, lines)))
    }
}
