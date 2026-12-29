//! A floor plan that somebody has drawn, in the database.

use polaris_game::Redrawing;
use polaris_server::room::redrawing::PlanRecords as _;
use polaris_server::store::Store as _;

use crate::fixture::Fixture;

#[test]
fn a_room_has_the_plan_that_was_drawn_last() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run("INSERT INTO rooms (id, owner_id, owner_name, name) VALUES (5, 7, 'Ada', 'Five'), (6, 7, 'Ada', 'Six');");
    let mut plan = Redrawing {
        map: "000\r0x0".to_owned(),
        door: (1, 0),
        direction: 4,
        walls: -2,
        floor: 1,
        height: 15,
        takes_out: false,
    };
    hotel.store.redraw(5, &plan).unwrap();
    let look = "SELECT CONCAT_WS('|', m.name, REPLACE(heightmap, '\\r', '/'), door_x, door_y, door_dir, \
         override_model, thickness_wall, thickness_floor, wall_height) \
         FROM rooms r JOIN room_models_custom m ON m.id = r.id";
    assert_eq!(hotel.ask(look), "custom_5|000/0x0|1|0|4|1|-2|1|15");
    (plan.map, plan.height) = ("00".to_owned(), -1);
    hotel.store.redraw(5, &plan).unwrap();
    assert_eq!(hotel.ask(look), "custom_5|00|1|0|4|1|-2|1|-1");

    let (room, _) = hotel.store.room(5, 7, 0).unwrap().unwrap();
    assert_eq!(room.model.squares, "00");
    assert_eq!((room.model.door_x, room.wall_height), (1, -1));
}
