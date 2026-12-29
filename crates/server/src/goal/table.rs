//! What everybody works for together, in the database.

use mysql::prelude::Queryable;
use mysql::{Row, TxOpts};
use polaris_persistence::Prepared;

use super::records::GoalRecords;
use super::{Goal, MOST_PRIZES, Share, Won, numbers, prize_for};
use crate::front::Winner;
use crate::pet::Fauna;
use crate::shop::{Good, Receipt, till};
use crate::store::{Columns, MySqlStore, StoreError};

/// Which somebody is who has done this much.
fn rank_of<C: Queryable>(conn: &mut Prepared<C>, goal: i32, score: i32) -> Result<i32, StoreError> {
    let better: Option<i32> = conn.exec_first(
        "SELECT COUNT(*) FROM community_goal_contributions WHERE goal_id = ? AND score > ?",
        (goal, score),
    )?;
    Ok(better.map_or(0, |better| better.saturating_add(1)))
}

fn has_had<C: Queryable>(
    conn: &mut Prepared<C>,
    name: &str,
    user: i32,
) -> Result<bool, StoreError> {
    let had: Option<i32> = conn.exec_first(
        "SELECT 1 FROM community_goal_rewards_claimed WHERE goal_code = ? AND user_id = ?",
        (name, user),
    )?;
    Ok(had.is_some())
}

impl GoalRecords for MySqlStore {
    fn goal(&self) -> Result<Option<Goal>, StoreError> {
        let row: Option<Row> = self.conn()?.exec_first("SELECT id, code, total_score, level_thresholds, reward_user_limits, vote_options, expires_at \
             FROM community_goals WHERE enabled = 1 AND active = 1 ORDER BY id LIMIT 1", ())?;
        row.map(|row| {
            let mut row = Columns(row);
            Ok(Goal {
                id: row.get("id")?,
                code: row.get("code")?,
                score: row.get("total_score")?,
                levels: numbers(&row.get::<String>("level_thresholds")?),
                limits: numbers(&row.get::<String>("reward_user_limits")?),
                options: numbers(&row.get::<String>("vote_options")?),
                until: row.get("expires_at")?,
            })
        })
        .transpose()
    }

    fn goal_share(&self, goal: i32, user: i32) -> Result<Share, StoreError> {
        let mut conn = self.conn()?;
        let score: Option<i32> = conn.exec_first(
            "SELECT score FROM community_goal_contributions WHERE goal_id = ? AND user_id = ?",
            (goal, user),
        )?;
        let score = score.unwrap_or_default();
        let rank = if score > 0 {
            rank_of(&mut conn, goal, score)?
        } else {
            0
        };
        Ok(Share { score, rank })
    }

    fn goal_leaders(&self, code: &str, most: i32) -> Result<Vec<Winner>, StoreError> {
        let rows: Vec<Row> = self.conn()?.exec(
            "SELECT c.user_id, c.score, u.username, u.look FROM community_goals g \
             INNER JOIN community_goal_contributions c ON c.goal_id = g.id \
             INNER JOIN users u ON u.id = c.user_id \
             WHERE g.code = ? AND g.enabled = 1 AND c.score > 0 \
             ORDER BY c.score DESC, c.updated_at ASC, c.user_id ASC LIMIT ?",
            (code, most),
        )?;
        let mut leaders: Vec<Winner> = Vec::with_capacity(rows.len());
        for (row, place) in rows.into_iter().zip(1..) {
            let mut row = Columns(row);
            let points = row.get("score")?;
            // Those who have done as much are the same.
            let same = leaders.last().filter(|last| last.points == points);
            leaders.push(Winner {
                id: row.get("user_id")?,
                name: row.get_or("username", String::new())?,
                figure: row.get_or("look", String::new())?,
                rank: same.map_or(place, |last| last.rank),
                points,
            });
        }
        Ok(leaders)
    }

    fn choose_for_goal(
        &self,
        goal: i32,
        (user, option): (i32, i32),
        now: i64,
    ) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        let chosen = conn.exec_iter(
            "INSERT IGNORE INTO community_goal_votes (goal_id, user_id, option_id, voted_at) VALUES (?, ?, ?, ?)",
            (goal, user, option, now),
        )?;
        Ok(chosen.affected_rows() == 1)
    }

    fn goal_prizes(&self, user: i32, now: i64) -> Result<Vec<Won>, StoreError> {
        let mut conn = self.conn()?;
        let over: Vec<(i32, String, String, i32)> = conn.exec(
            "SELECT g.id, g.code, g.reward_user_limits, c.score FROM community_goals g \
             INNER JOIN community_goal_contributions c ON c.goal_id = g.id AND c.user_id = ? \
             WHERE g.enabled = 1 AND g.expires_at > 0 AND g.expires_at <= ? AND c.score > 0 \
             ORDER BY g.expires_at DESC LIMIT ?",
            (user, now, MOST_PRIZES),
        )?;
        let mut prizes = Vec::new();
        for (goal, code, limits, score) in over {
            if has_had(&mut conn, &code, user)? {
                continue;
            }
            let rank = rank_of(&mut conn, goal, score)?;
            let level = prize_for(rank, &numbers(&limits));
            if level == 0 {
                continue;
            }
            let row: Option<Row> = conn.exec_first(
                "SELECT reward_code, is_badge, localized_name, trophy_inscription FROM community_goal_prizes \
                 WHERE goal_id = ? AND prize_level = ?",
                (goal, level),
            )?;
            let Some(mut row) = row.map(Columns) else {
                continue;
            };
            let reward: String = row.get("reward_code")?;
            if reward.trim().is_empty() {
                continue;
            }
            prizes.push(Won {
                goal,
                code,
                rank,
                reward,
                is_badge: row.flag("is_badge")?,
                name: row.get("localized_name")?,
                inscription: row.get("trophy_inscription")?,
            });
        }
        Ok(prizes)
    }

    fn has_fetched(&self, name: &str, user: i32) -> Result<bool, StoreError> {
        has_had(&mut self.conn()?, name, user)
    }

    fn fetch_prize(
        &self,
        name: &str,
        user: i32,
        goods: &[Good],
        fauna: &Fauna,
        now: i64,
    ) -> Result<Option<Receipt>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let fetched = work.exec_iter(
            "INSERT IGNORE INTO community_goal_rewards_claimed (goal_code, user_id, claimed_at) VALUES (?, ?, ?)",
            (name, user, now),
        )?;
        let is_first = fetched.affected_rows() == 1;
        drop(fetched);
        let mut receipt = Receipt::default();
        if !is_first || !till::grant_within(&mut work, user, goods, fauna, (&mut receipt, now))? {
            work.rollback()?;
            return Ok(None);
        }
        work.commit()?;
        Ok(Some(receipt))
    }
}
