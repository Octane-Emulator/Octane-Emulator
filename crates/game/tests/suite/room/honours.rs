//! What everybody in a room sees of what somebody has achieved.

use polaris_game::room::Order;
use polaris_game::room::profile::Introduction;
use polaris_game::{Command, Emotion, Line, Rights, Voice};
use polaris_protocol::{Header, Packet, PacketWriter};

use polaris_runtime::Room as _;

use super::building::enter;
use super::games::room_with;

#[test]
fn everybody_is_told_of_somebodys_badges_before_their_points() {
    let (mut room, _) = room_with(vec![]);
    let (one, ear) = enter(&mut room, 1, Rights::None);
    let (_, other) = enter(&mut room, 2, Rights::None);
    ear.take();
    other.take();
    room.apply(Command::Honour(one, 50, None));
    let looks = other.take();
    assert_eq!(looks.len(), 1);
    assert!(looks[0].starts_with("0 looks like "), "{looks:?}");
    assert_eq!(ear.take(), looks);

    // Any packet will do for the badges.
    let mut wears = PacketWriter::new(Header::new(382));
    wears.write_i32(7);
    let wears = Packet::seal(wears).unwrap();
    room.apply(Command::Honour(one, 60, Some(wears)));
    assert_eq!(other.take(), ["7 is agreed", looks[0].as_str()]);
}

#[test]
fn what_somebody_says_about_themselves_is_seen_and_their_points_by_themselves_are_not() {
    let (mut room, _) = room_with(vec![]);
    let (one, _) = enter(&mut room, 1, Rights::None);
    let (_, other) = enter(&mut room, 2, Rights::None);
    other.take();
    let points = Introduction {
        achievement_score: Some(9),
        ..Introduction::default()
    };
    room.apply(Command::Introduce(one, Box::new(points)));
    assert_eq!(other.take(), Vec::<String>::new());
    let motto = Introduction {
        motto: Some("Hi".to_owned()),
        ..Introduction::default()
    };
    room.apply(Command::Introduce(one, Box::new(motto)));
    assert_eq!(other.take().len(), 1);
}

#[test]
fn what_somebody_is_made_to_say_is_heard() {
    let (mut room, _) = room_with(vec![]);
    let (one, _) = enter(&mut room, 1, Rights::None);
    let (_, other) = enter(&mut room, 2, Rights::None);
    other.take();
    let line = Line {
        voice: Voice::Talk,
        text: "Hello".to_owned(),
        emotion: Emotion::None,
        bubble: 3,
        colour: String::new(),
        stirs: None,
    };
    room.apply(Command::Order(one, Order::Dub(Box::new(line))));
    let heard = other.take();
    assert!(heard.iter().any(|told| told.contains("Hello")), "{heard:?}");
}
