//! Which badges somebody wears once they have chosen, held to the emulator's own handler.

use polaris_protocol::Header;
use polaris_server::achievement::packet::worn;
use polaris_server::insignia::{Insignia, packet, wear};
use polaris_server::session::{InsigniaRequest, Request};

fn bytes(digits: &str) -> Vec<u8> {
    let pairs = (0..digits.len()).step_by(2);
    let pairs = pairs.map(|at| u8::from_str_radix(&digits[at..at + 2], 16).unwrap());
    pairs.collect()
}

fn badges(written: &str) -> Vec<Insignia> {
    let badges = written.split(';').filter(|badge| *badge != "-");
    let badges = badges.map(|badge| {
        let parts: Vec<&str> = badge.split(',').collect();
        Insignia {
            id: parts[0].parse().unwrap(),
            code: parts[1].to_owned(),
            slot: parts[2].parse().unwrap(),
            owners: parts[3].parse().unwrap(),
        }
    });
    badges.collect()
}

#[test]
#[ignore = "badges.txt is made, and is still to be put into tests/golden by hand"]
fn badges_are_worn_as_in_the_emulator() {
    let path = std::env::var("POLARIS_BADGES_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/badges.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let mut own = Vec::new();
    let mut compared = 0;
    for whole in golden.lines() {
        let line: Vec<&str> = whole.split('\t').collect();
        match line[..] {
            ["somebody", written] => {
                own = badges(written);
                continue;
            }
            ["all", sent] => assert_eq!(super::hex(&packet::all(&own).unwrap()), sent),
            ["one", id, code, owners, sent] => {
                let ours = packet::one(id.parse().unwrap(), code, owners.parse().unwrap());
                assert_eq!(super::hex(&ours.unwrap()), sent, "{whole}");
            }
            ["wear", asked, sent, is_new, now] => {
                let request = Request::read(Header::new(644), &bytes(asked));
                let ours = match request {
                    Ok(Some(Request::Insignia(InsigniaRequest::Wear(Some(choice))))) => {
                        let outcome = wear(&mut own, &choice);
                        let told = super::hex(&worn(7, &outcome.worn).unwrap());
                        (told, outcome.is_new)
                    }
                    _ => ("-".to_owned(), false),
                };
                assert_eq!(ours, (sent.to_owned(), is_new == "1"), "{whole}");
                let slots: Vec<String> = own.iter().map(|badge| badge.slot.to_string()).collect();
                assert_eq!(slots.join(","), now, "{whole}");
            }
            _ => continue,
        }
        compared += 1;
    }
    assert_eq!(compared, 1_270);
}
