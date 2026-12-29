//! What people look like and say of themselves, over a connection.

use polaris_protocol::PacketReader;
use polaris_server::clothing::Cloth;
use polaris_server::looks::{Look, LooksCare};

use crate::people::*;
use crate::world::{Client, World};

const LOOKS: u16 = 3920;
const LOOKS_LIKE: u16 = 2429;
const WARDROBE: u16 = 3315;
const PROFILE_CHANGED: u16 = 876;

pub(crate) async fn wear(client: &mut Client, gender: &str, figure: &str) {
    client
        .say(2730, |body| {
            body.write_string(gender).unwrap();
            body.write_string(figure).unwrap();
        })
        .await;
}

pub(crate) async fn keep(client: &mut Client, slot: i32, figure: &str) {
    client
        .say(800, |body| {
            body.write_i32(slot);
            body.write_string(figure).unwrap();
            body.write_string("F").unwrap();
        })
        .await;
}

/// What somebody looks like, and what they say of themselves.
async fn seen(client: &mut Client) -> (String, String, String) {
    let told = client.until(LOOKS).await;
    let mut body = PacketReader::new(&told);
    body.read_i32().unwrap();
    let mut text = || body.read_string().unwrap().into_owned();
    (text(), text(), text())
}

async fn own(client: &mut Client) -> String {
    let told = client.until(LOOKS_LIKE).await;
    PacketReader::new(&told).read_string().unwrap().into_owned()
}

#[tokio::test]
async fn everybody_there_sees_what_somebody_makes_of_themselves() {
    let world = World::with(|tables| {
        rooms(tables);
        tables.clothing = vec![Cloth {
            id: 5,
            name: "hat".to_owned(),
            sets: vec![70, 71],
        }];
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    wear(&mut one, "F", "hd-3-1.ch-20").await;
    assert_eq!(own(&mut one).await, "hd-3-1.ch-20");
    let (figure, gender, before) = seen(&mut two).await;
    assert_eq!((figure.as_str(), gender.as_str()), ("hd-3-1.ch-20", "F"));

    one.say(2228, |body| body.write_string("  so it is ").unwrap())
        .await;
    one.until(PROFILE_CHANGED).await;
    let (_, _, motto) = seen(&mut two).await;
    assert_eq!(motto, "so it is");
    assert_ne!(motto, before);

    // What is sold they have to have, and what is no figure nobody wears.
    tokio::time::sleep(std::time::Duration::from_millis(520)).await;
    wear(&mut one, "F", "hd-3-1.ha-71").await;
    assert_eq!(own(&mut one).await, "hd-3-1.ch-20");
    tokio::time::sleep(std::time::Duration::from_millis(520)).await;
    wear(&mut one, "F", "anything").await;
    assert_eq!(own(&mut one).await, "hd-3-1.ch-20");
    let kept = world.change(|tables| tables.looks[&(1, 0)].figure.clone());
    assert_eq!(kept, "hd-3-1.ch-20");
}

#[tokio::test]
async fn looks_are_kept_in_a_wardrobe() {
    let world = World::with(rooms).await;
    let mut one = world.log_in(1).await;
    keep(&mut one, 3, "hd-3").await;
    one.say(2742, |body| body.write_i32(1)).await;
    let told = one.until(WARDROBE).await;
    assert_eq!(told[..12], [0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 3]);
    // Whoever is in no room sees their own motto change nevertheless.
    one.say(2228, |body| body.write_string("alone").unwrap())
        .await;
    assert_eq!(seen(&mut one).await.2, "alone");
}

#[tokio::test]
async fn keeping_looks_can_be_for_the_club() {
    let mut house = World::house();
    house.looks = LooksCare {
        checks_club: true,
        ..LooksCare::default()
    };
    let world = World::open(house, rooms).await;
    let mut one = world.log_in(1).await;
    keep(&mut one, 3, "hd-3").await;
    assert_eq!(one.until(WARDROBE).await, [0, 0, 0, 1, 0, 0, 0, 0]);
    let kept: Vec<Look> = world.change(|tables| tables.looks.values().cloned().collect());
    assert_eq!(kept, []);
}
