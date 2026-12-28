//! What people have scored in games.

use polaris_game::{Results, Score};
use polaris_server::store::Store as _;

use super::Fixture;

#[test]
fn everybody_who_was_in_a_team_has_a_row_for_the_round() {
    let Some(hotel) = Fixture::new() else { return };
    let score = |user, team, score, team_score| Score {
        user,
        team,
        score,
        team_score,
    };
    let round = Results {
        game: "polaris.hotel.games.battlebanzai.BattleBanzaiGame",
        began: 1_700_000_000,
        scores: vec![score(61, 1, 12, 3), score(62, 4, 0, 0)],
    };
    hotel.store.keep_scores(5, &round).unwrap();
    assert_eq!(
        hotel.ask(
            "SELECT GROUP_CONCAT(CONCAT_WS(' ', game_start_timestamp, game_name, user_id, team_id, score, team_score)
                                 ORDER BY user_id SEPARATOR '; ')
             FROM room_game_scores WHERE room_id = 5"
        ),
        "1700000000 polaris.hotel.games.battlebanzai.BattleBanzaiGame 61 1 12 3; \
         1700000000 polaris.hotel.games.battlebanzai.BattleBanzaiGame 62 4 0 0"
    );
}
