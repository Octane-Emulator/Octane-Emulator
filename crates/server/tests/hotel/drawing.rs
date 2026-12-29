//! Drawing a floor plan of its own for a room, over a connection.

use std::time::Duration;

use polaris_server::sample;
use polaris_server::store::StoreError;

use crate::memory::{Memory, Tables};
use crate::people::*;
use crate::world::{Client, World, number};

const FORWARD: u16 = 160;
const NOTICE: u16 = 1992;
const DOOR: u16 = 1664;
const SQUARES: u16 = 3990;
const FLOOR_THICKNESS: u16 = 3786;

impl polaris_server::room::redrawing::PlanRecords for Memory {
    fn redraw(&self, room: i32, plan: &polaris_game::Redrawing) -> Result<(), StoreError> {
        if let Some(room) = self.tables()?.rooms.get_mut(&room) {
            room.model.squares.clone_from(&plan.map);
            (room.model.door_x, room.model.door_y) = plan.door;
            room.model.door_direction = plan.direction;
            (room.wall_thickness, room.floor_thickness) = (plan.walls, plan.floor);
            room.wall_height = plan.height;
        }
        Ok(())
    }
}

/// Room 1 belongs to user 1 and has a chair of theirs in it, 5. Everybody may draw plans.
fn site(tables: &mut Tables) {
    rooms(tables);
    tables.catalogue = vec![sample::article(1)];
    let mut chair = sample::stored(5, 1);
    (chair.place.room, chair.place.x, chair.place.y) = (1, 1, 2);
    tables.furniture.insert(5, chair);
    for user in [1, 2] {
        with(tables, user, |account| {
            grant(account, "acc_floorplan_editor");
        });
    }
}

async fn save(client: &mut Client, map: &str, takes_out: bool) {
    // As soon as that a client is not listened to again.
    tokio::time::sleep(Duration::from_millis(550)).await;
    client
        .say(875, |body| {
            body.write_string(map).unwrap();
            for number in [0, 0, 2, -1, 1, 4] {
                body.write_i32(number);
            }
            body.write_bool(takes_out);
        })
        .await;
}

async fn refusal(client: &mut Client) -> String {
    String::from_utf8_lossy(&client.until(NOTICE).await).into_owned()
}

#[tokio::test]
async fn a_room_gets_a_plan_of_its_own_and_everybody_comes_back() {
    let world = World::with(site).await;
    let [mut one, mut two] = together(&world).await;
    one.say(3559, |_| {}).await;
    one.until(DOOR).await;
    one.until(FLOOR_THICKNESS).await;
    one.say(1687, |_| {}).await;
    let squares = one.until(SQUARES).await;
    assert_eq!(squares, [0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 2]);

    // It is not theirs.
    save(&mut two, "000\r000\r010", true).await;
    refusal(&mut two).await;
    save(&mut one, "000\r00", true).await;
    let why = refusal(&mut one).await;
    assert!(why.contains("invalid.floor.plan"), "{why}");
    for map in ["000\r000\r0x0", "000\r000\r010"] {
        save(&mut one, map, false).await;
        let why = refusal(&mut one).await;
        assert!(why.contains("change_blocked_by_room_item} (1, 2)"), "{why}");
    }
    save(&mut one, "x00\r000", true).await;
    let why = refusal(&mut one).await;
    assert!(why.contains("entry_not_on_tile"), "{why}");

    save(&mut one, "000\r000\r010", true).await;
    for client in [&mut one, &mut two] {
        assert_eq!(number(&client.until(FORWARD).await), 1);
        client.go_to(1).await;
    }
    world.stored(5, 0).await;
    world.change(|tables| {
        let room = &tables.rooms[&1];
        assert_eq!(room.model.squares, "000\r000\r010");
        let sizes = (room.wall_thickness, room.floor_thickness, room.wall_height);
        assert_eq!(sizes, (-1, 1, 4));
    });
    save(&mut one, "000", true).await;
    let why = refusal(&mut one).await;
    assert!(why.contains("Please wait a few seconds"), "{why}");
}

#[tokio::test]
async fn whoever_may_not_draw_is_told() {
    let world = World::with(rooms).await;
    let [mut one, _two] = together(&world).await;
    save(&mut one, "000", true).await;
    one.until(3801).await;
}
