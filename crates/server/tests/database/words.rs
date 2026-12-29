//! The words that are filtered, and what staff pick, in the database.

use polaris_server::chat::records::WordRecords as _;

use crate::fixture::Fixture;

#[test]
fn words_are_written_down_once_and_taken_away() {
    let Some(hotel) = Fixture::new() else { return };
    let banned =
        "SELECT GROUP_CONCAT(CONCAT_WS('|', room_id, word) ORDER BY word) FROM room_wordfilter";
    let masked =
        "SELECT GROUP_CONCAT(CONCAT_WS('|', user_id, word) ORDER BY word) FROM users_wordfilter";
    for word in ["cheese", "wine", "wine"] {
        hotel.store.ban_word(5, word, true).unwrap();
        hotel.store.mask_word(7, word, true).unwrap();
    }
    assert_eq!(hotel.ask(banned), "5|cheese,5|wine");
    assert_eq!(hotel.ask(masked), "7|cheese,7|wine");
    hotel.store.ban_word(5, "wine", false).unwrap();
    hotel.store.mask_word(7, "cheese", false).unwrap();
    assert_eq!(hotel.ask(banned), "5|cheese");
    assert_eq!(hotel.ask(masked), "7|wine");
}

#[test]
fn a_room_is_picked_and_no_longer() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run("INSERT INTO rooms (id, owner_id, owner_name, name) VALUES (5, 7, 'Ada', 'Five');");
    let picked = "SELECT is_staff_picked FROM rooms WHERE id = 5";
    hotel.store.pick_room(5, true).unwrap();
    assert_eq!(hotel.ask(picked), "1");
    hotel.store.pick_room(5, false).unwrap();
    assert_eq!(hotel.ask(picked), "0");
}
