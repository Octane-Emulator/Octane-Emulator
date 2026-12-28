//! Wallpaper, floors and what is outside the window.

use polaris_server::room::Surface;
use polaris_server::store::Store as _;

use super::fixture::Fixture;

#[test]
fn a_paper_is_put_up_and_used_up_or_neither() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO rooms (id, owner_id, owner_name, name, model) VALUES (5, 7, 'ada', 'one', 'model_a'), (6, 7, 'ada', 'two', 'model_a');
INSERT INTO items (id, user_id, item_id, extra_data) VALUES (700, 7, 90, '16.11'), (701, 7, 90, '3');\n",
    );
    let put = |surface, paper: &str, spent| hotel.store.put_paper(5, (surface, paper), spent);
    let papers = |room| {
        hotel.ask(&format!(
            "SELECT CONCAT_WS(' ', paper_wall, paper_floor, paper_landscape) FROM rooms WHERE id = {room}"
        ))
    };
    assert!(
        !put(Surface::Wall, "9", Some((700, 8))).unwrap(),
        "not theirs"
    );
    assert_eq!(papers(5), "0.0 0.0 0.0");
    assert!(put(Surface::Wall, "16.11", Some((700, 7))).unwrap());
    assert!(
        !put(Surface::Wall, "9", Some((700, 7))).unwrap(),
        "it is gone"
    );
    assert!(put(Surface::Floor, "2", None).unwrap());
    assert!(put(Surface::Landscape, "1.1", None).unwrap());
    assert_eq!(papers(5), "16.11 2 1.1");
    assert!(put(Surface::Wall, "0.0", None).unwrap());
    assert_eq!(papers(5), "0.0 2 1.1");
    assert_eq!(papers(6), "0.0 0.0 0.0");

    // Nothing is used up for a paper that the room cannot keep.
    let long = "1601.1";
    assert!(put(Surface::Wall, long, Some((701, 7))).is_err());
    assert_eq!(hotel.ask("SELECT CONCAT(COUNT(*)) FROM items"), "1");
}
