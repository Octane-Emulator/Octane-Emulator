//! What is kept of guides, in the database.

use polaris_server::guide::Past;
use polaris_server::guide::records::GuideRecords;

use super::Fixture;

#[test]
fn a_session_is_written_down_once_it_is_over() {
    let Some(hotel) = Fixture::new() else { return };
    let past = Past {
        guide: 3,
        newcomer: 4,
        text: "é".repeat(300),
        recommends: None,
        since: 100,
        until: 160,
        messages: 7,
    };
    for recommends in [None, Some(true), Some(false)] {
        let past = Past {
            recommends,
            ..past.clone()
        };
        hotel.store.remember_guiding(&past).unwrap();
    }
    let kept = "SELECT CONCAT_WS(',', helper_id, noob_id, CHAR_LENGTH(help_request), started_at, ended_at, messages, \
                GROUP_CONCAT(recommended ORDER BY id SEPARATOR ' ')) FROM guide_tours";
    assert_eq!(hotel.ask(kept), "3,4,255,100,160,7,unknown yes no");
}
