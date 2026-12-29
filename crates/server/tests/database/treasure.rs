//! Treasure hunts, held to what the emulator makes of them in the same database.

use std::collections::HashMap;

use polaris_game::room::profile::Gender;
use polaris_protocol::Packet;
use polaris_server::account::Account;
use polaris_server::pet::Fauna;
use polaris_server::sample;
use polaris_server::treasure::records::{Find, TreasureRecords as _};
use polaris_server::treasure::{GIVER, Map, packet};
use serde_json::Value;

use super::Fixture;

const PEOPLE: &str = "
    INSERT INTO users (id, username, password, account_created, ip_register, ip_current)
    VALUES (1, 'Zoë', '', 0, '', ''), (2, 'two', '', 0, '', '');
    INSERT INTO items_base (id, sprite_id, item_name, public_name, type)
    VALUES (5, 5, 'chair', 'Chair', 's');
";

fn hex(packet: &Packet) -> String {
    let bytes: Vec<String> = packet
        .frame()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    bytes.concat()
}

fn whole(click: &Value, name: &str) -> i32 {
    i32::try_from(click[name].as_i64().unwrap()).unwrap()
}

fn people() -> HashMap<i32, Account> {
    let looks = [(1, "Zoë", "hd-1", 'F'), (2, "two", "hd-2.ch-3", 'M')];
    let person = |(id, name, look, gender): (i32, &str, &str, char)| {
        let mut account = sample::account(id);
        name.clone_into(&mut account.name);
        look.clone_into(&mut account.figure);
        account.gender = if gender == 'F' {
            Gender::Female
        } else {
            Gender::Male
        };
        (id, account)
    };
    looks.into_iter().map(person).collect()
}

/// What everybody is told who is in, of one click.
fn answer(
    hotel: &Fixture,
    map: &mut Map,
    click: &Value,
    people: &HashMap<i32, Account>,
) -> Vec<String> {
    let (user, item) = (whole(click, "user"), whole(click, "item"));
    let Some((hunt, pieces)) = map.hunt_of(item) else {
        return Vec::new();
    };
    let to_them = |packet: &Packet| format!("{user}:{}", hex(packet));
    if !hunt.lets(whole(click, "score"), click["club"].as_bool().unwrap()) {
        return vec![to_them(&packet::too_low(&hunt).unwrap())];
    }
    let find = Find {
        hunt: hunt.id,
        item,
        pieces,
        present: hunt.present(user, |piece| piece == 5),
    };
    let now = whole(click, "now").into();
    // The emulator that was asked had nobody keep a badge.
    hotel.run("DELETE FROM users_badges;");
    let (trail, receipt) = hotel
        .store
        .find_treasure(&find, &Fauna::default(), now)
        .unwrap();
    let mut told = vec![to_them(&packet::trail(&hunt.code, trail, pieces).unwrap())];
    let Some(receipt) = receipt else { return told };
    told.extend(
        receipt
            .badges
            .iter()
            .map(|badge| format!("{user}:badge:{}:{GIVER}", badge.code)),
    );
    let paid = receipt.paid.iter();
    told.extend(paid.map(|(which, amount, _)| format!("{user}:points:{}:{amount}", which.get())));
    told.extend(receipt.furniture.iter().map(|_| format!("{user}:item")));
    if map.win(hunt.id) {
        let packet = packet::first_winner(&hunt.code, &people[&user]).unwrap();
        told.extend([1, 2].map(|user| format!("{user}:{}", hex(&packet))));
    }
    told
}

#[test]
fn treasure_is_found_as_the_emulator_has_it() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(PEOPLE);
    let golden = std::env::var("POLARIS_TREASURE_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/treasure.txt").to_owned()
    });
    let golden = std::fs::read_to_string(golden).unwrap();
    let people = people();
    let mut clicks = 0;
    for line in golden.lines() {
        let line: Value = serde_json::from_str(line).unwrap();
        hotel.run(line["sql"].as_str().unwrap());
        let mut map = Map::from(hotel.store.hunts().unwrap());
        for click in line["clicks"].as_array().unwrap() {
            let ours = answer(&hotel, &mut map, click, &people);
            assert_eq!(serde_json::json!(ours), click["said"], "{click}");
            clicks += 1;
        }
        let left: Vec<&str> = line["left"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row.as_str().unwrap())
            .collect();
        assert_eq!(
            hotel.ask("SELECT COALESCE(GROUP_CONCAT(CONCAT_WS(',', hunt_id, user_id, steps_completed, completed, completed_at) ORDER BY hunt_id, user_id SEPARATOR ' '), '') FROM treasure_hunt_progress"),
            left.join(" ")
        );
    }
    assert_eq!(clicks, 1200);
}
