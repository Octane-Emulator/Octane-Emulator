//! The rooms the livecam shows.

use polaris_server::livecam::records::LivecamRecords as _;

use super::Fixture;

#[test]
fn the_rooms_for_the_livecam_come_in_turn() {
    let Some(hotel) = Fixture::new() else { return };
    assert_eq!(hotel.store.filmed_rooms().unwrap(), [] as [i32; 0]);
    hotel.run(
        "INSERT INTO livecam_rooms (room_id, sort_order, enabled) \
         VALUES (5, 2, 1), (4, 2, 1), (9, 1, 1), (3, 0, 0), (0, 0, 1)",
    );
    assert_eq!(hotel.store.filmed_rooms().unwrap(), [9, 4, 5]);
}
