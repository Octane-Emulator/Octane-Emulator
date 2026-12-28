//! A competition between rooms, over a connection.

use polaris_protocol::PacketReader;
use polaris_server::contest::Contest;

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World, number};

const STANDING: u16 = 1177;
const VOTING: u16 = 3506;
const IS_IN: u16 = 3841;
const PAGE: u16 = 3954;
const RESULTS: u16 = 2690;
const FOLLOW: u16 = 160;

fn contest(tables: &mut Tables) {
    rooms(tables);
    tables.contest.contest = Some(Contest {
        id: 9,
        code: "maze".to_owned(),
        needs: Vec::new(),
        votes: 2,
        entering: (0, i64::MAX),
        voting: (0, i64::MAX),
        made_after: 0,
    });
}

/// The two numbers behind the competition.
async fn told(client: &mut Client, header: u16) -> (i32, i32) {
    let packet = client.until(header).await;
    let mut body = PacketReader::new(&packet);
    assert_eq!(body.read_i32().unwrap(), 9);
    assert_eq!(body.read_string().unwrap(), "maze");
    (body.read_i32().unwrap(), body.read_i32().unwrap())
}

#[tokio::test]
async fn an_owner_enters_a_room_and_a_visitor_votes_for_it() {
    let world = World::with(contest).await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;
    owner.say(1334, |_| {}).await;
    assert_eq!(told(&mut owner, STANDING).await, (6, 0), "the rules");
    owner
        .say(2595, |body| {
            body.write_string("maze").unwrap();
            body.write_i32(3);
        })
        .await;
    assert_eq!(told(&mut owner, STANDING).await, (0, 0), "it is in");

    let mut visitor = world.log_in(2).await;
    visitor
        .say(865, |body| body.write_string("").unwrap())
        .await;
    assert_eq!(number(&visitor.until(FOLLOW).await), 1);
    visitor.go_to(1).await;
    visitor.say(1334, |_| {}).await;
    assert_eq!(told(&mut visitor, VOTING).await, (0, 2));
    visitor
        .say(143, |body| body.write_string("maze").unwrap())
        .await;
    assert_eq!(told(&mut visitor, VOTING).await, (3, 1));

    visitor
        .say(433, |body| {
            body.write_i32(9);
            body.write_i32(0);
        })
        .await;
    let listed = visitor.until(RESULTS).await;
    let mut body = PacketReader::new(&listed);
    assert_eq!(body.read_string().unwrap(), "competition");
    assert_eq!(body.read_string().unwrap(), "maze");
    visitor.until(PAGE).await;
}

#[tokio::test]
async fn without_a_competition_nobody_is_in_it() {
    let world = World::with(rooms).await;
    let mut one = world.log_in(1).await;
    one.say(2077, |body| body.write_string("maze").unwrap())
        .await;
    let told = one.until(IS_IN).await;
    assert!(!PacketReader::new(&told).read_bool().unwrap());
}
