//! What comes of setting a room, held to what the emulator's own handlers answer.

use polaris_protocol::{Header, Packet, WriteError};
use polaris_server::navigator::{Category, Directory};
use polaris_server::room::estate::packet as estate;
use polaris_server::room::packet::thickness;
use polaris_server::room::settings::{Bylaws, Fault, SettingsForm, packet};
use polaris_server::room::{Access, Chat, Idling, Moderation, RoomGroup, RoomRecord};
use polaris_server::sample;
use polaris_server::session::{EstateRequest, Request};
use serde_json::Value;

use super::hex;

/// The answers, which only the emulator writes. They are looked for where the others are, unless this
/// variable says where else.
fn golden() -> String {
    let path = std::env::var("POLARIS_SETTINGS_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/settings.txt").to_owned()
    });
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"))
}

fn number(of: &Value) -> i32 {
    of.as_i64().unwrap().try_into().unwrap()
}

fn text(of: &Value) -> String {
    of.as_str().unwrap().to_owned()
}

fn is(of: &Value) -> bool {
    of.as_bool().unwrap()
}

/// The room as it is before.
fn room(of: &Value) -> RoomRecord {
    let tags = text(&of["tags"]);
    let group = number(&of["group"]);
    let chat = &of["chat"];
    RoomRecord {
        name: text(&of["name"]),
        description: text(&of["description"]),
        access: Access::from_number(number(&of["state"])).unwrap(),
        password: text(&of["password"]),
        max_users: number(&of["usersMax"]),
        category: number(&of["category"]),
        tags: tags.split_terminator(';').map(str::to_owned).collect(),
        trade_mode: number(&of["tradeMode"]),
        wall_thickness: number(&of["wall"]),
        floor_thickness: number(&of["floor"]),
        moderation: Moderation {
            mute: number(&of["mute"]),
            kick: number(&of["kick"]),
            ban: number(&of["ban"]),
        },
        chat: Chat {
            mode: number(&chat[0]),
            weight: number(&chat[1]),
            speed: number(&chat[2]),
            distance: number(&chat[3]),
            protection: number(&chat[4]),
        },
        allows_pets: is(&of["pets"]),
        feeds_pets: is(&of["eat"]),
        allows_walkthrough: is(&of["walkthrough"]),
        hides_walls: is(&of["hides"]),
        allows_underpass: is(&of["underpass"]),
        silences_pets: is(&of["silent"]),
        leaves_by_door: is(&of["door"]),
        idling: Idling {
            sleeps: is(&of["sleeps"]),
            sleeps_after: number(&of["sleepAfter"]),
            leaves: is(&of["leaves"]),
            leaves_after: number(&of["leaveAfter"]),
        },
        is_locked_for_loans: is(&of["locked"]),
        group: (group > 0).then(|| RoomGroup {
            id: group,
            name: String::new(),
            badge: String::new(),
            members_decorate: false,
        }),
        ..sample::room(77)
    }
}

fn form(of: &Value) -> SettingsForm {
    let body = text(of);
    let bytes: Vec<u8> = (0..body.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&body[at..at + 2], 16).unwrap())
        .collect();
    match Request::read(Header::new(1969), &bytes).unwrap().unwrap() {
        Request::Estate(EstateRequest::Set(form)) => *form,
        other => panic!("that is no form: {other:?}"),
    }
}

fn directory(of: &Value) -> Directory {
    let categories = of.as_array().unwrap().iter();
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
        ..Directory::default()
    }
}

fn hexes(packets: impl IntoIterator<Item = Result<Packet, WriteError>>) -> String {
    let packets = packets.into_iter().map(|packet| hex(&packet.unwrap()));
    packets.collect::<Vec<_>>().join(",")
}

#[test]
#[ignore = "golden/settings.txt is still to be added; POLARIS_SETTINGS_GOLDEN may name it meanwhile"]
fn a_room_is_set_as_it_is_there() {
    let (mut set, mut refused) = (0, 0);
    for line in golden().lines().filter(|line| !line.starts_with('#')) {
        let [_, of, told_all, told, after] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("{line}");
        };
        let of: Value = serde_json::from_str(of).unwrap();
        let before = room(&of);
        let mut account = sample::account(5);
        account.rank.id = number(&of["rank"]);
        account.club_until = i64::from(is(&of["club"]));
        let reserved = text(&of["reserved"]);
        let reserved: Vec<String> = reserved
            .split(';')
            .map(|tag| tag.trim().to_owned())
            .filter(|tag| !tag.is_empty())
            .collect();
        let bylaws = Bylaws {
            directory: &directory(&of["categories"]),
            reserved_tags: &reserved,
            now: 0,
        };
        let revised = form(&of["asked"]).apply(&before, &account, bylaws, |text| {
            text.replace("bad", "bobba").replace("ba;d", "bobba")
        });

        let (all, them, now) = match revised {
            Err(Fault::Forged) => (vec![], vec![], before),
            Err(Fault::Told(why, about)) => {
                refused += 1;
                (vec![], vec![packet::refused(77, why, &about)], before)
            }
            Ok(revised) => {
                set += 1;
                let room = revised.room;
                let mut them = vec![estate::saved(77)];
                if revised.has_to_choose {
                    them.push(packet::choose_category());
                }
                let all = vec![thickness(&room), packet::chat(&room), estate::changed(77)];
                (all, them, room)
            }
        };
        assert_eq!(hexes(all), told_all, "{line}");
        assert_eq!(hexes(them), told, "{line}");
        assert_eq!(hexes([packet::settings(&now)]), after, "{line}");
    }
    assert!(set > 300 && refused > 200, "only {set} and {refused}");
}
