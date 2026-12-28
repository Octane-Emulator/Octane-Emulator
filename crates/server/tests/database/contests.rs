//! Competitions between rooms, in the database.

use std::fmt::Write as _;

use polaris_protocol::Packet;
use polaris_server::contest::{Answer, Asker, Question, answer, packet};

use super::Fixture;

const FOLLOW: &str = "0000000600a0";

fn hex(packet: &Packet) -> String {
    packet.frame().iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").unwrap();
        text
    })
}

fn text(field: &str) -> String {
    let digits = field.strip_prefix('.').unwrap().as_bytes();
    let byte = |pair: &[u8]| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap();
    String::from_utf8(digits.chunks(2).map(byte).collect()).unwrap()
}

fn go(room: i32) -> String {
    format!("{FOLLOW}{room:08x}")
}

fn question(row: &[&str]) -> Question {
    let (code, number) = (text(row[4]), row[5].parse().unwrap());
    match row[0] {
        "search" => Question::List {
            contest: number,
            page: code.parse().unwrap(),
        },
        "go" => Question::GoTo(code, number),
        "mine" => Question::GoToOwn,
        "any" => Question::GoToAny(code),
        "part" => Question::IsIn(code),
        "init" => Question::Look,
        "submit" => Question::Enter(code, number),
        "vote" => Question::Vote(code),
        other => panic!("{other} is no question"),
    }
}

#[test]
#[ignore = "contests.txt is made, and is still to be put into tests/golden by hand"]
fn the_competition_goes_as_the_emulator_has_it() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    let path = std::env::var("POLARIS_CONTESTS_GOLDEN")
        .unwrap_or_else(|_| "tests/golden/contests.txt".to_owned());
    let golden = std::fs::read_to_string(path).unwrap();
    hotel.run(
        "DELETE FROM items_base;\n\
         INSERT INTO items_base (id, item_name) VALUES (1, 'Chair'), (2, 'Lamp_red'), (3, 'sofa'), (4, 'rug');",
    );
    let mut seen = 0;
    for (number, line) in golden.lines().enumerate().skip(1) {
        let row: Vec<&str> = line.split('\t').collect();
        if row[0] == "hotel" {
            hotel.run(&text(row[1]));
            continue;
        }
        let in_row = |column: usize| row[column].parse::<i32>().unwrap();
        let asker = Asker {
            user: in_row(2),
            room: Some(in_row(3)).filter(|&room| room != 0),
            now: in_row(1).into(),
        };
        let mut page = String::new();
        let told = match answer(&hotel.store, asker, &question(&row)).unwrap() {
            Answer::Silence => String::new(),
            Answer::Rooms {
                contest,
                rooms,
                page: which,
                pages,
            } => {
                let rooms = rooms.iter().map(ToString::to_string);
                page = rooms.collect::<Vec<_>>().join(",");
                // The list itself is the navigator's, and the recording has it without its rooms.
                let list = row[6].split(';').next().unwrap();
                let which = packet::page(&contest, which, pages).unwrap();
                format!("{list};{}", hex(&which))
            }
            // Any other one that is in it would have done as well.
            Answer::Go(room) if row[0] == "any" => {
                let recorded = row[6].strip_prefix(FOLLOW).expect("a room to go to");
                let recorded = i32::from_str_radix(recorded, 16).unwrap();
                for room in [room, recorded] {
                    let entries = hotel.ask(&format!(
                        "SELECT CONCAT(COUNT(*), '') FROM room_competition_entries WHERE room_id = {room}"
                    ));
                    assert_eq!(entries, "1", "line {}: {room}", number + 1);
                    assert_ne!(Some(room), asker.room);
                }
                go(recorded)
            }
            Answer::Go(room) => go(room),
            Answer::MakeRoom => hex(&packet::make_room().unwrap()),
            Answer::IsIn(room) => hex(&packet::is_in(room).unwrap()),
            Answer::Standing(contest, standing) => {
                hex(&packet::standing(&contest, &standing).unwrap())
            }
            Answer::Voting(contest, left, has_voted) => {
                hex(&packet::voting(&contest, left, has_voted).unwrap())
            }
        };
        assert_eq!(
            (told.as_str(), page.as_str()),
            (row[6], row[7]),
            "line {}: {row:?}",
            number + 1
        );
        seen += 1;
    }
    assert_eq!(seen, 60 * 60);
}
