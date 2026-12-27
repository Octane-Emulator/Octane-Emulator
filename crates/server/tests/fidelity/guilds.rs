//! What is told of groups, held to the emulator's own packets.

use polaris_game::room::packet::{favourite_group, group_badges};
use polaris_game::room::profile::Group;
use polaris_protocol::{Packet, WriteError};
use polaris_server::guild::badge::{Part, PartKind, Parts, code, pieces};
use polaris_server::guild::forum::Rules;
use polaris_server::guild::invitation::packet::{self as invitation, Deed, Report};
use polaris_server::guild::invitation::{
    Extra, Found, Invitation, Invited, Openness as MayAsk, Outcome, Row, Search, Withdrawn,
};
use polaris_server::guild::packet::{self, Missed, Refusal, Unjoined, View};
use polaris_server::guild::{Candidate, Guild, Leaf, Member, Openness, Tie};

use super::hex;

const NOW: i64 = 1_790_000_000;
const OUTCOMES: [Outcome; 16] = [
    Outcome::Done,
    Outcome::InvitationGone,
    Outcome::GroupGone,
    Outcome::NotAllowed,
    Outcome::GroupFull,
    Outcome::InTooMany,
    Outcome::Nonsense,
    Outcome::TryAgain,
    Outcome::IsIn,
    Outcome::NotHere,
    Outcome::NotWanted,
    Outcome::WasAsked,
    Outcome::NoFriend,
    Outcome::TooMany,
    Outcome::Blocked,
    Outcome::OwnerOnly,
];
const TIMEZONE: &str = "Europe/Amsterdam";

/// The answers, which only somebody who works on the hotel can put beside the others.
fn golden() -> String {
    let path = std::env::var("POLARIS_GUILDS_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/guilds.txt").into());
    std::fs::read_to_string(path).unwrap()
}

fn guild(id: i32, badge: &str, state: i32, flags: [bool; 3]) -> Guild {
    let [members_decorate, has_forum, members_invite] = flags;
    Guild {
        id,
        name: format!("Group {id}"),
        description: "What <we> do\nhere".to_owned(),
        openness: Openness::numbered(state).unwrap(),
        room: 40 + id,
        room_name: format!("Room {id}"),
        owner: 7,
        owner_name: "Owner_ë".to_owned(),
        colours: (3, 4),
        badge: badge.to_owned(),
        made: NOW - i64::from(id) * 1_000_000,
        members_decorate,
        has_forum,
        rules: Rules::default(),
        room_owner: 7,
        members_invite,
        members: 12,
        asking: 5,
    }
}

fn parts() -> Parts {
    let mut parts = Vec::new();
    for id in [17, 3, 1, 33] {
        for (kind, name) in [
            (PartKind::Base, "BASE"),
            (PartKind::Symbol, "SYMBOL"),
            (PartKind::BaseColour, "BASE_COLOR"),
            (PartKind::SymbolColour, "SYMBOL_COLOR"),
            (PartKind::BackgroundColour, "BACKGROUND_COLOR"),
        ] {
            parts.push(Part {
                kind,
                id,
                first: format!("{name}_{id}"),
                second: if id == 3 {
                    String::new()
                } else {
                    format!("mask_{id}")
                },
            });
        }
    }
    parts.push(Part {
        kind: PartKind::BackgroundColour,
        id: 4,
        first: "c0ffee".to_owned(),
        second: String::new(),
    });
    parts.into_iter().collect()
}

/// Everybody who looks at a group: who they are, whether they run all, and what they are to it.
const VIEWS: [(i32, bool, i32); 9] = [
    (7, false, 0),
    (8, false, 1),
    (8, false, 2),
    (8, false, 3),
    (8, false, 4),
    (8, false, -1),
    (8, true, 2),
    (8, true, -1),
    (8, true, 1),
];

fn info(state: i32, view: usize, is_told: bool) -> Result<Packet, WriteError> {
    let (user, runs_all, tie) = VIEWS[view];
    let is_odd = view % 2 == 1;
    let guild = guild(
        state + 1,
        "b001020",
        state,
        [!is_odd, view.is_multiple_of(3), is_odd],
    );
    let tie = (tie >= 0).then(|| Tie::numbered(tie));
    let is_in = tie.is_some_and(|tie| tie.rank().is_some());
    let view = View {
        user,
        tie: tie.filter(|_| is_told),
        runs: is_in && runs_all || tie.is_some_and(Tie::runs),
        runs_all,
        is_shown: is_in && !is_odd,
        in_window: is_told && is_odd,
    };
    packet::info(&guild, view, TIMEZONE)
}

fn member(level: i32) -> Member {
    Member {
        user: 20 + level,
        name: format!("Name {level}"),
        figure: format!("hd-{level}"),
        since: NOW - i64::from(level) * 20_000_000,
        tie: Tie::numbered(level),
    }
}

fn badges(ids: &[i32]) -> Result<Packet, WriteError> {
    let groups: Vec<Group> = ids
        .iter()
        .map(|&id| Group {
            id,
            badge: format!("b{id}"),
            ..Group::default()
        })
        .collect();
    let mut groups: Vec<&Group> = groups.iter().collect();
    polaris_game::room::packet::as_in_a_map(&mut groups);
    group_badges(&groups)
}

fn managed(which: i32) -> Guild {
    let badges = [
        "b001020",
        "b00102s01138",
        "b12034s120138t05117s00000",
        "",
        "b01010s12011",
        "x",
        "b001020s011380t99999s001001s002002s003003",
    ];
    let badge = badges[usize::try_from(which).unwrap()];
    let flags = [which % 2 == 0, which % 3 == 0, which % 4 == 3];
    guild(which + 1, badge, which % 5, flags)
}

/// Two invitations: one of the owner in the room of the group, and one that was wired.
fn invitations() -> [Invitation; 2] {
    [
        Invitation {
            id: 11,
            guild: 1,
            user: 8,
            inviter: 7,
            inviter_name: "Owner_ë".to_owned(),
            room: 41,
            since: NOW,
        },
        Invitation {
            id: 12,
            guild: 2,
            user: 8,
            inviter: 0,
            inviter_name: String::new(),
            room: 0,
            since: NOW - 90_000_000,
        },
    ]
}

/// The answer to what somebody did about an invitation, by its number, with what they are to the
/// group.
fn answer(deed: i32, role: i32) -> Result<Packet, WriteError> {
    let guild = guild(1, "b001020", 0, [true, false, false]);
    let tie = [None, Some(Tie::Member), Some(Tie::Admin), Some(Tie::Owner)];
    invitation::result(Report {
        invitation: 11,
        guild: 1,
        deed: [Deed::Accept, Deed::Reject, Deed::Cancel, Deed::RejectAll]
            [usize::try_from(deed).unwrap()],
        outcome: if deed == 0 {
            Outcome::Done
        } else {
            Outcome::InvitationGone
        },
        is_there: deed == 1,
        left: (deed != 2).then_some(5),
        group: (deed == 0).then(|| (&guild, tie[usize::try_from(role).unwrap()])),
    })
}

/// What is told of the groups that are popular or new. Which those are is the database's to say.
fn found(shelf: i32, chunk: i32, query: &str) -> Result<Packet, WriteError> {
    let named = |id: i32, name: &str, members: i32| Guild {
        name: name.to_owned(),
        members: 12 + members,
        ..guild(id, "b001020", (id - 1) % 3, [false; 3])
    };
    let row = |guild: Guild, tie, joined| Row {
        extra: if shelf == 4 {
            Extra::Joined(joined)
        } else {
            Extra::Made(guild.made)
        },
        guild,
        tie,
    };
    let (count, rows) = if shelf == 4 {
        let (zed, beta) = (named(5, "Zed", 0), named(1, "beta", 0));
        let ties = (Some(Tie::Member), Some(Tie::Owner));
        (103, vec![row(zed, ties.0, 12), row(beta, ties.1, 3)])
    } else {
        let (new, old) = (named(7, "_x", 2), named(3, "ÉTÉ", 2));
        (7, vec![row(new, None, 0), row(old, Some(Tie::Member), 0)])
    };
    let search = Search {
        request: 77,
        shelf,
        chunk,
        query: query.to_owned(),
        order: -1,
    };
    invitation::found(
        &Found {
            search: search.trimmed(),
            outcome: Outcome::Done,
            count,
            rows,
        },
        TIMEZONE,
    )
}

/// What is told about invitations.
fn of_invitations(what: &str) -> Option<Result<Packet, WriteError>> {
    let (first, second) = (
        guild(1, "b001020", 0, [true, false, false]),
        guild(2, "b003", 1, [false, true, false]),
    );
    let [asked, wired] = invitations();
    let gone = |asked: &Invitation, left| Withdrawn {
        id: asked.id,
        guild: asked.guild,
        user: asked.user,
        left,
    };
    Some(match what {
        "invitations" => invitation::count(4),
        "may ask 0" => invitation::settings(Outcome::Done, MayAsk::Friends),
        "may ask 1" => invitation::settings(Outcome::Nonsense, MayAsk::Close),
        "may ask 2" => invitation::settings(Outcome::Done, MayAsk::Nobody),
        "asked" => invitation::invited(&asked, &first, 3),
        "asked by nobody" => invitation::invited(&wired, &second, 1),
        "withdrawn" => invitation::withdrawn(gone(&asked, 2)),
        "withdrawn of unknown" => invitation::withdrawn(gone(&wired, -1)),
        "invited" => {
            let invited = [(asked, "Zoë", "hd-1"), (wired, "Bo", "hd-2")];
            let invited = invited.map(|(invitation, name, figure)| Invited {
                invitation,
                name: name.to_owned(),
                figure: figure.to_owned(),
            });
            let leaf = Leaf {
                page: 1,
                level: 4,
                query: "o".to_owned(),
            };
            packet::invited(&first, (&invited, 16), &leaf, true, TIMEZONE)
        }
        _ => {
            let (what, rest) = what.split_once(' ')?;
            match what {
                "sent" => {
                    let outcome = OUTCOMES.iter().find(|o| o.number().to_string() == rest);
                    invitation::sent(3, 8, *outcome?)
                }
                "answer" => {
                    let (deed, role) = rest.split_once('/')?;
                    answer(deed.parse().ok()?, role.parse().ok()?)
                }
                "found" => {
                    let [shelf, _, chunk, query] =
                        rest.splitn(4, '/').collect::<Vec<_>>().try_into().ok()?;
                    found(shelf.parse().ok()?, chunk.parse().ok()?, query)
                }
                _ => return None,
            }
        }
    })
}

/// What is told about somebody, or something, by its number.
fn numbered(what: &str, number: i32) -> Option<Result<Packet, WriteError>> {
    let (first, second) = (
        guild(1, "b001020", 0, [true, false, false]),
        guild(2, "b003", 1, [false, true, false]),
    );
    Some(match (what, number) {
        ("managed", _) => packet::managed(&managed(number)),
        ("bought", _) => packet::founded(&managed(number)),
        ("nothing", _) => info(0, usize::try_from(number).unwrap(), false),
        ("member", _) => packet::changed(1, &member(number)),
        ("join", _) => packet::not_joined(match number {
            0 => Unjoined::Full,
            1 => Unjoined::InTooMany,
            2 => Unjoined::Closed,
            3 => Unjoined::TooManyAsk,
            5 => Unjoined::TheyAreInTooMany,
            _ => Unjoined::TheyAreInTooManyForTheClub,
        }),
        ("missed", 0) => packet::not_let_in(3, Missed::Gone),
        ("missed", _) => packet::not_let_in(3, Missed::IsIn),
        ("refused", _) => packet::refused(match number {
            0 => Refusal::RoomIsTaken,
            1 => Refusal::Name,
            2 => Refusal::ForTheClub,
            _ => Refusal::InTooMany,
        }),
        ("furniture", 1) => packet::furniture(77, &first, true),
        ("furniture", _) => packet::furniture(77, &second, false),
        _ => return None,
    })
}

fn told(what: &str) -> Result<Packet, WriteError> {
    if let Some(told) = of_invitations(what) {
        return told;
    }
    let (first, second) = (
        guild(1, "b001020", 0, [true, false, false]),
        guild(2, "b003", 1, [false, true, false]),
    );
    let leaf = |page, level, query: &str| Leaf {
        page,
        level,
        query: query.to_owned(),
    };
    let candidate = |id, name: &str, has_right_holders| Candidate {
        id,
        name: name.to_owned(),
        has_right_holders,
    };
    let shown = [17, 3, 70000, 33, 1];
    let more = [5, 100, 101, 102, 103, 104, 105, 106, 107, 65537, 48, 16];
    match what {
        "parts" => packet::parts(&parts()),
        "rooms" => packet::rooms(
            10,
            &[candidate(9, "Nine", false), candidate(4, "Four & ë", true)],
        ),
        "no rooms" => packet::rooms(10, &[]),
        "list" => packet::listed(&[first, second], 2, &parts()),
        "no list" => packet::listed(&[], 0, &parts()),
        "members" => {
            let all: Vec<Member> = (0..5).map(member).collect();
            packet::members(&first, (&all, 47), &leaf(2, 1, "na"), true, TIMEZONE)
        }
        "no members" => packet::members(&second, (&[], 0), &leaf(0, 4, ""), false, TIMEZONE),
        "refresh" => packet::list_changed(1),
        "details" => packet::details_changed(3),
        "gone" => packet::gone(3),
        "remove" => packet::to_remove(7, 12),
        "shown" => favourite_group(6, Some(&second.shown())),
        "none shown" => favourite_group(6, None),
        "badges" => badges(&shown),
        "more badges" => badges(&[&shown[..], &more].concat()),
        "no badges" => badges(&[]),
        _ => {
            let (what, number) = what.split_once(' ').unwrap();
            if let Some((state, view)) = number.split_once('/') {
                return info(state.parse().unwrap(), view.parse().unwrap(), true);
            }
            numbered(what, number.parse().unwrap()).unwrap()
        }
    }
}

#[test]
#[ignore = "the emulator's answers are not beside the others yet"]
fn groups_are_told_of_as_by_the_emulator() {
    let golden = golden();
    let answers = golden.lines().filter(|line| !line.starts_with('#'));
    for answer in answers {
        let (what, theirs) = answer.split_once('\t').unwrap();
        // What somebody is to a group, and in which order they are listed, is the hotel's own test's.
        if what.starts_with("found") && !["found 4", "found 5"].iter().any(|s| what.starts_with(s))
            || what.starts_with("found") && what.contains("/-1/-1/")
        {
            continue;
        }
        if let Some(numbers) = what.strip_prefix("code ") {
            let numbers: Vec<i32> = numbers
                .trim_matches(['[', ']'])
                .split(", ")
                .map(|number| number.parse().unwrap())
                .collect();
            let ours = pieces(&numbers).map(|pieces| code(&pieces));
            assert_eq!(ours.as_deref().unwrap_or("null"), theirs, "{what}");
            continue;
        }
        assert_eq!(hex(&told(what).unwrap()), theirs, "{what}");
    }
}
