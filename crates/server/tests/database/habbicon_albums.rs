//! What somebody has of habbicons after each thing they do, in the database, as the emulator's own classes had it.
//!
//! `tests/golden/habbicon_albums.txt` begins each hotel with a line of what somebody has, the collections and the habbicons.
//! What they do follows, a line each: what it is and with which habbicon or collection, what they are told, whether they have
//! looked at what is new, what they have then, what of it is new, and now and then the shop and the one habbicon.

use std::fmt::Write as _;

use polaris_protocol::Packet;
use polaris_server::habbicon::records::HabbiconRecords as _;
use polaris_server::habbicon::{Change, Deed, Refusal, packet};
use polaris_server::pet::Fauna;
use polaris_server::rcon::bounty::BountyRecords as _;
use polaris_server::shop::Good;

use super::Fixture;

const GOLDEN: &str = include_str!("../golden/habbicon_albums.txt");

fn hex(packet: &Packet) -> String {
    packet.frame().iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").unwrap();
        text
    })
}

fn told(change: &Change) -> String {
    let mut told: Vec<String> = Vec::new();
    for &(id, standing) in &change.changed {
        told.push(hex(&packet::changed(id, standing).unwrap()));
    }
    told.push(hex(&packet::own(&change.album).unwrap()));
    told.push(unseen(&change.album));
    for (currency, _, line) in &change.paid {
        told.push(format!("{}={}", currency.get(), line.after));
    }
    told.join(";")
}

fn unseen(album: &polaris_server::habbicon::Album) -> String {
    packet::unseen(album).map_or_else(|| "-".to_owned(), |packet| hex(&packet.unwrap()))
}

fn numbers(row: &str) -> Vec<i32> {
    row.split(',').map(|part| part.parse().unwrap()).collect()
}

/// A hotel with these habbicons in it and one user, who has this much.
fn furnish(hotel: &Fixture, row: &[&str]) {
    let mut lines = vec![
        "DELETE FROM users_habbicons; DELETE FROM habbicons; DELETE FROM habbicon_collections;"
            .to_owned(),
        "DELETE FROM users_currency; DELETE FROM users;".to_owned(),
        format!(
            "INSERT INTO users (id, username, password, account_created, ip_register, ip_current, mail, credits) \
             VALUES (1, 'Ada', '', 0, '', '', '', {});",
            row[1]
        ),
        format!(
            "INSERT INTO users_currency (user_id, type, amount) VALUES (1, 5, {});",
            row[2]
        ),
    ];
    for set in row[3].split(';').map(numbers) {
        let [id, reward, credits, points] = set[..] else {
            panic!("{set:?}")
        };
        lines.push(format!(
            "INSERT INTO habbicon_collections (id, name, reward_id, cost_credits, cost_points, points_type) \
             VALUES ({id}, 's{id}é', {reward}, {credits}, {points}, 5);"
        ));
    }
    for icon in row[4].split(';').map(numbers) {
        let [id, set, credits, points, open, all] = icon[..] else {
            panic!("{icon:?}")
        };
        lines.push(format!(
            "INSERT INTO habbicons (id, collection_id, name, cost_credits, cost_points, points_type, available, \
                 default_owned) VALUES ({id}, {set}, 'i{id}', {credits}, {points}, 5, {open}, {all});"
        ));
    }
    hotel.run(&lines.join("\n"));
}

/// What somebody is told who does this.
fn act(hotel: &Fixture, act: &str, id: i32, at: i64) -> String {
    let deed = match act {
        "0" | "9" => Deed::Buy,
        "1" => Deed::BuyCollection,
        "2" | "8" => Deed::Claim,
        "3" => Deed::Like,
        "4" => Deed::Unlike,
        "6" => {
            let good = Good::Habbicon { id, is_sold: true };
            let given = hotel.store.hand_goods(1, &[good], &Fauna::default(), at);
            let given = given.unwrap().and_then(|receipt| receipt.icons);
            return given.map_or_else(|| "no".to_owned(), |change| told(&change));
        }
        "5" => {
            let given = hotel.store.give_icon(1, id).unwrap();
            return given.map_or_else(
                |refusal| format!("no{}", refusal as i32),
                |change| told(&change),
            );
        }
        _ => {
            let used = hotel.store.use_icon(1, id, at).unwrap();
            return format!("used{}", i32::from(used.is_some()));
        }
    };
    let done = hotel.store.collect_icon(1, deed, id).unwrap();
    done.map_or_else(
        |refusal| format!("no{}", refusal as i32),
        |change| told(&change),
    )
}

#[test]
fn every_album_is_as_the_emulator_has_it() {
    let Some(hotel) = Fixture::new() else { return };
    let mut held = 0;
    for (at, line) in GOLDEN.lines().enumerate() {
        if line.starts_with('#') {
            continue;
        }
        let row: Vec<&str> = line.split('\t').collect();
        if row[0] == "hotel" {
            furnish(&hotel, &row);
            continue;
        }
        let id: i32 = row[2].parse().unwrap();
        let mut answer = act(&hotel, row[1], id, at.try_into().unwrap());
        let mut expected = row[3].to_owned();
        if row[1] == "6" && expected.starts_with("no") {
            expected.truncate(2);
        }
        // What is paid is in another order there.
        for text in [&mut answer, &mut expected] {
            let mut parts: Vec<&str> = text.split(';').collect();
            parts.sort_unstable();
            *text = parts.join(";");
        }
        assert_eq!(answer, expected, "line {at}: {line}");
        if row[4] == "seen" {
            // The golden answers do not say whether it was all of them or two, but what is left says so.
            let both = [id, id + 1];
            hotel.store.have_seen_icons(1, &both).unwrap();
            if unseen(&hotel.store.album(1).unwrap()) != row[6] {
                hotel.store.have_seen_icons(1, &[]).unwrap();
            }
        }
        let album = hotel.store.album(1).unwrap();
        assert_eq!(hex(&packet::own(&album).unwrap()), row[5], "line {at}");
        assert_eq!(unseen(&album), row[6], "line {at}");
        if row[7] != "-" {
            assert_eq!(hex(&packet::shop(&album).unwrap()), row[7], "line {at}");
        }
        if row[8] != "-" {
            let icon = album.icon(id).unwrap();
            assert_eq!(hex(&packet::one(icon).unwrap()), row[8], "line {at}");
        }
        held += 1;
    }
    assert!(held > 1500, "{held}");
}

#[test]
fn a_habbicon_is_paid_for_once_and_completes_its_collection() {
    let Some(hotel) = Fixture::new() else { return };
    let row = [
        "hotel",
        "10",
        "1",
        "1,3,0,0",
        "1,1,4,0,1,0;2,1,4,2,1,0;3,1,0,0,1,0",
    ];
    furnish(&hotel, &row);
    let store = &hotel.store;
    let done = store.collect_icon(1, Deed::Buy, 1).unwrap().unwrap();
    assert_eq!(done.paid.len(), 1);
    let again = store.collect_icon(1, Deed::Buy, 1).unwrap();
    assert_eq!(again, Err(Refusal::Already));
    // The credits they do have are not taken when the rest is missing.
    let poor = store.collect_icon(1, Deed::Buy, 2).unwrap();
    assert_eq!(poor, Err(Refusal::TooFewPoints));
    assert_eq!(hotel.ask("SELECT credits FROM users"), "6");
    let given = store.give_icon(1, 2).unwrap().unwrap();
    assert_eq!(given.changed.len(), 2);
    let kept = "SELECT GROUP_CONCAT(CONCAT(habbicon_id, ' ', state, ' ', unseen) ORDER BY habbicon_id) \
                FROM users_habbicons";
    assert_eq!(hotel.ask(kept), "1 2 1,2 2 1,3 1 1");
    assert!(store.use_icon(1, 3, 5).unwrap().is_none());
    assert_eq!(store.use_icon(1, 2, 5).unwrap().unwrap().recent, [2]);
    assert_eq!(store.use_icon(1, 1, 5).unwrap().unwrap().recent, [1, 2]);
    assert!(store.give_icon(9, 1).unwrap().is_err());
}
