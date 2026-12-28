//! Watching videos together in a room, over a connection.

use std::time::Duration;

use polaris_protocol::PacketReader;

use crate::people::rooms;
use crate::world::{Client, World, number};

const SHOWING: u16 = 8001;
const WATCHERS: u16 = 8002;
const MAY_SHOW: u16 = 8003;

async fn show(client: &mut Client, video: &str) {
    client
        .say(8001, |body| {
            body.write_string(video).unwrap();
            body.write_i32(1);
            body.write_string("next").unwrap();
        })
        .await;
}

async fn told_video(client: &mut Client) -> (String, String) {
    let told = client.until(SHOWING).await;
    let mut body = PacketReader::new(&told);
    let video = body.read_string().unwrap().into_owned();
    (video, body.read_string().unwrap().into_owned())
}

#[tokio::test]
async fn an_owner_shows_a_video_and_it_goes_with_them() {
    let world = World::open(World::house(), rooms).await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;
    assert_eq!(number(&owner.until(MAY_SHOW).await), 0);
    let mut guest = world.log_in(2).await;
    guest.go_to(1).await;
    guest.until(MAY_SHOW).await;
    // Not a guest's to say, and nothing is shown before it may be.
    guest.say(8003, |body| body.write_i32(1)).await;
    show(&mut owner, "first").await;
    owner.say(8003, |body| body.write_i32(1)).await;
    assert_eq!(number(&guest.until(MAY_SHOW).await), 1);
    show(&mut guest, "theirs").await;
    tokio::time::sleep(Duration::from_millis(2050)).await;
    show(&mut owner, "second").await;
    let told = told_video(&mut guest).await;
    assert_eq!(told.0, "second");
    guest.say(8002, |body| body.write_i32(1)).await;
    assert_eq!(owner.until(WATCHERS).await, [0, 0, 0, 1, 0, 0, 0, 2]);

    let mut late = world.log_in(3).await;
    late.go_to(1).await;
    assert_eq!(number(&late.until(MAY_SHOW).await), 1);
    assert_eq!(told_video(&mut late).await, told);
    assert_eq!(late.until(WATCHERS).await, [0, 0, 0, 1, 0, 0, 0, 2]);

    guest.say(105, |_| {}).await;
    assert_eq!(late.until(WATCHERS).await, [0, 0, 0, 0]);
    drop(owner);
    assert_eq!(told_video(&mut late).await, (String::new(), String::new()));
    assert!(world.change(|tables| { tables.rooms[&1].shows_videos }));
}
