//! What builders have on loan, held to what the emulator makes of it.

use polaris_protocol::Packet;
use polaris_server::lending::packet::{self, Aim, Standing};
use polaris_server::lending::{Allotment, Front, Turn};
use polaris_server::room::Access;

fn hex(packet: &Packet) -> String {
    use std::fmt::Write as _;
    packet.frame().iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").unwrap();
        text
    })
}

fn access(name: &str) -> Access {
    match name {
        "OPEN" => Access::Open,
        "LOCKED" => Access::Doorbell,
        "PASSWORD" => Access::Password,
        "FRIENDS_ONLY" => Access::Friends,
        "INVISIBLE" => Access::Invisible,
        _ => panic!("nothing is known of {name}"),
    }
}

#[test]
#[ignore = "lending.txt is made, and is still to be put into tests/golden by hand"]
fn builders_are_told_what_the_emulator_tells_them() {
    let path = std::env::var("POLARIS_LENDING_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/lending.txt").into()
    });
    let golden = std::fs::read_to_string(path).unwrap();
    let number = |text: &str| -> i32 { text.parse().unwrap() };
    let mut count = 0;
    for line in golden.lines() {
        let row: Vec<&str> = line.split('\t').collect();
        match row[..] {
            ["most", is_member, longest, bonus, most] => {
                let allotment = Allotment {
                    longest: number(longest),
                    bonus: number(bonus),
                };
                assert_eq!(allotment.most(is_member == "1"), number(most), "{line}");
            }
            ["days", days, most] => {
                assert_eq!(Allotment::for_days(number(days)).longest, number(most));
            }
            ["placed", count, bytes] => {
                assert_eq!(hex(&packet::placed(number(count)).unwrap()), bytes);
            }
            ["standing", left, most, is_watched, may_place, bytes] => {
                let standing = Standing {
                    left: left.parse().unwrap(),
                    most: number(most),
                    is_watched: is_watched == "1",
                    may_place: may_place == "1",
                };
                assert_eq!(hex(&packet::standing(standing).unwrap()), bytes, "{line}");
            }
            ["floor", page, offer, details, x, y, rotation, bytes] => {
                let aim = Aim::Floor(number(x), number(y), number(rotation));
                let asked = packet::warning((number(page), number(offer)), details, &aim);
                assert_eq!(hex(&asked.unwrap()), bytes, "{line}");
            }
            ["wall", page, offer, details, place, bytes] => {
                let aim = Aim::Wall(place.to_owned());
                let asked = packet::warning((number(page), number(offer)), details, &aim);
                assert_eq!(hex(&asked.unwrap()), bytes, "{line}");
            }
            ["alert", text, bytes] => assert_eq!(hex(&packet::alert(text).unwrap()), bytes),
            ["front", is, before, hidden, locks, now, kept, stays, turned] => {
                let front = Front {
                    access: access(is),
                    before: access(before),
                    is_hidden: hidden == "1",
                };
                let expected = Front {
                    access: access(now),
                    before: access(kept),
                    is_hidden: stays == "1",
                };
                let turn = match (turned, locks) {
                    ("0", _) => Turn::None,
                    (_, "1") => Turn::Hidden,
                    _ => Turn::Shown,
                };
                assert_eq!(
                    front.turned(locks == "1", false),
                    (expected, turn),
                    "{line}"
                );
            }
            _ => panic!("nothing is known of {line}"),
        }
        count += 1;
    }
    assert!(count > 300, "only {count} of them");
}
