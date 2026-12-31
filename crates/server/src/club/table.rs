//! Who is in a club, and what that costs, in the database.

use mysql::prelude::Queryable;
use mysql::{Transaction, TxOpts};
use octane_persistence::{PooledConn, Prepared};

use super::payday::{Payday, Payment};
use super::{Choice, Club, Joined, Joining, Limits, Membership, Plan, Sort, Spell};
use crate::furniture::{StoredItem, table as furniture};
use crate::lending::table as lending;
use crate::purse::table::book_within;
use crate::purse::{Booked, Booking, Currency, Verdict};
use crate::shop::till::{Price, id_of, take};
use crate::store::{Columns, StoreError};
use crate::wired::api::boxes;

type Conn = Prepared<PooledConn>;
type Work<'a> = Prepared<Transaction<'a>>;
/// What somebody has paid of a currency, and what the books say of it.
type Paid = (Currency, i32, Booked);

/// The setting that says when the next payday is.
const NEXT_PAYDAY: &str = "subscriptions.hc.payday.next_date";

/// What the clubs offer. What cannot be read is reported, and is not in it.
pub(crate) fn plans(conn: &mut Conn) -> Result<Vec<Plan>, StoreError> {
    let rows = conn.exec(
        "SELECT id, name, days, credits, points, points_type, type, deal, giftable \
         FROM catalog_club_offers WHERE enabled = '1' ORDER BY id",
        (),
    )?;
    let plans = rows.into_iter().map(|row| plan(&mut Columns(row)));
    Ok(plans
        .filter_map(|plan| {
            plan.inspect_err(|error| tracing::error!(%error, "an offer of the club is left out"))
                .ok()
        })
        .collect())
}

fn plan(row: &mut Columns) -> Result<Plan, StoreError> {
    let sort: String = row.get("type")?;
    Ok(Plan {
        id: row.get("id")?,
        name: row.get("name")?,
        days: row.get("days")?,
        credits: row.get("credits")?,
        points: row.get("points")?,
        currency: row.get("points_type")?,
        sort: Sort::of(&sort),
        is_a_deal: row.flag("deal")?,
        is_giftable: row.flag("giftable")?,
    })
}

/// How somebody stands with a club.
pub(crate) fn membership<C: Queryable>(
    conn: &mut Prepared<C>,
    user: i32,
    club: Club,
) -> Result<Membership, StoreError> {
    let spells: Vec<(i64, i64, bool)> = conn.exec(
        "SELECT timestamp_start, duration, active FROM users_subscriptions \
         WHERE user_id = ? AND subscription_type = ? \
             AND timestamp_start IS NOT NULL AND duration IS NOT NULL AND active IS NOT NULL",
        (user, club.name()),
    )?;
    let spells: Vec<Spell> = spells
        .into_iter()
        .map(|(since, lasts, is_open)| Spell {
            since,
            lasts,
            is_open,
        })
        .collect();
    Ok(Membership::of(&spells))
}

/// Has somebody pay and be in a club for that long, or neither.
pub(crate) fn join(conn: &mut Conn, joining: &Joining) -> Result<Joined, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let Some((is_new, paid)) = join_within(&mut work, joining)? else {
        work.rollback()?;
        return Ok(Joined::TooPoor);
    };
    work.commit()?;
    Ok(Joined::Done {
        membership: membership(conn, joining.user, joining.club)?,
        is_new,
        paid,
    })
}

/// Has somebody be in a club, as a part of something else. Says whether they were not in it before and what they have
/// paid, or `None` when they cannot.
pub(crate) fn join_within(
    work: &mut Work<'_>,
    joining: &Joining,
) -> Result<Option<(bool, Vec<Paid>)>, StoreError> {
    let Joining {
        user,
        payer,
        club,
        bill,
        ..
    } = *joining;
    let price = Price {
        credits: if joining.is_spared.0 { 0 } else { bill.credits },
        points: if joining.is_spared.1 { 0 } else { bill.points },
        currency: bill.currency,
    };
    let name = format!("catalog-payment:{payer}");
    let Some(paid) = take(work, payer, price, &name, true)? else {
        return Ok(None);
    };
    if club == Club::Builders {
        lending::allow(work, user, joining.allotment)?;
    }
    if bill.seconds == 0 {
        return Ok(Some((false, paid)));
    }
    let current: Option<(u64, i64, i64)> = work.exec_first(
        "SELECT id, timestamp_start, duration FROM users_subscriptions \
         WHERE user_id = ? AND subscription_type = ? AND active = 1 \
             AND timestamp_start + duration > ? \
         ORDER BY timestamp_start + duration DESC, id DESC LIMIT 1 FOR UPDATE",
        (user, club.name(), joining.now),
    )?;
    let seconds = i64::from(bill.seconds);
    // When it ends has to be a number that the client can take.
    let within = |since: i64, lasts: i64| lasts.min(i64::from(i32::MAX).saturating_sub(since));
    if let Some((id, since, lasts)) = current {
        work.exec_drop(
            "UPDATE users_subscriptions SET duration = ? WHERE id = ?",
            (within(since, lasts.saturating_add(seconds)), id),
        )?;
    } else {
        work.exec_drop(
            "INSERT INTO users_subscriptions \
                 (user_id, subscription_type, timestamp_start, duration, active) \
             VALUES (?, ?, ?, ?, 1)",
            (user, club.name(), joining.now, within(joining.now, seconds)),
        )?;
        if let Some(Limits { friends, rooms }) = joining.limits.filter(|_| club == Club::Habbo) {
            work.exec_drop(
                "UPDATE users_settings SET max_friends = ?, max_rooms = ?, last_hc_payday = ? \
                 WHERE user_id = ?",
                (friends, rooms, joining.counts_from, user),
            )?;
        }
    }
    Ok(Some((current.is_none(), paid)))
}

/// Writes down that somebody's time in the club is over.
pub(crate) fn leave(
    conn: &mut Conn,
    user: i32,
    limits: Limits,
    now: i64,
) -> Result<(), StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let left = work.exec_iter(
        "UPDATE users_subscriptions SET active = 0 \
         WHERE user_id = ? AND subscription_type = ? AND active = 1 \
             AND timestamp_start + duration <= ?",
        (user, Club::Habbo.name(), now),
    )?;
    if left.affected_rows() > 0 {
        drop(left);
        work.exec_drop(
            "UPDATE users_settings SET max_friends = ?, max_rooms = ? WHERE user_id = ?",
            (limits.friends, limits.rooms, user),
        )?;
    } else {
        drop(left);
    }
    Ok(work.commit()?)
}

/// What somebody has spent since the last payday. When the hotel's own question for that cannot be
/// answered, it is reported and comes to nothing.
pub(crate) fn spent<C: Queryable>(
    conn: &mut Prepared<C>,
    user: i32,
    payday: &Payday,
) -> Result<i32, StoreError> {
    let since: Option<Option<i64>> = conn.exec_first(
        "SELECT last_hc_payday FROM users_settings WHERE user_id = ?",
        (user,),
    )?;
    let since = since.flatten().unwrap_or(0);
    let Some((question, answers)) = payday.question_for(user, since) else {
        tracing::error!("the question for what the club has spent asks for more than there is");
        return Ok(0);
    };
    let spent = conn
        .exec(question, answers)
        .map_err(StoreError::from)
        .and_then(|rows| {
            rows.into_iter()
                .next_back()
                .map_or(Ok(0), |row| Columns(row).get_or::<i64>("amount_spent", 0))
        })
        .inspect_err(|error| tracing::error!(user, %error, "what they spent is not known"))
        .unwrap_or(0);
    Ok(i32::try_from(spent).unwrap_or(i32::MAX))
}

/// Holds payday: writes down what everybody in the club is due, and when the next is. Says who has
/// something coming.
pub(crate) fn hold_payday(
    conn: &mut Conn,
    payday: &Payday,
    next: &str,
    now: i64,
) -> Result<Vec<i32>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let members: Vec<i32> = work.exec(
        "SELECT DISTINCT user_id FROM users_subscriptions \
         WHERE subscription_type = ? AND active = 1 AND timestamp_start < ? \
             AND timestamp_start + duration > ? AND user_id IS NOT NULL ORDER BY user_id",
        (Club::Habbo.name(), now, now),
    )?;
    let mut paid = Vec::new();
    for user in members {
        let since = membership(&mut work, user, Club::Habbo)?.since;
        let due = payday.due(since, spent(&mut work, user, payday)?, now);
        if due.total() > 0 {
            work.exec_drop(
                "INSERT INTO logs_hc_payday (timestamp, user_id, hc_streak, total_coins_spent, \
                     reward_coins_spent, reward_streak, total_payout, currency, claimed) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, 0)",
                (
                    now,
                    user,
                    due.days,
                    due.spent,
                    due.for_spending,
                    due.for_staying,
                    due.total(),
                    &payday.currency,
                ),
            )?;
            paid.push(user);
        }
        work.exec_drop(
            "UPDATE users_settings SET last_hc_payday = ? WHERE user_id = ?",
            (now, user),
        )?;
    }
    work.exec_drop(
        "UPDATE emulator_settings SET `value` = ? WHERE `key` = ?",
        (next, NEXT_PAYDAY),
    )?;
    work.commit()?;
    Ok(paid)
}

/// Pays somebody what they are still owed of the paydays there have been.
pub(crate) fn fetch(conn: &mut Conn, user: i32) -> Result<Vec<Payment>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let owed: Vec<(u32, Option<u32>, Option<String>)> = work.exec(
        "SELECT id, total_payout, currency FROM logs_hc_payday \
         WHERE user_id = ? AND claimed = 0 ORDER BY id FOR UPDATE",
        (user,),
    )?;
    let mut payments = Vec::new();
    for (line, amount, currency) in owed {
        let amount = i32::try_from(amount.unwrap_or(0)).unwrap_or(i32::MAX);
        let currency = Payday::paid_in(&currency.unwrap_or_default());
        let booked = match currency.filter(|_| amount > 0) {
            None => None,
            Some(currency) => {
                let reason = if currency == Currency::CREDITS {
                    "economy.api.credits"
                } else {
                    "economy.api.currency"
                };
                let booking = Booking::grant(user, currency, amount, reason);
                let Verdict::Done(lines) = book_within(&mut work, &[booking])? else {
                    // They have as much as they can have, and get it another time.
                    continue;
                };
                lines.into_iter().next().map(|line| (currency, line))
            }
        };
        work.exec_drop(
            "UPDATE logs_hc_payday SET claimed = 1 WHERE id = ?",
            (line,),
        )?;
        payments.push(Payment { amount, booked });
    }
    work.commit()?;
    Ok(payments)
}

/// Gives somebody a gift of the club, unless they have had all they had coming.
pub(crate) fn give(
    conn: &mut Conn,
    choice: &Choice,
) -> Result<Option<Vec<StoredItem>>, StoreError> {
    /// How long a name is kept.
    const NAME: usize = 100;
    let mut work = conn.transaction(TxOpts::default())?;
    if !counts_gift(&mut work, choice)? {
        work.rollback()?;
        return Ok(None);
    }
    let mut given = Vec::new();
    for article in &choice.articles {
        if !boxes::may_have(&mut work, choice.user, *article)? {
            continue;
        }
        let item = id_of(&work.exec_iter(
            "INSERT INTO items (user_id, item_id, extra_data, limited_data) VALUES (?, ?, '', '0:0')",
            (choice.user, article),
        )?);
        given.extend(furniture::one(&mut work, item)?);
    }
    if given.is_empty() {
        // It would be counted, and they would have nothing.
        work.rollback()?;
        return Ok(None);
    }
    let name: String = choice.name.chars().take(NAME).collect();
    work.exec_drop(
        "INSERT INTO club_gift_claims (user_id, catalog_item_id, catalog_name, claimed_at) \
         VALUES (?, ?, ?, ?)",
        (choice.user, choice.offer, name, choice.now),
    )?;
    work.commit()?;
    Ok(Some(given))
}

fn counts_gift(work: &mut Work<'_>, choice: &Choice) -> Result<bool, StoreError> {
    let counted = work.exec_iter(
        "UPDATE users_settings SET hc_gifts_claimed = COALESCE(hc_gifts_claimed, 0) + 1 \
         WHERE user_id = ? AND COALESCE(hc_gifts_claimed, 0) < ?",
        (choice.user, choice.gifts),
    )?;
    Ok(counted.affected_rows() > 0)
}
