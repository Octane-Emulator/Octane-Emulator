//! Small things that have little to do with each other, in the database.

use std::fmt::Write as _;

use polaris_protocol::Packet;
use polaris_server::pet::Fauna;
use polaris_server::sundry::records::{Claim, SundryRecords as _};
use polaris_server::sundry::{Discord, Outcome, choose, packet};

use super::Fixture;

fn hex(packet: &Packet) -> String {
    let hex = packet.frame().iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").unwrap();
        text
    });
    if hex.len() <= 300 {
        return hex;
    }
    let digest = hex.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |digest, byte| {
        (digest ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("#{digest:016x}")
}

fn text(field: &str) -> String {
    let digits = field.strip_prefix('.').unwrap().as_bytes();
    let byte = |pair: &[u8]| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap();
    String::from_utf8(digits.chunks(2).map(byte).collect()).unwrap()
}

fn written(text: &str) -> String {
    text.bytes().fold(".".to_owned(), |mut hex, byte| {
        write!(hex, "{byte:02x}").unwrap();
        hex
    })
}

/// What came of it, with the columns of the recording after what was asked.
fn claimed(hotel: &Fixture, row: &[&str], fauna: &Fauna) -> Vec<String> {
    let number = |column: usize| row[column].parse::<i32>().unwrap();
    let user = number(1);
    let is_known = |item: i32| (1..=36).contains(&item);
    let claim = Claim {
        user,
        name: row[2].to_owned(),
        choice: Some(number(3)).filter(|&choice| choice != -1),
        now: number(4).into(),
    };
    // The emulator hands out a badge as often as it is claimed for, to whoever does not have it.
    hotel.run("DELETE FROM users_badges;");
    let (outcome, receipt) = hotel.store.claim(&claim, &is_known, fauna).unwrap();
    let item = receipt.furniture.first().map_or(0, |item| item.article);
    let pet = receipt.pets.first().map_or_else(String::new, |pet| {
        assert_eq!(pet.colour, "FFFFFF");
        format!(
            "{},{},{}",
            pet.species.number,
            pet.breed,
            written(&pet.name)
        )
    });
    let badge = receipt.badges.iter().map(|badge| badge.code.as_str());
    vec![
        item.to_string(),
        pet,
        written(&badge.collect::<String>()),
        hex(&packet::claimed(&claim.name, outcome).unwrap()),
        hex(&packet::has_claimed(&claim.name, outcome.is_over()).unwrap()),
    ]
}

#[test]
fn small_things_are_kept_as_the_emulator_keeps_them() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    let path = std::env::var("POLARIS_SUNDRY_GOLDEN")
        .unwrap_or_else(|_| "tests/golden/sundry.txt".to_owned());
    let golden = std::fs::read_to_string(path).unwrap();
    hotel.run(
        "INSERT INTO users (id, username, password, account_created, ip_register, ip_current, mail) \
         VALUES (1, 'user-1', '', 0, '', '', ''), (2, 'user-2', '', 0, '', '', '');\n\
         DELETE FROM pet_actions;\n\
         INSERT INTO pet_actions (pet_type, pet_name, offspring_type, happy_actions, tired_actions, random_actions) \
         VALUES (0, 'Dog', -1, '', '', ''), (12, 'Dragon', -1, '', '', ''), (37, 'Drake', -1, '', '', '');",
    );
    let fauna = polaris_server::store::Store::fauna(&hotel.store).unwrap();
    let mut seen = 0;
    for (number, line) in golden.lines().enumerate().skip(1) {
        let row: Vec<&str> = line.split('\t').collect();
        let number_in = |column: usize| row[column].parse::<i32>().unwrap();
        let (answer, there) = match row[0] {
            "looks" | "claims" | "rooms" => {
                hotel.run(&text(row[1]));
                continue;
            }
            "look" => {
                let looks = hotel.store.first_looks().unwrap();
                let looks = packet::looks(&choose(&looks, number_in(1))).unwrap();
                (vec![hex(&looks)], &row[2..])
            }
            "had" => {
                let had = hotel.store.has_claimed(number_in(1), row[2], 9).unwrap();
                let had = packet::has_claimed(row[2], had).unwrap();
                (vec![hex(&had)], &row[3..])
            }
            "claim" => (claimed(&hotel, &row, &fauna), &row[5..]),
            "room" => {
                let rooms = hotel.store.rooms_with(number_in(1)).unwrap();
                (vec![hex(&packet::rooms(&rooms).unwrap())], &row[2..])
            }
            _ => continue,
        };
        assert_eq!(answer, there, "line {}: {row:?}", number + 1);
        seen += 1;
    }
    assert_eq!(seen, 175 + 1200 + 48);
}

#[test]
fn what_discord_may_know_is_kept() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    assert_eq!(hotel.store.discord_of(7).unwrap(), Discord::default());
    for shows_user in [true, false] {
        let discord = Discord {
            version: 3,
            shows_user,
            lets_join: true,
            ..Discord::default()
        };
        hotel.store.keep_discord(7, &discord).unwrap();
        assert_eq!(hotel.store.discord_of(7).unwrap(), discord);
    }
}

#[test]
fn what_cannot_be_given_can_be_asked_for_again() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run("INSERT INTO special_items_free_claims (claim_id, item_id) VALUES ('box', 5);");
    let claim = Claim {
        user: 1,
        name: "box".to_owned(),
        choice: None,
        now: 9,
    };
    let fauna = Fauna::default();
    let ask = |is_known: bool| {
        let given = hotel.store.claim(&claim, &|_| is_known, &fauna).unwrap();
        (given.0, given.1.furniture.len())
    };
    assert_eq!(ask(false), (Outcome::Unavailable, 0));
    assert!(!hotel.store.has_claimed(1, "box", 9).unwrap());
    assert_eq!(ask(true), (Outcome::Claimed, 1));
    assert_eq!(ask(true), (Outcome::Had, 0));
    hotel.run("UPDATE items SET limited_data = '10:1', room_id = 4;");
    assert_eq!(hotel.store.much_in(1, 4).unwrap(), 1);
}

#[test]
fn what_is_free_is_so_from_and_until_a_time() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run("INSERT INTO special_items_free_claims (claim_id, item_id) VALUES ('box', 5);");
    if !hotel.has_column("special_items_free_claims", "starts_at") {
        return;
    }
    hotel.run("UPDATE special_items_free_claims SET starts_at = 10, ends_at = 20;");
    let fauna = Fauna::default();
    let ask = |now| {
        let claim = Claim {
            user: 1,
            name: "box".to_owned(),
            choice: None,
            now,
        };
        hotel.store.claim(&claim, &|_| true, &fauna).unwrap().0
    };
    let has = |now| hotel.store.has_claimed(1, "box", now).unwrap();
    assert_eq!((ask(9), ask(20)), (Outcome::NotNow, Outcome::NotNow));
    // Clients do not hold out what cannot be had.
    assert_eq!((has(9), has(10), has(20)), (true, false, true));
    assert_eq!(ask(10), Outcome::Claimed);
    assert_eq!((ask(19), ask(20)), (Outcome::Had, Outcome::Had));
}
