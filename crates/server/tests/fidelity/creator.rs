//! What the menu of the creator tools is told of a room, held to the emulator.
//!
//! In `tests/golden/wired_menu.txt` the owner of a room and somebody else say who may do what with the boxes in it. After each
//! line both are told what holds then, which comes after a `<` with their number, `0` for the owner, byte by byte:
//!
//! - `room`: its number;
//! - `rights`: whether the other one has rights there from now on;
//! - `>`: who says so, whom they let set boxes and look into them, and by which clocks, whose name is written byte by
//!   byte. A client of old says nothing of those.
//!
//! At last there is what somebody is told who wants to do something with a variable that is not theirs (`error`), and staff when
//! wired is stopped in the room (`stopped`).

use polaris_protocol::{Packet, WriteError};
use polaris_server::room::Standing;
use polaris_server::wired::packet::{self, MenuError};
use polaris_server::wired::{Masks, place_of};

const GOLDEN: &str = include_str!("../golden/wired_menu.txt");

fn bytes(packet: Result<Packet, WriteError>) -> String {
    use std::fmt::Write;
    let packet = packet.unwrap();
    packet.frame().iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").unwrap();
        hex
    })
}

/// A text that is written byte by byte.
fn plain(hex: &str) -> String {
    let digits: Vec<u8> = hex.bytes().collect();
    let byte = |pair: &[u8]| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap();
    String::from_utf8(digits.chunks(2).map(byte).collect()).unwrap()
}

#[test]
fn everybody_is_told_the_same_of_who_may_do_what() {
    let (mut room, mut has_rights, mut compared) = (0, false, 0);
    let (mut masks, mut timezone) = (Masks::default(), String::new());
    for (index, line) in GOLDEN.lines().enumerate() {
        let words: Vec<&str> = line.split(' ').collect();
        let theirs = *words.last().unwrap();
        let ours = match words[..] {
            ["#", ..] => continue,
            ["room", id] => {
                room = id.parse().unwrap();
                continue;
            }
            ["rights", has] => {
                has_rights = has == "1";
                continue;
            }
            [">", who, modify, inspect, ref zone @ ..] => {
                if who == "0" {
                    let [inspect, modify] = [inspect, modify].map(|mask| mask.parse().unwrap());
                    masks = Masks { inspect, modify }.chosen();
                    if let [zone] = zone {
                        place_of(&plain(zone)).clone_into(&mut timezone);
                    }
                }
                continue;
            }
            ["<", who, _] => {
                let is_owner = who == "0";
                let standing = Standing {
                    has_rights,
                    ..Standing::default()
                };
                let access = masks.access(standing, is_owner);
                bytes(packet::rules(room, masks, access, is_owner, &timezone))
            }
            ["error", _] => bytes(packet::error(MenuError::NotYourVariable)),
            ["stopped", _] => {
                let text = "Room: b\nOwner: Prova";
                bytes(packet::stopped(room, "Troppo", text, "Vai"))
            }
            _ => panic!("what is this: {line}"),
        };
        assert_eq!(ours, theirs, "line {}", index + 1);
        compared += 1;
    }
    assert!(compared > 100, "only {compared} were");
}
