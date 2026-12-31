//! The lists that older clients ask the navigator for, over the database.

use std::fmt::Write as _;

use octane_protocol::{Header, Packet, PacketWriter};
use octane_server::navigator::older::{Around, Older, list, meant, owner_in};
use octane_server::navigator::{Directory, Seeker, is_same, packet};
use octane_server::session::{NavigatorRequest, Request};
use octane_server::store::Store as _;

use super::Fixture;

const NOW: i64 = 1_700_000_000;
const NAMES: [&str; 4] = ["Ada", "lab", "Bo-b", "ÉCOLE"];

fn hex(packet: &Packet) -> String {
    let frame = packet.frame().iter();
    let hex = frame.fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").unwrap();
        text
    });
    if hex.len() <= 300 || std::env::var("OCTANE_OLDER_WHOLE").is_ok() {
        return hex;
    }
    let digest = hex.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |digest, byte| {
        (digest ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("#{digest:016x}")
}

fn bytes(field: &str) -> Vec<u8> {
    let digits = field.strip_prefix('.').unwrap().as_bytes();
    let byte = |pair: &[u8]| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap();
    digits.chunks(2).map(byte).collect()
}

fn numbers(field: &str) -> Vec<i32> {
    let field = field.strip_prefix('.').unwrap().split(';');
    let field = field.filter(|number| !number.is_empty());
    field.map(|number| number.parse().unwrap()).collect()
}

fn pairs(field: &str) -> Vec<(i32, i32)> {
    let field = field.strip_prefix('.').unwrap().split(';');
    let pairs = field.filter_map(|pair| pair.split_once('='));
    pairs
        .map(|(one, other)| (one.parse().unwrap(), other.parse().unwrap()))
        .collect()
}

/// What the hotel's thread knows besides the database.
struct Desk {
    directory: Directory,
    seeker: Seeker,
    around: Around,
    people: Vec<i32>,
    sees_hidden: bool,
}

impl Desk {
    fn open(hotel: &Fixture, row: &[&str]) -> Self {
        hotel.run(&String::from_utf8(bytes(row[1])).unwrap());
        let friends = numbers(row[4]);
        let stays = pairs(row[3]).into_iter();
        let stays = stays.filter(|(friend, _)| friends.contains(friend));
        Self {
            directory: hotel.store.directory().unwrap(),
            seeker: Seeker {
                user: 1,
                now: NOW,
                crowds: pairs(row[2]).into_iter().collect(),
                ..Seeker::default()
            },
            around: Around {
                rooms: stays.map(|(_, room)| room).collect(),
                friends,
                owner: None,
            },
            people: numbers(row[5]),
            sees_hidden: row[6] == "1",
        }
    }

    fn ask(&mut self, hotel: &Fixture, request: NavigatorRequest) -> String {
        let fetch = |shelf| hotel.store.shelf(&shelf, &self.seeker);
        match request {
            NavigatorRequest::GoTo(text) => {
                meant(&text, fetch)
                    .unwrap()
                    .map_or_else(String::new, |room| {
                        let mut packet = PacketWriter::new(Header::new(160));
                        packet.write_i32(room);
                        hex(&Packet::seal(packet).unwrap())
                    })
            }
            NavigatorRequest::List(what) => {
                self.around.owner = None;
                if let Older::Named(text) = &what
                    && let Some(name) = owner_in(text)
                {
                    let mut people = NAMES.iter().zip(1..);
                    let owner = people.find(|(other, _)| is_same(other, name));
                    self.around.owner = owner
                        .map(|(_, id)| id)
                        .filter(|id| self.people.contains(id));
                }
                // The emulator hides rooms only from who looks for a name, and here they are hidden in every list.
                let sees_hidden = self.sees_hidden || !matches!(what, Older::Named(_));
                let around = (&self.around, sees_hidden);
                let listed = list(&what, around, &self.directory, fetch).unwrap();
                hex(&packet::listed(&listed, NOW).unwrap())
            }
            other => unreachable!("{other:?}"),
        }
    }
}

#[test]
fn older_clients_are_shown_what_the_emulator_shows() {
    let Some(hotel) = Fixture::new() else { return };
    let path = std::env::var("OCTANE_OLDER_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/older.txt").to_owned()
    });
    let golden = std::fs::read_to_string(path).unwrap();
    // The older structure takes small and capital letters in names of rooms for the same, so more is found there. The
    // answers were given over the newer one.
    hotel.run(
        "ALTER TABLE rooms MODIFY name varchar(60) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin \
         NOT NULL DEFAULT '';",
    );
    let mut desk = None;
    let mut held = 0;
    for (at, line) in golden.lines().enumerate().skip(1) {
        let row: Vec<&str> = line.split('\t').collect();
        if row[0] == "hotel" {
            desk = Some(Desk::open(&hotel, &row));
            continue;
        }
        let header = Header::new(row[1].parse().unwrap());
        let request = Request::read(header, &bytes(row[2])).unwrap();
        let Some(Request::Navigator(request)) = request else {
            panic!("line {at}: {request:?}");
        };
        let told = desk.as_mut().unwrap().ask(&hotel, request.clone());
        assert_eq!(format!(".{told}"), row[3], "line {at}: {request:?}");
        held += 1;
    }
    assert!(held > 1000, "{held} answers");
}
