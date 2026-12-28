//! Who has named whom, in the database.

use std::fmt::Write as _;

use polaris_protocol::Packet;
use polaris_server::mention::records::{MentionRecords as _, Told};
use polaris_server::mention::{
    Calling, Crowd, Hears, Mention, MentionCare, Present, choose, packet,
};

use super::Fixture;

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

fn number(field: &str) -> i32 {
    field.parse().unwrap()
}

/// Somebody who is in the hotel.
struct Somebody {
    id: i32,
    name: String,
    is_here: bool,
    is_friend: bool,
    hears: Hears,
    /// Whether they hear nothing of user 1.
    shuns: bool,
}

struct Scene {
    people: Vec<Somebody>,
    beasts: Vec<String>,
    minds_blocks: bool,
}

fn furnish(hotel: &Fixture, row: &[&str]) -> Scene {
    let mut lines = vec![
        "DELETE FROM habbo_mentions; DELETE FROM users_ignored; DELETE FROM users_blocked;"
            .to_owned(),
        "DELETE FROM users_settings; DELETE FROM users;".to_owned(),
        "ALTER TABLE habbo_mentions AUTO_INCREMENT = 1;".to_owned(),
    ];
    let mut arrive = |id: &str, name: &str, ignores: &str, blocks: &str| {
        lines.push(format!(
            "INSERT INTO users (id, username, password, account_created, ip_register, ip_current, mail, look) \
             VALUES ({id}, '{name}', '', 0, '', '', '', 'look-{id}');"
        ));
        for (table, has) in [("users_ignored", ignores), ("users_blocked", blocks)] {
            if has == "1" {
                lines.push(format!(
                    "INSERT INTO {table} (user_id, target_id) VALUES ({id}, 1);"
                ));
            }
        }
    };
    let mut people = Vec::new();
    for person in row[1].split(';') {
        let part: Vec<&str> = person.split(',').collect();
        arrive(part[0], part[1], part[6], part[7]);
        people.push(Somebody {
            id: number(part[0]),
            name: part[1].to_owned(),
            is_here: part[2] == "1" || part[0] == "1",
            is_friend: part[3] == "1",
            hears: match (part[4], part[5]) {
                ("1", "1") => Hears::Crowds,
                ("1", _) => Hears::Names,
                _ => Hears::Nothing,
            },
            shuns: part[6] == "1" || (row[4] == "1" && part[7] == "1"),
        });
    }
    let mut settings = Vec::new();
    for person in row[2].split(';') {
        let part: Vec<&str> = person.split(',').collect();
        arrive(part[0], part[1], part[4], part[5]);
        if part[2] == "1" {
            settings.push(format!(
                "INSERT INTO users_settings (user_id, mentions_enabled) VALUES ({}, '{}');",
                part[0], part[3]
            ));
        }
    }
    lines.extend(settings);
    hotel.run(&lines.join("\n"));
    Scene {
        people,
        beasts: row[3].split(';').map(str::to_owned).collect(),
        minds_blocks: row[4] == "1",
    }
}

/// What comes of user 1 saying this: whether they are told that they may not, and what everybody named hears.
fn say(hotel: &Fixture, scene: &Scene, row: &[&str]) -> (String, String) {
    let line = text(row[1]);
    let mut calling = Calling::read(&line, &MentionCare::default().words);
    let is_refused = match calling.crowd {
        Some(Crowd::Everybody) => row[2] == "0",
        Some(Crowd::Friends) => row[3] == "0",
        _ => false,
    };
    if is_refused {
        calling.crowd = None;
    }
    let people: Vec<Present<'_>> = scene
        .people
        .iter()
        .map(|them| Present {
            id: them.id,
            name: &them.name,
            is_here: them.is_here,
            is_friend: them.is_friend,
            hears: if them.shuns {
                Hears::Nothing
            } else {
                them.hears
            },
        })
        .collect();
    let most = usize::try_from(number(row[4])).unwrap().max(1);
    let chosen = choose(&calling, 1, &people, &scene.beasts, most);
    let mention = Mention {
        id: 0,
        by: 1,
        name: scene.people[0].name.clone(),
        figure: "look-1".to_owned(),
        room: 7,
        room_name: text(row[5]),
        text: line,
        kind: i32::from(calling.crowd.is_some()),
        at: number(row[6]),
        is_read: false,
    }
    .shortened();
    let told = Told {
        mention: mention.clone(),
        present: chosen.present,
        absent: chosen.absent,
        most,
        minds_blocks: scene.minds_blocks,
    };
    let mut written = hotel.store.name_people(&told).unwrap();
    written.sort_unstable();
    let heard = written
        .into_iter()
        .filter(|(user, _)| people.iter().any(|person| person.id == *user))
        .map(|(user, id)| {
            let mention = Mention {
                id,
                ..mention.clone()
            };
            format!("{user}={}", hex(&packet::named(&mention).unwrap()))
        });
    let heard: Vec<String> = heard.collect();
    (i32::from(is_refused).to_string(), heard.join(";"))
}

#[test]
#[ignore = "mentions.txt is made, and is still to be put into tests/golden by hand"]
fn people_are_named_as_in_the_emulator() {
    let Some(hotel) = Fixture::new() else { return };
    let path = std::env::var("POLARIS_MENTIONS_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/mentions.txt").to_owned()
    });
    let golden = std::fs::read_to_string(path).unwrap();
    let mut scene = None;
    let mut held = 0;
    for (at, line) in golden.lines().enumerate().skip(1) {
        let row: Vec<&str> = line.split('\t').collect();
        let store = &hotel.store;
        match row[0] {
            "hotel" => scene = Some(furnish(&hotel, &row)),
            "say" => {
                let answer = say(&hotel, scene.as_ref().unwrap(), &row);
                assert_eq!(
                    answer,
                    (row[7].to_owned(), row[8].to_owned()),
                    "line {at}: {line}"
                );
            }
            "read" => {
                let which = Some(number(row[2])).filter(|&which| which > 0);
                store.read_mentions(number(row[1]), which).unwrap();
            }
            "drop" => store.drop_mention(number(row[1]), number(row[2])).unwrap(),
            "page" => {
                let (user, before) = (number(row[1]), number(row[2]));
                let count = match number(row[3]) {
                    ..=0 => 50,
                    limit => limit.min(200),
                };
                let days: i64 = row[4].parse().unwrap();
                if before == 0 && days > 0 {
                    let now: i64 = row[5].parse().unwrap();
                    store.clear_mentions(user, now - days * 86_400).unwrap();
                }
                let mut found = store.mentions(user, before, count).unwrap();
                let count = usize::try_from(count).unwrap();
                let has_more = found.len() > count;
                found.truncate(count);
                let answer = hex(&packet::list(&found, has_more, before > 0).unwrap());
                assert_eq!(answer, row[6], "line {at}: {line}");
            }
            other => panic!("{other}"),
        }
        held += 1;
    }
    assert!(held > 1000, "{held}");
}

#[test]
fn whether_somebody_hears_of_it_is_kept() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run("INSERT INTO users_settings (user_id) VALUES (1);");
    hotel.store.hear_mentions(1, false, true).unwrap();
    let kept = "SELECT CONCAT(mentions_enabled, mass_mentions_enabled) FROM users_settings WHERE user_id = 1";
    assert_eq!(hotel.ask(kept), "01");
}
