//! People who talk, and rooms for them to talk in.

use std::time::{SystemTime, UNIX_EPOCH};

use polaris_protocol::PacketReader;
use polaris_server::account::{Account, Grant};
use polaris_server::{House, sample};

use crate::memory::Tables;
use crate::world::{Client, World};

pub(crate) const SHOUT: u16 = 1036;
pub(crate) const TALK: u16 = 1446;
pub(crate) const WHISPER: u16 = 2704;

/// The bubble the hotel tells somebody something in.
pub(crate) const NOTICE: i32 = 1;

/// Room 1 belongs to user 1, and room 2 to nobody who is here. Both take three lines in a row.
pub(crate) fn rooms(tables: &mut Tables) {
    for (id, owner) in [(1, 1), (2, 9)] {
        let mut room = sample::room(id);
        room.owner_id = owner;
        room.chat.distance = 50;
        tables.rooms.insert(id, room);
    }
}

/// A user with something about them.
pub(crate) fn with(tables: &mut Tables, user: i32, change: impl FnOnce(&mut Account)) {
    let ticket = format!("a-ticket-for-{user}");
    let account = tables.tickets.entry(ticket);
    change(account.or_insert_with(|| sample::account(user)));
}

pub(crate) fn grant(account: &mut Account, permission: &str) {
    account
        .rank
        .permissions
        .insert(permission.to_owned(), Grant::Held);
}

/// A hotel that writes down what is said, and filters it.
pub(crate) fn careful() -> House {
    let mut house = House {
        releases: "TEST".to_owned(),
        ..House::default()
    };
    house.chat.keeps_log = true;
    house.chat.filters_rooms = true;
    house.chat.mute_for_reported = 600;
    house
}

pub(crate) fn now() -> i64 {
    let since_1970 = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    since_1970.as_secs().try_into().unwrap()
}

pub(crate) async fn say(client: &mut Client, how: u16, text: &str, bubble: i32) {
    client.breathe().await;
    client
        .say(how, |body| {
            body.write_string(text).unwrap();
            body.write_i32(bubble);
            body.write_string("").unwrap();
        })
        .await;
}

pub(crate) async fn talk(client: &mut Client, text: &str) {
    say(client, 1314, text, 0).await;
}

pub(crate) async fn whisper(client: &mut Client, text: &str) {
    say(client, 1543, text, 0).await;
}

/// The next line somebody hears that is said this way: its words, and the bubble.
pub(crate) async fn line(client: &mut Client, how: u16) -> (String, i32) {
    let line = client.until(how).await;
    let mut body = PacketReader::new(&line);
    body.read_i32().unwrap();
    let text = body.read_string().unwrap().into_owned();
    body.read_i32().unwrap();
    (text, body.read_i32().unwrap())
}

pub(crate) async fn heard(client: &mut Client) -> String {
    line(client, TALK).await.0
}

/// Everything the hotel tells somebody in their ear, up to one that has this in it.
pub(crate) async fn told(client: &mut Client, what: &str) {
    let (text, bubble) = line(client, WHISPER).await;
    assert_eq!((text.as_str(), bubble), (what, NOTICE));
}

/// The first text in the next packet of this kind.
pub(crate) async fn text(client: &mut Client, header: u16) -> String {
    let body = client.until(header).await;
    PacketReader::new(&body).read_string().unwrap().into_owned()
}

/// Users 1 and 2 in room 1.
pub(crate) async fn together(world: &World) -> [Client; 2] {
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    [one, two]
}
