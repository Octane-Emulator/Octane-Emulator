//! Talents in the database.

use mysql::{Row, TxOpts};
use octane_persistence::{PooledConn, Prepared};

use super::{Climb, Rewards, StoredLevel, Track};
use crate::club::table::{join_within, membership};
use crate::furniture::table::one;
use crate::shop::till::{award, id_of};
use crate::store::{Columns, StoreError};
use crate::wired::api::boxes;

type Conn = Prepared<PooledConn>;

/// All levels of all tracks, lowest first.
pub(crate) fn all(conn: &mut Conn) -> Result<Vec<StoredLevel>, StoreError> {
    let rows: Vec<Row> = conn.exec(
        "SELECT type, level, achievement_ids, achievement_levels, reward_furni, reward_perks, \
             reward_badges, reward_hc_days \
         FROM achievements_talents ORDER BY level, id",
        (),
    )?;
    let level = |row| {
        let mut row = Columns(row);
        Ok(StoredLevel {
            track: row.get("type")?,
            level: row.get("level")?,
            achievements: row.get("achievement_ids")?,
            levels: row.get("achievement_levels")?,
            furniture: row.get("reward_furni")?,
            perks: row.get("reward_perks")?,
            badges: row.get("reward_badges")?,
            club_days: row.get("reward_hc_days")?,
        })
    };
    rows.into_iter().map(level).collect()
}

/// Puts somebody at a level and gives them all there is for it, or nothing of it. `None` when they are not at the level
/// that was thought.
pub(crate) fn climb(conn: &mut Conn, climb: &Climb) -> Result<Option<Rewards>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let rise = match climb.track {
        Track::Citizenship => {
            "UPDATE users_settings SET talent_track_citizenship_level = ?, \
                 perk_trade = IF(?, '1', perk_trade) \
             WHERE user_id = ? AND talent_track_citizenship_level = ?"
        }
        Track::Helper => {
            "UPDATE users_settings SET talent_track_helpers_level = ?, \
                 perk_trade = IF(?, '1', perk_trade) \
             WHERE user_id = ? AND talent_track_helpers_level = ?"
        }
    };
    let user = climb.user;
    let changed = work
        .exec_iter(rise, (climb.to, climb.lets_trade, user, climb.from))?
        .affected_rows();
    if changed != 1 {
        work.rollback()?;
        return Ok(None);
    }
    let mut is_new_member = None;
    if let Some(joining) = &climb.joining {
        let Some((is_new, _)) = join_within(&mut work, joining)? else {
            work.rollback()?;
            return Ok(None);
        };
        is_new_member = Some((joining.club, is_new));
    }
    let mut rewards = Rewards::default();
    for article in &climb.furniture {
        if !boxes::may_have(&mut work, user, *article)? {
            continue;
        }
        let id = id_of(&work.exec_iter(
            "INSERT INTO items (user_id, item_id, extra_data, limited_data) VALUES (?, ?, '', '0:0')",
            (user, article),
        )?);
        rewards.furniture.extend(one(&mut work, id)?);
    }
    for code in climb.badges.iter().filter(|code| !code.trim().is_empty()) {
        rewards.badges.extend(award(&mut work, user, code)?);
    }
    if let Some((club, is_new)) = is_new_member {
        rewards.club = Some((membership(&mut work, user, club)?, is_new));
    }
    work.commit()?;
    Ok(Some(rewards))
}
