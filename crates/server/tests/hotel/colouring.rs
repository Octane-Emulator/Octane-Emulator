//! Giving furniture in a room another colour.

use std::sync::Arc;

use polaris_game::furniture::Kind;
use polaris_protocol::PacketReader;
use polaris_server::sample;

use crate::memory::Tables;
use crate::world::World;

const RECOLOURED: u16 = 181;

#[tokio::test]
async fn a_colour_is_told_and_kept_with_the_state() {
    let world = World::with(|tables| {
        let mut room = sample::room(1);
        room.owner_id = 1;
        tables.rooms.insert(1, room);
        let mut article = sample::article(1);
        let definition = Arc::make_mut(&mut article.definition);
        definition.kind = Kind::named("recolorable");
        definition.service.colours = vec![[1, 2, 255]];
        tables.catalogue = vec![article];
        let mut item = sample::stored(5, 1);
        (item.place.room, item.place.x, item.place.y) = (1, 2, 1);
        "2|9,8,7".clone_into(&mut item.state);
        tables.furniture.insert(5, item);
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    one.say(2852, |body| {
        for number in [5, 0, 1, 2, 255] {
            body.write_i32(number);
        }
    })
    .await;
    let body = one.until(RECOLOURED).await;
    let mut body = PacketReader::new(&body);
    let ids = [(); 3].map(|()| body.read_i32().unwrap());
    let colour = [(); 3].map(|()| body.read_i16().unwrap());
    assert_eq!((ids, colour), ([1, 1, 5], [1, 2, 255]));
    assert_eq!(body.remaining(), 0);
    let state = |tables: &Tables| tables.furniture[&5].state.clone();
    world.keeps(state, "2|1,2,255".to_owned()).await;
}
