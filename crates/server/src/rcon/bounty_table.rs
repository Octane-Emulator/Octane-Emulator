//! What a website's gifts ask, in the database.

use mysql::{TxOpts, params};

use super::bounty::{BountyRecords, Entry, Lent, MOST_GUILDS, MOST_MEMBERS};
use crate::account::table::add_settings;
use crate::achievement::Achievement;
use crate::club::table::membership;
use crate::club::{Club, Membership};
use crate::effect::Owned;
use crate::furniture::StoredItem;
use crate::pet::Fauna;
use crate::room::replica::{Kept, Replica, table as replica};
use crate::shop::{Good, NewBadge, Parcel, Receipt, till};
use crate::store::{MySqlStore, StoreError};
use crate::wheel::MOST_SPINS;

impl BountyRecords for MySqlStore {
    fn give_badges(
        &self,
        user: i32,
        codes: &[String],
    ) -> Result<Vec<Option<NewBadge>>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let given = codes.iter().map(|code| till::award(&mut work, user, code));
        let given = given.collect::<Result<Vec<_>, _>>()?;
        work.commit()?;
        Ok(given)
    }

    fn add_score(&self, user: i32, points: i32) -> Result<Option<i32>, StoreError> {
        let mut conn = self.conn()?;
        conn.exec_drop(
            "UPDATE users_settings \
             SET achievement_score = LEAST(CAST(achievement_score AS SIGNED) + ?, 2147483647) \
             WHERE user_id = ? LIMIT 1",
            (points, user),
        )?;
        Ok(conn.exec_first(
            "SELECT achievement_score FROM users_settings WHERE user_id = ? LIMIT 1",
            (user,),
        )?)
    }

    fn add_track_points(&self, user: i32, track: &str, points: i32) -> Result<i32, StoreError> {
        let mut conn = self.conn()?;
        conn.exec_drop(
            "INSERT INTO users_reward_tracks (user_id, track_id, points, premium) VALUES (?, ?, ?, 0) \
             ON DUPLICATE KEY UPDATE points = LEAST(CAST(points AS SIGNED) + VALUES(points), 2147483647)",
            (user, track, points),
        )?;
        let all: Option<i32> = conn.exec_first(
            "SELECT points FROM users_reward_tracks WHERE user_id = ? AND track_id = ?",
            (user, track),
        )?;
        Ok(all.unwrap_or_default())
    }

    fn add_spins(&self, user: i32, more: i32, (day, free): (i32, i32)) -> Result<(), StoreError> {
        // Whoever has more than anybody can have keeps that.
        Ok(self.conn()?.exec_drop(
            "INSERT INTO wheel_user_state (user_id, free_spins, extra_spins, last_reset) \
             VALUES (?, ?, ?, ?) \
             ON DUPLICATE KEY UPDATE \
                 extra_spins = LEAST(extra_spins + VALUES(extra_spins), GREATEST(extra_spins, ?))",
            (user, free, more.min(MOST_SPINS), day, MOST_SPINS),
        )?)
    }

    fn give_bubble(&self, user: i32, bubble: i32, now: i64) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        let given = conn.exec_iter(
            "INSERT IGNORE INTO users_chat_styles (user_id, style_id, timestamp) VALUES (?, ?, ?)",
            (user, bubble, now),
        )?;
        Ok(given.affected_rows() > 0)
    }

    fn give_effects(
        &self,
        user: i32,
        (effect, lasts): (i32, i32),
        count: i32,
        is_here: bool,
    ) -> Result<Owned, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let had: Option<(i32, i32)> = work.exec_first(
            "SELECT duration, total FROM users_effects WHERE user_id = ? AND effect = ? FOR UPDATE",
            (user, effect),
        )?;
        let (lasts, total) = match had {
            None if is_here && lasts == 0 => (0, 1),
            None => (lasts, count),
            // One for good takes the place of those that are not.
            Some((_, total)) if is_here && lasts == 0 => (0, total),
            Some((each, total)) => {
                let lasts = if is_here || each == 0 { each } else { lasts };
                (lasts, total.max(total.saturating_add(count).min(100)))
            }
        };
        work.exec_drop(
            "INSERT INTO users_effects (user_id, effect, total, duration) VALUES (?, ?, ?, ?) \
             ON DUPLICATE KEY UPDATE total = VALUES(total), duration = VALUES(duration)",
            (user, effect, total, lasts),
        )?;
        let since: Option<i64> = work.exec_first(
            "SELECT activation_timestamp FROM users_effects WHERE user_id = ? AND effect = ?",
            (user, effect),
        )?;
        work.commit()?;
        Ok(Owned {
            effect,
            lasts,
            since: since.unwrap_or(-1),
            total,
        })
    }

    fn give_recipe(&self, user: i32, recipe: i32) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        let given = conn.exec_iter(
            "INSERT IGNORE INTO users_recipes (user_id, recipe) VALUES (?, ?)",
            (user, recipe),
        )?;
        Ok(given.affected_rows() > 0)
    }

    fn give_tokens(&self, user: i32, tokens: i32) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "INSERT INTO users_marketplace_tokens (user_id, tokens) VALUES (?, ?) \
             ON DUPLICATE KEY UPDATE tokens = LEAST(2147483647, tokens + VALUES(tokens))",
            (user, tokens),
        )?)
    }

    fn hand_goods(
        &self,
        user: i32,
        goods: &[Good],
        fauna: &Fauna,
        now: i64,
    ) -> Result<Option<Receipt>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let mut receipt = Receipt::default();
        if !till::grant_within(&mut work, user, goods, fauna, (&mut receipt, now))? {
            work.rollback()?;
            return Ok(None);
        }
        work.commit()?;
        Ok(Some(receipt))
    }

    fn kept(&self, user: i32) -> Result<(usize, usize), StoreError> {
        let kept: Option<(usize, usize)> = self.conn()?.exec_first(
            "SELECT (SELECT COUNT(*) FROM users_pets WHERE user_id = :user AND room_id = 0), \
                 (SELECT COUNT(*) FROM bots WHERE user_id = :user AND room_id = 0)",
            params! { user },
        )?;
        Ok(kept.unwrap_or_default())
    }

    fn copy_room(&self, room: i32, owner: i32, name: &str) -> Result<Option<Replica>, StoreError> {
        replica::copy(&mut self.conn()?, room, (owner, name))
    }

    fn keep_as_template(&self, room: i32) -> Result<Option<Kept>, StoreError> {
        replica::keep_as_template(&mut self.conn()?, room)
    }

    fn put_in_guild(
        &self,
        guild: i32,
        user: i32,
        runs_it: bool,
        now: i64,
    ) -> Result<Entry, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        // Of somebody who is written down twice the highest counts.
        let level: Option<i32> = work.exec_first(
            "SELECT level_id FROM guilds_members WHERE guild_id = ? AND user_id = ? \
             ORDER BY level_id LIMIT 1 FOR UPDATE",
            (guild, user),
        )?;
        let refusal = match level {
            None | Some(3) => None,
            Some(2) if runs_it => None,
            Some(0..=2) => Some("already a member"),
            Some(_) => Some("user is blocked from this group"),
        };
        if let Some(why) = refusal {
            return Ok(Entry::Refused(why));
        }
        if level != Some(2) {
            let mut count = |of: &str, id: i32| -> Result<i32, StoreError> {
                let count: Option<i32> = work.exec_first(
                    format!("SELECT COUNT(*) FROM guilds_members WHERE {of} = ? AND level_id < 3"),
                    (id,),
                )?;
                Ok(count.unwrap_or_default())
            };
            if count("user_id", user)? >= MOST_GUILDS {
                return Ok(Entry::Refused("user is in too many groups"));
            }
            if count("guild_id", guild)? >= MOST_MEMBERS {
                return Ok(Entry::Refused("group is full"));
            }
        }
        let rank = if runs_it { 1 } else { 2 };
        let written = match level {
            None => work.exec_iter(
                "INSERT INTO guilds_members (guild_id, user_id, member_since, level_id) \
                 SELECT ?, ?, ?, ? FROM DUAL WHERE NOT EXISTS \
                     (SELECT 1 FROM guilds_members WHERE guild_id = ? AND user_id = ?)",
                (guild, user, now, rank, guild, user),
            )?,
            Some(from) => work.exec_iter(
                "UPDATE guilds_members SET level_id = ?, member_since = IF(? = 3, ?, member_since) \
                 WHERE guild_id = ? AND user_id = ? AND level_id = ? LIMIT 1",
                (rank, from, now, guild, user, from),
            )?,
        };
        let is_in = written.affected_rows() == 1;
        drop(written);
        if !is_in {
            return Ok(Entry::Refused("membership changed meanwhile, try again"));
        }
        work.commit()?;
        Ok(Entry::Made)
    }

    fn send_present(
        &self,
        article: Option<i32>,
        parcel: &Parcel,
    ) -> Result<Vec<StoredItem>, StoreError> {
        till::present(&mut self.conn()?, article, parcel)
    }

    fn lent_rank(&self, user: i32) -> Result<Option<Lent>, StoreError> {
        let lent: Option<(i32, i32, i64)> = self.conn()?.exec_first(
            "SELECT rank_id, previous_rank_id, expires_at FROM user_temporary_ranks \
             WHERE user_id = ? LIMIT 1",
            (user,),
        )?;
        Ok(lent.map(|(rank, then, until)| Lent { rank, then, until }))
    }

    fn counted_for(&self, user: i32, achievement: &Achievement) -> Result<(i32, i32), StoreError> {
        let mut conn = self.conn()?;
        let progress: Option<i32> = conn.exec_first(
            "SELECT progress FROM users_achievements \
             WHERE user_id = ? AND achievement_name = ? LIMIT 1",
            (user, &achievement.name),
        )?;
        let waits: Option<i64> = conn.exec_first(
            "SELECT amount FROM users_achievements_queue \
             WHERE user_id = ? AND achievement_id = ? LIMIT 1",
            (user, achievement.id),
        )?;
        let waits = i32::try_from(waits.unwrap_or_default().max(0)).unwrap_or(i32::MAX);
        Ok((progress.unwrap_or_default().max(0), waits))
    }

    fn give_clothing(&self, user: i32, cloth: i32) -> Result<Option<bool>, StoreError> {
        let mut conn = self.conn()?;
        let there: Option<i32> = conn.exec_first(
            "SELECT id FROM catalog_clothing WHERE id = ? LIMIT 1",
            (cloth,),
        )?;
        if there.is_none() {
            return Ok(None);
        }
        let given = conn.exec_iter(
            "INSERT IGNORE INTO users_clothing (user_id, clothing_id) VALUES (?, ?)",
            (user, cloth),
        )?;
        Ok(Some(given.affected_rows() > 0))
    }

    fn settle_in(&self, user: i32) -> Result<(), StoreError> {
        add_settings(&mut self.conn()?, user)
    }

    fn shorten_club(
        &self,
        user: i32,
        club: Club,
        by: Option<i32>,
        now: i64,
    ) -> Result<Option<Membership>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let current: Option<(u64, i64)> = work.exec_first(
            "SELECT id, timestamp_start + duration - ? FROM users_subscriptions \
             WHERE user_id = ? AND subscription_type = ? AND active = 1 \
                 AND timestamp_start + duration > ? \
             ORDER BY timestamp_start + duration DESC, id DESC LIMIT 1 FOR UPDATE",
            (now, user, club.name(), now),
        )?;
        let Some((id, left)) = current else {
            return Ok(None);
        };
        let by = by.map_or(left, |by| left.min(by.into()));
        work.exec_drop(
            "UPDATE users_subscriptions SET duration = duration - ? WHERE id = ?",
            (by, id),
        )?;
        let stands = membership(&mut work, user, club)?;
        work.commit()?;
        Ok(Some(stands))
    }
}
