//! The scores of games in the hotel's own database.

use mysql::PooledConn;
use polaris_game::Results;
use polaris_persistence::Prepared;

use crate::store::StoreError;

const KEEP: &str = "INSERT INTO room_game_scores (room_id, game_start_timestamp, game_name, user_id, team_id, \
                    score, team_score) VALUES (?, ?, ?, ?, ?, ?, ?)";

/// Writes down what everybody has scored in a round.
///
/// # Errors
///
/// [`StoreError`] when the database does not take it.
pub fn keep(
    conn: &mut Prepared<PooledConn>,
    room: i32,
    results: &Results,
) -> Result<(), StoreError> {
    let scores = results.scores.iter().map(|score| {
        (
            room,
            results.began,
            results.game,
            score.user,
            score.team,
            score.score,
            score.team_score,
        )
    });
    Ok(conn.exec_batch(KEEP, scores)?)
}
