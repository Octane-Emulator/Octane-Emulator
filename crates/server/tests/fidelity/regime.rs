//! Who shows out, bans and mutes whom in a room, held to what the emulator's own handlers do.

use polaris_game::Rights;
use polaris_protocol::{Packet, WriteError};
use polaris_server::account::{Grant, Rank};
use polaris_server::chat::packet::muted as silent_for;
use polaris_server::room::packet::{Refusal, is_owner, refused, rights};
use polaris_server::room::regime::{Party, Sentence, Spared, packet};
use polaris_server::room::{GroupRank, Moderation, RoomGroup, RoomRecord, Standing};
use polaris_server::sample;
use serde_json::Value;

use super::hex;

/// The answers, which only somebody who works on the hotel can put beside the others.
fn golden() -> String {
    let path = std::env::var("POLARIS_REGIME_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/regime.txt").into());
    std::fs::read_to_string(path).unwrap()
}

fn number(of: &Value) -> i32 {
    of.as_i64().unwrap().try_into().unwrap()
}

fn hexes(packets: impl IntoIterator<Item = Result<Packet, WriteError>>) -> String {
    let packets = packets.into_iter().map(|packet| hex(&packet.unwrap()));
    packets.collect::<Vec<_>>().join(",")
}

/// Somebody, with what they are to the room of user 5.
struct Person {
    id: i32,
    rank: Rank,
    standing: Standing,
    rights: Rights,
}

impl Person {
    fn read(of: &Value, room: &RoomRecord) -> Self {
        let id = number(&of["id"]);
        let permissions = of["may"].as_array().unwrap().iter();
        let rank = Rank {
            permissions: permissions
                .map(|key| (key.as_str().unwrap().to_owned(), Grant::Held))
                .collect(),
            ..Rank::default()
        };
        let standing = Standing {
            is_owner: id == room.owner_id,
            has_rights: of["given"].as_bool().unwrap(),
            group: match number(&of["group"]) {
                0 => Some(GroupRank::Owner),
                1 => Some(GroupRank::Admin),
                2 => Some(GroupRank::Member),
                _ => None,
            },
            ..Standing::default()
        };
        let rights = standing.rights(room, &rank);
        Self {
            id,
            rank,
            standing,
            rights,
        }
    }

    fn party(&self) -> Party<'_> {
        Party {
            rank: &self.rank,
            standing: self.standing,
            rights: self.rights,
        }
    }

    /// What they are told of their rights on coming in.
    fn told_first(&self) -> String {
        if self.rights == Rights::Owner {
            hexes([
                is_owner(),
                rights(self.rights),
                packet::right_holders(77, &[]),
            ])
        } else {
            hexes([rights(self.rights)])
        }
    }
}

/// What whoever does it is told, what the other is told, and what comes of it.
fn outcome(of: &Value, room: &RoomRecord, by: &Person, to: &Person) -> (String, String, String) {
    let nothing = || (String::new(), String::new(), String::new());
    let now = of["now"].as_i64().unwrap();
    match of["deed"].as_str().unwrap() {
        "kick" => match by.party().may_kick(to.party(), room.moderation) {
            Ok(()) => (String::new(), String::new(), "kicked true".to_owned()),
            Err(Spared::Unkickable) => {
                let told = format!("whisper user-{} is unkickable!", to.id);
                (told, String::new(), String::new())
            }
            Err(Spared::NotAllowed) => nothing(),
        },
        "ban" => {
            let sentence = Sentence::parse(of["sentence"].as_str().unwrap());
            let may = by.party().may_ban(room.moderation)
                && to.id != room.owner_id
                && !to.rank.holds("acc_unkickable");
            match sentence.filter(|_| may) {
                Some(sentence) => {
                    let until = sentence.until(now);
                    let told = hexes([refused(Refusal::Banned)]);
                    let became = format!("banned {} until {until},left", to.id);
                    (String::new(), told, became)
                }
                None => nothing(),
            }
        }
        _ => {
            let minutes = number(&of["minutes"]);
            if by.party().may_mute(to.party(), room.moderation, minutes) {
                let told = hexes([silent_for(minutes * 60)]);
                let until = now + i64::from(minutes) * 60;
                let became = format!("muted {} until {until}", to.id);
                (String::new(), told, became)
            } else {
                nothing()
            }
        }
    }
}

#[test]
#[ignore = "tests/golden/regime.txt is still to be put there"]
fn people_may_do_to_each_other_what_they_may_there() {
    let golden = golden();
    let mut seen = 0;
    for line in golden.lines().filter(|line| line.starts_with("may")) {
        let [_, of, first, second, told, told_other, became] =
            line.split('\t').collect::<Vec<_>>()[..]
        else {
            panic!("{line}");
        };
        let of: Value = serde_json::from_str(of).unwrap();
        let room = RoomRecord {
            owner_id: 5,
            moderation: Moderation {
                mute: number(&of["mute"]),
                kick: number(&of["kick"]),
                ban: number(&of["ban"]),
            },
            group: Some(RoomGroup {
                id: 9,
                name: String::new(),
                badge: String::new(),
                members_decorate: of["members"].as_bool().unwrap(),
            }),
            ..sample::room(77)
        };
        let by = Person::read(&of["by"], &room);
        let to = Person::read(&of["to"], &room);
        assert_eq!(by.told_first(), first, "{line}");
        let (mut to_by, mut to_other, came) = outcome(&of, &room, &by, &to);
        if by.id == to.id {
            // Whoever does it to themselves hears all of it.
            to_by.push_str(&std::mem::take(&mut to_other));
        } else {
            assert_eq!(to.told_first(), second, "{line}");
        }
        assert_eq!(
            (to_by.as_str(), to_other.as_str()),
            (told, told_other),
            "{line}"
        );
        assert_eq!(came, became, "{line}");
        seen += 1;
    }
    assert!(seen > 2_000, "{seen}");
}

#[test]
#[ignore = "tests/golden/regime.txt is still to be put there"]
fn everybody_is_told_who_may_do_what() {
    let named = |user: i32, name: &str| (user, name.to_owned());
    let (ada, bo) = (named(3, "Ada"), named(4, "Bo"));
    let golden = golden();
    let mut seen = 0;
    for line in golden.lines().filter(|line| line.starts_with("packet")) {
        let [_, what, frame] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("{line}");
        };
        let packet = match what {
            "right_holders" => packet::right_holders(77, &[ada.clone(), bo.clone()]),
            "no_right_holders" => packet::right_holders(77, &[]),
            "given" => packet::given(77, 3, "Ada"),
            "taken" => packet::taken(77, 3),
            "pardoned" => packet::pardoned(77, 3),
            "muted" => packet::room_muted(true),
            "unmuted" => packet::room_muted(false),
            "banned" => packet::banned(77, std::slice::from_ref(&ada)),
            other => panic!("{other}"),
        };
        assert_eq!(hexes([packet]), frame, "{what}");
        seen += 1;
    }
    assert_eq!(seen, 8);
}
