//! People who are new, held to the emulator's own classes.

use polaris_protocol::Packet;
use polaris_server::effect::packet::follow;
use polaris_server::newcomer::{
    LOBBIES, MailCare, Mistake, NewcomerCare, Starter, StarterGift, Tour, address, packet, pointer,
};
use polaris_server::reception::records::Template;

fn number(written: &str) -> i32 {
    written.parse().unwrap()
}

fn text(written: &str) -> String {
    let digits = written.strip_prefix('.').unwrap();
    let pairs = (0..digits.len()).step_by(2);
    let bytes = pairs.map(|at| u8::from_str_radix(&digits[at..at + 2], 16).unwrap());
    String::from_utf8(bytes.collect()).unwrap()
}

fn hex(packets: &[Packet]) -> String {
    let packets: Vec<String> = packets.iter().map(super::hex).collect();
    packets.join(";")
}

fn shown(gifts: &str) -> Vec<StarterGift> {
    let gifts = gifts.split(',').filter(|gift| *gift != "-").enumerate();
    gifts
        .map(|(at, gift)| {
            let what = match gift.split_at(1) {
                ("r", room) => Starter::Room(room.to_owned()),
                (_, piece) => Starter::Piece(piece.to_owned()),
            };
            StarterGift {
                what,
                picture: format!("img{at}"),
            }
        })
        .collect()
}

/// What somebody is told who does this on their tour.
fn act(tour: &mut Tour, act: &str, gifts: Option<&[StarterGift]>, is_new: bool) -> Vec<Packet> {
    let step = match act {
        "0" => {
            let step = tour.take_up();
            if step.is_none() {
                return Vec::new();
            }
            step
        }
        "3" => {
            *tour = Tour {
                step: tour.unfinished(),
                is_shown: false,
                ..*tour
            };
            return Vec::new();
        }
        "4" => {
            tour.end();
            tour.is_rewarded = true;
            return Vec::new();
        }
        _ => tour.go_on(),
    };
    if let Some((sight, step)) = step {
        return vec![follow(&pointer(sight, &format!("<nux.step.{step}>"))).unwrap()];
    }
    let gifts = gifts.filter(|gifts| !tour.is_rewarded && !gifts.is_empty());
    if let Some(gifts) = gifts {
        return vec![packet::gifts(gifts).unwrap()];
    }
    tour.is_rewarded = true;
    let lobbies = is_new.then(|| follow(LOBBIES).unwrap());
    lobbies.into_iter().collect()
}

fn toured(row: &[&str], line: &str) {
    let mut tour = Tour {
        is_over: row[1] == "1",
        step: number(row[2]),
        is_shown: false,
        is_rewarded: row[3] == "1",
    };
    let gifts = shown(row[5]);
    let gifts = (row[4] == "1").then_some(&gifts[..]);
    for (does, becomes) in row[7].split(',').zip(row[8].split(',')) {
        let told = hex(&act(&mut tour, does, gifts, row[6] == "1"));
        let flags =
            [tour.is_over, tour.is_rewarded, tour.is_shown].map(|is| if is { '1' } else { '0' });
        let flags: String = flags.iter().collect();
        let now = format!("{flags}:{}:{}:{told}", tour.step, tour.unfinished());
        assert_eq!(now, becomes, "{line}");
    }
}

fn mailed(row: &[&str], line: &str) {
    let (had, wanted) = (text(row[1]), text(row[4]));
    let told = if row[2] == "0" || (row[3] == "1" && !had.trim().is_empty()) {
        vec![packet::address(&had, true, false)]
    } else {
        match address(&wanted) {
            Ok(address) if address == "bo@x.nl" => vec![packet::address_said(Some(Mistake::Taken))],
            Ok(address) => vec![
                packet::address_said(None),
                packet::address(&address, false, true),
            ],
            Err(mistake) => vec![packet::address_said(Some(mistake))],
        }
    };
    let told: Vec<Packet> = told.into_iter().map(Result::unwrap).collect();
    assert_eq!(hex(&told), row[5], "{line}");
}

#[test]
#[ignore = "newcomers.txt is made, and is still to be put into tests/golden by hand"]
fn newcomers_are_helped_as_the_emulator_does() {
    let golden = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/newcomers.txt");
    let golden = std::env::var("POLARIS_NEWCOMERS_GOLDEN").unwrap_or_else(|_| golden.to_owned());
    let golden = std::fs::read_to_string(golden).unwrap();
    let mut held = 0;
    for line in golden.lines().filter(|line| !line.starts_with('#')) {
        let row: Vec<&str> = line.split('\t').collect();
        held += 1;
        match row[0] {
            "new" => {
                let care = NewcomerCare {
                    days: number(row[3]).into(),
                    gives_gifts: false,
                    asks_at_first: false,
                    mail: MailCare {
                        can_change: true,
                        needs_password: true,
                    },
                };
                let novelty =
                    care.novelty(number(row[1]).into(), number(row[2]).into(), row[4] == "1");
                assert_eq!(novelty, number(row[5]), "{line}");
            }
            "tour" => toured(&row, line),
            "mail" => mailed(&row, line),
            "level" => {
                let told = packet::novelty(number(row[1])).unwrap();
                assert_eq!(super::hex(&told), row[2]);
            }
            "open" => assert_eq!(super::hex(&packet::not_through().unwrap()), row[1]),
            "begin" => {
                let rooms: Vec<Template> = (0..number(row[1]))
                    .map(|at| Template {
                        id: at * 7,
                        title: format!("t{at}"),
                        description: format!("dé{at}"),
                        thumbnail: if at == 1 {
                            String::new()
                        } else {
                            format!("p{at}")
                        },
                    })
                    .collect();
                assert_eq!(super::hex(&packet::beginning(&rooms).unwrap()), row[2]);
            }
            other => panic!("nobody knows what {other} is"),
        }
    }
    assert!(held > 900, "{held}");
}
