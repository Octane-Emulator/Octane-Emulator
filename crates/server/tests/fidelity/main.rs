//! What the hotel tells its clients, held to the reference implementation byte for byte.
//!
//! `tests/golden/packets.txt` holds whole frames written by the emulator's own composers, over
//! made-up accounts and rooms. Its first lines say what each field is.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod achievements;
mod blueprints;
mod bots;
mod broadcasts;
mod building;
mod bundles;
mod buying;
mod camera;
mod chat;
mod chests;
mod clothing;
mod club;
mod commands;
mod contracts;
mod craft;
mod creator;
mod deals;
mod door;
mod drawing;
mod emblem;
mod estate;
mod events;
mod facings;
mod finery;
mod friends;
mod gates;
mod gauges;
mod gestures;
mod gifts;
mod guides;
mod guilds;
mod handouts;
mod housekeeping;
mod insignia;
mod inventory;
mod lending;
mod likeness;
mod livecam;
mod looks;
mod market;
mod moderation;
mod money;
mod moves;
mod naming;
mod navigator;
mod newcomers;
mod notes;
mod permissions;
mod pets;
mod polls;
mod profile;
mod progress;
mod promises;
mod quests;
mod raids;
mod recycler;
mod regime;
mod returning;
mod rounds;
mod scenes;
mod screen;
mod settings;
mod sights;
mod soundboard;
mod studio;
mod sundry;
mod talents;
mod talk;
mod tasks;
mod tools;
mod tracks;
mod trade;
mod variables;
mod web;
mod website;
mod whisper;
mod windows;
mod wired;
mod words;

use std::collections::HashMap;
use std::str::FromStr;

use polaris_game::Rights;
use polaris_game::room::profile::Gender;
use polaris_protocol::Packet;
use polaris_server::account::packet as account_packet;
use polaris_server::account::{Account, Ban, Grant, Preferences, Privacy, Rank, Respect, Volumes};
use polaris_server::club::Membership;
use polaris_server::room::packet::{self as room_packet, Occasion, Refusal};
use polaris_server::room::{
    Access, Chat, GroupRank, Moderation, Papers, RoomGroup, RoomRecord, Standing,
};
use polaris_server::session::packet::{self as session_packet, Dismissal};
use polaris_server::{House, sample};

const GOLDEN: &str = include_str!("../golden/packets.txt");

/// The fields of one line, taken in order.
struct Fields(std::str::Split<'static, char>);

/// A text as it was before it was written on one line.
pub(crate) fn unescaped(field: &str) -> String {
    let mut signs = field.chars();
    let mut text = String::new();
    while let Some(sign) = signs.next() {
        text.push(match sign {
            '\\' => match signs.next() {
                Some('t') => '\t',
                Some('r') => '\r',
                Some('n') => '\n',
                Some('\\') => '\\',
                other => panic!("no such sign: {other:?}"),
            },
            sign => sign,
        });
    }
    text
}

impl Fields {
    fn text(&mut self) -> String {
        self.0.next().expect("another field").to_owned()
    }

    fn read<T: FromStr>(&mut self) -> T {
        let field = self.text();
        field
            .parse()
            .unwrap_or_else(|_| panic!("a field that cannot be read: {field:?}"))
    }

    /// The next field as it was before it was written on one line.
    fn unescaped(&mut self) -> String {
        unescaped(&self.text())
    }

    /// Whether every field has been taken.
    fn is_over(&mut self) -> bool {
        self.0.next().is_none()
    }

    /// Holds a packet of ours to the next field, which is theirs.
    fn compare(&mut self, name: &str, ours: &Packet) {
        assert_eq!(hex(ours), self.text(), "{name}");
    }
}

/// Every line of [`GOLDEN`] that starts with this word.
fn lines(kind: &str) -> impl Iterator<Item = Fields> {
    lines_of(GOLDEN, kind)
}

fn lines_of(golden: &'static str, kind: &str) -> impl Iterator<Item = Fields> {
    let lines: Vec<Fields> = golden
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .filter(|(word, _)| *word == kind)
        .map(|(_, rest)| Fields(rest.split('\t')))
        .collect();
    assert!(!lines.is_empty(), "no {kind} to compare with");
    lines.into_iter()
}

fn hex(packet: &Packet) -> String {
    hex_of(packet.frame())
}

/// Bytes as the golden files write them.
fn hex_of(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").unwrap();
        hex
    })
}

#[test]
fn what_is_the_same_for_everybody_is_the_same_here() {
    let ours = HashMap::from([
        ("logged_in", session_packet::logged_in(None, "")),
        ("availability", session_packet::availability()),
        ("ping", session_packet::ping()),
        ("notices", session_packet::notices(true)),
        ("no_notices", session_packet::notices(false)),
        (
            "maintenance",
            session_packet::dismissed(Dismissal::Maintenance),
        ),
        (
            "logged_in_elsewhere",
            session_packet::dismissed(Dismissal::LoggedInElsewhere),
        ),
        ("full", room_packet::refused(Refusal::Full)),
        ("friends_only", room_packet::refused(Refusal::FriendsOnly)),
        ("room_ban", room_packet::refused(Refusal::Banned)),
        ("blocked", room_packet::refused(Refusal::Blocked)),
        ("wrong_password", room_packet::wrong_password()),
        ("opened", room_packet::opened()),
        ("is_owner", room_packet::is_owner()),
        ("no_event", polaris_server::event::packet::none()),
    ]);
    let mut compared = 0;
    for mut line in lines("always") {
        let name = line.text();
        line.compare(&name, ours[name.as_str()].as_ref().unwrap());
        compared += 1;
    }
    assert_eq!(compared, ours.len());
}

#[test]
fn a_ban_is_told_the_same() {
    for mut line in lines("banned") {
        let user = line.read();
        let reason = line.text();
        let left: i64 = line.read();
        let ban = Ban {
            user: Some(user),
            reason,
            until: 5_000 + left,
        };
        line.compare("ban", &session_packet::banned(user, &ban, 5_000).unwrap());
    }
}

/// The time it is for the accounts, which matters to their club only.
const NOW: i64 = 1_000;

fn account(line: &mut Fields) -> (Account, House) {
    let (id, name, figure) = (line.read(), line.text(), line.text());
    let gender = match line.text().as_str() {
        "M" => Gender::Male,
        "F" => Gender::Female,
        other => panic!("a gender that is neither: {other}"),
    };
    let account = Account {
        id,
        name,
        figure,
        gender,
        motto: line.text(),
        achievement_score: line.read(),
        club: Membership {
            until: if line.read() { NOW + 1 } else { NOW },
            ..Membership::default()
        },
        may_trade: line.read(),
        may_change_name: line.read(),
        is_safety_locked: line.read(),
        respect: Respect {
            received: line.read(),
            for_people: line.read(),
            for_pets: line.read(),
            replenishes_left: line.read(),
        },
        ..sample::account(id)
    };
    let mut house = House {
        trading_is_earned: false,
        ..House::default()
    };
    house.respect.daily.for_people = line.read();
    let rank = Rank {
        id: line.read(),
        level: line.read(),
        name: line.text(),
        badge: line.text(),
        prefix: line.text(),
        prefix_colour: line.text(),
        permissions: line
            .text()
            .split_terminator(',')
            .map(|permission| {
                let (key, value) = permission.split_once('=').unwrap();
                let grant = match value {
                    "0" => Grant::Denied,
                    "1" => Grant::Held,
                    "2" => Grant::InOwnRooms,
                    other => panic!("no such grant: {other}"),
                };
                (key.to_owned(), grant)
            })
            .collect(),
        ..Rank::default()
    };
    let preferences = preferences(line);
    let account = Account {
        rank,
        preferences,
        ..account
    };
    (account, house)
}

fn preferences(line: &mut Fields) -> Preferences {
    let mut likes = Preferences {
        volumes: Volumes {
            system: line.read(),
            furniture: line.read(),
            music: line.read(),
            soundboard: line.read(),
            wired: line.read(),
        },
        ui_flags: line.read(),
        chat_bubble: line.read(),
        chat_mode: line.read(),
        chat_width: line.read(),
        chat_speed: line.read(),
        online_notices: line.read(),
        old_chat: line.read(),
        ..Preferences::default()
    };
    let blocks_room_invites = line.read();
    likes.still_camera = line.read();
    likes.privacy = Privacy {
        blocks_room_invites,
        hides_online: line.read(),
        blocks_following: line.read(),
        blocks_friend_requests: line.read(),
        ..Privacy::default()
    };
    likes.no_wired_whispers = line.read();
    likes.privacy.hides_profile = line.read();
    likes.wired_menu = line.text();
    likes.chat_text_size = Some(line.read()).filter(|size| *size != -1);
    likes
}

#[test]
fn people_are_told_the_same_of_themselves() {
    for mut line in lines("account") {
        let (account, house) = account(&mut line);
        for (name, ours) in [
            ("permissions", account_packet::permissions(&account, NOW)),
            ("score", account_packet::achievement_score(&account)),
            ("user data", account_packet::user_data(&account, &house)),
            ("perks", account_packet::perks(&account, &house)),
            ("preferences", account_packet::preferences(&account)),
        ] {
            line.compare(name, &ours.unwrap());
        }
    }
}

#[test]
fn the_way_home_is_told_the_same() {
    for mut line in lines("home") {
        let (home, start) = (line.read(), line.read());
        let account = Account {
            home_room: home,
            ..sample::account(7)
        };
        let house = House {
            starts_in_a_room: start != 0,
            home_room: start,
            ..House::default()
        };
        line.compare(
            "home",
            &account_packet::home_room(&account, &house, false).unwrap(),
        );
    }
}

/// What a room is described with, but for the packets themselves.
#[expect(
    clippy::struct_excessive_bools,
    reason = "they are that many fields of a line"
)]
struct Described {
    room: RoomRecord,
    people: i32,
    standing: Standing,
    rights: Rights,
    entering: bool,
    asked: bool,
    is_owner: bool,
    may_vote: bool,
    now: i64,
}

fn described(line: &mut Fields) -> Described {
    let id = line.read();
    let mut room = sample::room(id);
    room.name = line.text();
    room.owner_id = line.read();
    room.owner_name = line.text();
    let state: i32 = line.read();
    room.access = [
        Access::Open,
        Access::Doorbell,
        Access::Password,
        Access::Invisible,
        Access::Friends,
    ]
    .into_iter()
    .find(|access| access.number() == state)
    .unwrap();
    let people = line.read();
    room.max_users = line.read();
    room.description = line.text();
    room.trade_mode = line.read();
    room.score = line.read();
    room.category = line.read();
    room.tags = line
        .text()
        .split_terminator(';')
        .map(str::to_owned)
        .collect();
    room.is_public = line.read();
    let group = RoomGroup {
        id: line.read(),
        name: line.text(),
        badge: line.text(),
        members_decorate: false,
    };
    room.group = (group.id != 0).then_some(group);
    let is_member: bool = line.read();
    room.allows_pets = line.read();
    room.is_staff_pick = line.read();
    let has_rights: bool = line.read();
    room.moderation = Moderation {
        mute: line.read(),
        kick: line.read(),
        ban: line.read(),
    };
    room.chat = Chat {
        mode: line.read(),
        weight: line.read(),
        speed: line.read(),
        distance: line.read(),
        protection: line.read(),
    };
    let (entering, asked) = (line.read(), line.read());
    room.model.name = line.text();
    room.hides_walls = line.read();
    room.wall_thickness = line.read();
    room.floor_thickness = line.read();
    Described {
        room,
        people,
        standing: Standing {
            group: is_member.then_some(GroupRank::Member),
            ..Standing::default()
        },
        rights: if has_rights {
            Rights::Given
        } else {
            Rights::None
        },
        entering,
        asked,
        is_owner: line.read(),
        may_vote: line.read(),
        now: line.read(),
    }
}

#[test]
fn a_room_is_described_the_same() {
    for mut line in lines("room") {
        let it = described(&mut line);
        let occasion = Occasion {
            entering: it.entering,
            asked: it.asked,
            people: it.people,
            is_muted: false,
            kicks_by: None,
            standing: it.standing,
            rights: it.rights,
            timezone: "Europe/Rome",
            now: it.now,
            max_furniture: 8000,
        };
        let pane = if it.is_owner {
            Rights::Owner
        } else {
            it.rights
        };
        let voter = Standing {
            has_voted: !it.may_vote,
            ..Standing::default()
        };
        for (name, ours) in [
            ("data", room_packet::room_data(&it.room, &occasion)),
            ("model", room_packet::model(&it.room)),
            ("thickness", room_packet::thickness(&it.room)),
            ("pane", room_packet::pane(&it.room, pane)),
            ("score", room_packet::score(&it.room, voter)),
        ] {
            line.compare(name, &ours.unwrap());
        }
    }
}

#[test]
fn papers_are_put_up_the_same() {
    for mut line in lines("paper") {
        let (kind, value) = (line.text(), line.text());
        let of = |this: &str| {
            if this == kind {
                value.clone()
            } else {
                "0.0".to_owned()
            }
        };
        let papers = Papers {
            wall: of("wallpaper"),
            floor: of("floor"),
            landscape: of("landscape"),
        };
        let packets: Vec<Packet> = room_packet::papers(&papers).map(Result::unwrap).collect();
        // The landscape is always told, and comes last; the others only when there are any.
        let expected = if value == "0.0" || kind == "landscape" {
            1
        } else {
            2
        };
        assert_eq!(packets.len(), expected, "{kind} {value}");
        if kind == "landscape" || value != "0.0" {
            line.compare(&kind, &packets[0]);
        }
    }
}

#[test]
fn rights_echoes_and_doors_are_told_the_same() {
    for mut line in lines("rights") {
        let level: i32 = line.read();
        let rights = [
            Rights::None,
            Rights::Given,
            Rights::GroupMember,
            Rights::GroupAdmin,
            Rights::Owner,
        ]
        .into_iter()
        .find(|rights| rights.level() == level)
        .unwrap();
        line.compare("rights", &room_packet::rights(rights).unwrap());
    }
    for mut line in lines("echo") {
        let number = line.read();
        line.compare("echo", &session_packet::echo(number).unwrap());
    }
    for mut line in lines("door") {
        let room = line.read();
        line.compare("open", &room_packet::doorbell_done(room, "").unwrap());
        line.compare("shut", &room_packet::nobody_answered(room).unwrap());
    }
}
