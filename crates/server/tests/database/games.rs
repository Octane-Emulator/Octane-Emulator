//! What people have scored in games.

use polaris_game::furniture::highscore::{Mark, Marking};
use polaris_game::{ItemId, Results, Score};
use polaris_server::furniture::StoredItem;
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

/// User 961 has two boards, the first of them in room 5, and somebody else a chair and a chest.
const BOARDS: &str = "\
INSERT INTO users (id, username, password, mail, account_created, ip_register, ip_current, machine_id, credits) VALUES
    (961, 'Ada', '', '', 0, '', '', '', 0);
INSERT INTO items_base (id, item_name, public_name, interaction_type) VALUES
    (910, 'highscore_classic*1', '', 'wf_highscore'), (911, 'chair', '', 'default'),
    (912, 'highscore_classic*2', 'wf_highscore', 'default');
INSERT INTO items (id, user_id, item_id, room_id, extra_data) VALUES
    (970, 961, 910, 5, '1'), (971, 961, 912, 0, ''), (972, 962, 911, 5, '');
";

const BOARD: ItemId = ItemId::new(970);

fn mark(users: &[i32], score: i32, has_won: bool, at: i32) -> Mark {
    Mark {
        users: users.to_vec(),
        score,
        has_won,
        at,
    }
}

/// What is on something among some furniture.
fn on(id: i32, furniture: Vec<StoredItem>) -> Vec<Mark> {
    let mut furniture = furniture.into_iter();
    let board = furniture.find(|item| item.id == id).expect("it is there");
    board.scores.map_or_else(Vec::new, |marks| marks.all)
}

#[test]
fn what_is_on_a_board_changes_a_mark_at_a_time() {
    let Some(hotel) = Fixture::new() else { return };
    let store = &hotel.store;
    hotel.run(BOARDS);
    let on_it = || on(970, store.furniture_in(5).unwrap());
    let write = |marking: &Marking| store.mark_scores(BOARD, marking).unwrap();
    assert_eq!(on_it(), []);

    let (first, second) = (mark(&[961, 962], 5, false, 100), mark(&[961], 7, true, 200));
    for one in [&first, &second] {
        write(&Marking::Added(one.clone()));
    }
    assert_eq!(on_it(), [first, second.clone()]);
    let mut there = store.furniture_in(5).unwrap().into_iter();
    let names = there.find_map(|item| item.scores).unwrap().names;
    let names: Vec<_> = names.iter().map(|(id, name)| (*id, &**name)).collect();
    assert_eq!(names, [(961, "Ada")], "nobody knows the other");

    let raised = mark(&[961, 962], 8, true, 300);
    let raise = |from| Marking::Raised {
        users: vec![961, 962],
        from,
        to: raised.clone(),
    };
    write(&raise(5));
    assert_eq!(on_it(), [raised.clone(), second.clone()]);
    // What is not there to be raised is written down as if it were the first.
    write(&raise(5));
    assert_eq!(on_it(), [raised.clone(), second.clone(), raised.clone()]);

    // Each goes once, and one that is not there is no matter.
    let gone = vec![raised.clone(), mark(&[961], 7, false, 200)];
    write(&Marking::Dropped(gone));
    assert_eq!(on_it(), [second, raised]);
    write(&Marking::Wiped);
    assert_eq!(on_it(), []);
}

#[test]
fn a_team_that_is_too_large_is_not_written_down_as_somebody_else() {
    let Some(hotel) = Fixture::new() else { return };
    let store = &hotel.store;
    hotel.run(BOARDS);
    let crowd: Vec<i32> = (1_000_000..1_000_063).collect();
    let too_many = mark(&crowd, 5, true, 100);
    let fits = mark(&crowd[..62], 5, true, 100);
    for one in [&too_many, &fits] {
        store
            .mark_scores(BOARD, &Marking::Added(one.clone()))
            .unwrap();
    }
    let raised = Marking::Raised {
        users: crowd,
        from: 5,
        to: too_many,
    };
    store.mark_scores(BOARD, &raised).unwrap();
    assert_eq!(on(970, store.furniture_in(5).unwrap()), [fits]);
}

#[test]
fn what_is_on_a_board_goes_with_it_and_not_beyond_it() {
    let Some(hotel) = Fixture::new() else { return };
    let store = &hotel.store;
    hotel.run(BOARDS);
    let (one, other) = (mark(&[961], 5, true, 100), mark(&[961], 6, true, 200));
    for (board, mark) in [(970, &one), (971, &other), (972, &one)] {
        let added = Marking::Added(mark.clone());
        store.mark_scores(ItemId::new(board), &added).unwrap();
    }
    // It is one by its article, or by what that is called.
    assert_eq!(on(971, store.furniture_of(961).unwrap()), [other]);
    // What is no board has nothing on it.
    assert_eq!(on(972, store.furniture_in(5).unwrap()), []);
    hotel.run("UPDATE items SET room_id = 0 WHERE id = 970;\n");
    assert_eq!(on(970, store.furniture_of(961).unwrap()), [one]);

    // One is in a chest, and another is gone.
    hotel.run(
        "INSERT INTO wired_chest_items (id, chest_id, item_id, extra_data) VALUES (970, 50, 910, '1');
         DELETE FROM items WHERE id IN (970, 971);\n",
    );
    store.clear_lost_scores().unwrap();
    let left = "SELECT GROUP_CONCAT(DISTINCT item_id ORDER BY item_id) FROM items_highscore_data";
    assert_eq!(hotel.ask(left), "970,972");
}
