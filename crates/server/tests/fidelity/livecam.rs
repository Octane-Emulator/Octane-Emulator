//! What those who watch the livecam get of what is said, held to what the emulator makes of it.

use polaris_game::{gibberish, seen_from_outside};
use polaris_protocol::{Header, Packet, PacketWriter};
use polaris_server::livecam::packet::{OnAir, on_air};

fn bytes(hex: &str) -> Vec<u8> {
    let digits = hex.as_bytes().chunks(2);
    let byte = |two: &[u8]| u8::from_str_radix(std::str::from_utf8(two).unwrap(), 16).unwrap();
    digits.map(byte).collect()
}

fn text(hex: &str) -> String {
    String::from_utf8(bytes(hex)).unwrap()
}

/// A packet of which this is all, its length and its header included.
fn packet(hex: &str) -> Packet {
    let frame = bytes(hex);
    let header = Header::new(u16::from_be_bytes([frame[4], frame[5]]));
    let mut packet = PacketWriter::new(header);
    packet.write_raw(&frame[6..]);
    Packet::seal(packet).unwrap()
}

#[test]
#[ignore = "livecam.txt is made, and is still to be put into tests/golden by hand"]
fn nobody_outside_can_read_what_is_said() {
    let path = std::env::var("POLARIS_LIVECAM_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/livecam.txt").into()
    });
    let golden = std::fs::read_to_string(path).unwrap();
    let mut compared = 0;
    for whole in golden.lines() {
        let line: Vec<&str> = whole.split(' ').collect();
        match line[..] {
            ["words", said, right] => {
                assert_eq!(gibberish(&text(said)).replace(' ', "_"), right, "{whole}");
            }
            ["said", said, right] => {
                let said = packet(said);
                let ours = seen_from_outside(&said);
                let ours = ours.map_or("-".to_owned(), |ours| super::hex(&ours));
                assert_eq!(ours, right);
            }
            ["on", room, name, left, turn, people, right] => {
                let what = OnAir {
                    room: room.parse().unwrap(),
                    name: text(name.trim_end_matches('.')),
                    owner: "Zoë".to_owned(),
                    left: left.parse().unwrap(),
                    turn: turn.parse().unwrap(),
                    people: people.parse().unwrap(),
                };
                assert_eq!(super::hex(&on_air(&what).unwrap()), right);
            }
            _ => panic!("what is this: {whole}"),
        }
        compared += 1;
    }
    assert_eq!(compared, 1850);
}
