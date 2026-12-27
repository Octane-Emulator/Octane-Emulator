//! What comes of wishing for a room, held to what the emulator's own handlers answer.

use polaris_protocol::Packet;
use polaris_server::account::{Account, Grant, packet::home};
use polaris_server::navigator::{Category, Directory};
use polaris_server::room::estate::{EstateCare, Fault, Plan, Wish, packet};
use polaris_server::sample;
use serde_json::Value;

use super::hex;

/// The answers, which only the emulator writes. They are looked for where the others are, unless this
/// variable says where else.
fn golden() -> String {
    let path = std::env::var("POLARIS_ESTATE_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/estate.txt").to_owned()
    });
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"))
}

fn number(of: &Value) -> i32 {
    of.as_i64().unwrap().try_into().unwrap()
}

fn text(of: &Value) -> String {
    of.as_str().unwrap().to_owned()
}

/// Whoever asks, how many rooms they have, and how many they may have.
fn asker(of: &Value) -> (Account, i32, i32) {
    let mut account = sample::account(1);
    account.rank.id = number(&of["rank"]);
    account.rank.most_rooms = number(&of["mostOfRank"]);
    account.club_until = i64::from(of["club"].as_bool().unwrap());
    if of["staff"].as_bool().unwrap() {
        let permission = "acc_navigator_staff".to_owned();
        account.rank.permissions.insert(permission, Grant::Held);
    }
    let care = EstateCare {
        rooms: number(&of["most"]),
        rooms_in_club: number(&of["mostInClub"]),
        favourites: 0,
    };
    let most = care.rooms_for(&account, 0);
    (account, number(&of["rooms"]), most)
}

fn directory(of: &Value) -> Directory {
    let categories = of["categories"].as_array().unwrap().iter();
    let plan = |name: &str| Plan {
        name: name.to_owned(),
        is_for_club: name == "model_club",
    };
    Directory {
        categories: categories
            .map(|category| Category {
                id: number(&category[0]),
                min_rank: number(&category[1]),
                caption: String::new(),
                saved_as: String::new(),
                max_users: 0,
                order: 0,
            })
            .collect(),
        plans: ["model_a", "model_club", "lobby"].map(plan).into(),
        ..Directory::default()
    }
}

/// What somebody is told who wishes for a room, whose number is 1000 and its category.
fn told_of(of: &Value) -> Vec<Packet> {
    let (account, rooms, most) = asker(of);
    let wish = Wish {
        name: text(&of["name"]),
        description: text(&of["description"]),
        plan: text(&of["plan"]),
        category: number(&of["category"]),
        max_users: number(&of["maxUsers"]),
        trade_mode: number(&of["tradeMode"]),
    };
    let checked = wish.check(&account, &directory(of), 0, |text| {
        text.replace("bad", "bobba")
    });
    let packets = match checked {
        Err(Fault::Forged) => vec![],
        Err(Fault::Name) => vec![packet::notice("room.create.unacceptable_name")],
        Err(Fault::Description) => vec![packet::notice("room.create.unacceptable_description")],
        Ok(_) if rooms >= most => vec![packet::may_create(rooms, most)],
        Ok(granted) => {
            let mut told = vec![packet::created(1000 + granted.category, &wish.name)];
            if granted.has_to_choose {
                told.push(packet::choose_category());
            }
            told
        }
    };
    packets.into_iter().map(Result::unwrap).collect()
}

#[test]
#[ignore = "golden/estate.txt is still to be added; POLARIS_ESTATE_GOLDEN may name it meanwhile"]
fn whoever_wishes_for_a_room_is_told_what_they_are_there() {
    let mut compared = 0;
    for line in golden().lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<&str> = line.split('\t').collect();
        let id = |field: usize| fields[field].parse::<i32>().unwrap();
        let (told, expected) = match fields[0] {
            "create" => (
                told_of(&serde_json::from_str(fields[1]).unwrap()),
                fields[2],
            ),
            "count" => {
                let (_, rooms, most) = asker(&serde_json::from_str(fields[1]).unwrap());
                (vec![packet::may_create(rooms, most).unwrap()], fields[2])
            }
            "favourites" => {
                let rooms = fields[2].split(',').filter(|room| !room.is_empty());
                let rooms: Vec<i32> = rooms.map(|room| room.parse().unwrap()).collect();
                (vec![packet::favourites(&rooms, id(1)).unwrap()], fields[3])
            }
            "favourite" => {
                let is_one = fields[2] == "true";
                (vec![packet::favourite(id(1), is_one).unwrap()], fields[3])
            }
            "home" => (vec![home(id(1), id(2)).unwrap()], fields[3]),
            "saved" => (vec![packet::saved(id(1)).unwrap()], fields[2]),
            "changed" => (vec![packet::changed(id(1)).unwrap()], fields[2]),
            other => panic!("no such line: {other}"),
        };
        let told: Vec<String> = told.iter().map(hex).collect();
        assert_eq!(told.join(","), expected, "{line}");
        compared += 1;
    }
    assert!(compared > 3000, "only {compared} compared");
}
