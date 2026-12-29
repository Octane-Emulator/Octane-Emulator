//! What is told of friends, held to the emulator's own packets.

use polaris_game::room::profile::Gender;
use polaris_protocol::{Packet, WriteError};
use polaris_server::friend::letter::{
    Conversation, HABBICON, Letter, Page, Read, TEXT, Undelivered, Unsent,
};
use polaris_server::friend::packet::{self, Limits, Lost, News, Shown};
use polaris_server::friend::post::{self, Delivery};
use polaris_server::friend::{Asker, Friend, Heading, Obstacle, Person};
use polaris_server::navigator::packet::meeting_place;

use super::hex;

/// The answers, which only somebody who works on the hotel can put beside the others.
fn golden() -> String {
    let path = std::env::var("POLARIS_FRIENDS_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/friends.txt").into()
    });
    std::fs::read_to_string(path).unwrap()
}

fn friend(id: i32, name: &str, figure: &str) -> Friend {
    Friend {
        id,
        name: name.to_owned(),
        gender: Gender::Male,
        figure: figure.to_owned(),
        motto: String::new(),
        relation: 0,
        heading: 0,
    }
}

fn ada() -> Friend {
    Friend {
        gender: Gender::Female,
        motto: "héllo".to_owned(),
        relation: 3,
        heading: 4,
        ..friend(2, "Ada", "hd-2")
    }
}

const fn shown(friend: &Friend, is_in: bool, is_in_room: bool) -> Shown<'_> {
    Shown {
        friend,
        is_in,
        is_in_room,
    }
}

fn headings() -> [Heading; 2] {
    [(4, "Wörk"), (9, "")].map(|(id, name)| Heading {
        id,
        name: name.to_owned(),
    })
}

const fn limits(own: i32) -> Limits {
    Limits {
        own,
        normal: if own > 300 { own } else { 300 },
        in_club: 1100,
    }
}

/// Every friend there is of this many, and of long lists only how each packet begins.
fn many(size: usize) -> String {
    let ada = ada();
    let others: Vec<Friend> = (0..size)
        .map(|id| friend(i32::try_from(id).unwrap(), "", ""))
        .collect();
    let shown: Vec<Shown<'_>> = if size > 1 {
        others
            .iter()
            .map(|other| shown(other, false, false))
            .collect()
    } else {
        [shown(&ada, true, true)][..size].to_vec()
    };
    let packets = packet::friends(&shown).into_iter().map(|packet| {
        let frame = hex(&packet.unwrap());
        frame[..if size > 1 { 36 } else { frame.len() }].to_owned()
    });
    packets.collect::<Vec<_>>().join(",")
}

fn obstacle(number: i32) -> Obstacle {
    [
        Obstacle::OwnListFull,
        Obstacle::TheirListFull,
        Obstacle::NotAccepting,
        Obstacle::NobodyThere,
        Obstacle::BlockedByThem,
        Obstacle::BlockedByYou,
    ]
    .into_iter()
    .find(|&why| why as i32 == number)
    .unwrap()
}

fn found() -> Result<Packet, WriteError> {
    let (staff, bo, ada) = (
        friend(-1, "Staff Chat", "ADM"),
        friend(3, "Bo", "hd-3"),
        ada(),
    );
    let friends = [
        shown(&staff, true, false),
        shown(&bo, false, false),
        shown(&ada, true, true),
    ];
    let people = [
        (5, "adam", true),
        (6, "ADA2", false),
        (2, "Ada", true),
        (8, "Adä", true),
        (9, "adab", false),
    ];
    let people = people.map(|(id, name, is_in)| {
        let person = Person {
            id,
            name: name.to_owned(),
            figure: format!("hd-{id}"),
        };
        (person, is_in)
    });
    let people: Vec<(&Person, bool)> = people.iter().map(|(who, is_in)| (who, *is_in)).collect();
    packet::found(&friends, &people)
}

fn answer(what: &str) -> Option<Result<Packet, WriteError>> {
    let (ada, bo, headings) = (ada(), friend(3, "Bo", "hd-3"), headings());
    let (ada, bo) = (shown(&ada, true, true), shown(&bo, false, true));
    let number = what.rsplit(' ').next().and_then(|last| last.parse().ok());
    if let Some(number) = number {
        let lost = [
            Lost::NoFriend,
            Lost::Away,
            Lost::NowhereYet,
            Lost::Unwilling,
        ];
        return match what.rsplit_once(' ')?.0 {
            "obstacle" => Some(packet::obstacle(obstacle(number))),
            "cannot follow" => Some(packet::cannot_follow(
                lost[usize::try_from(number).unwrap()],
            )),
            _ => letters(what),
        };
    }
    Some(match what {
        "limits" => packet::limits(Some(limits(200)), &headings),
        "limits of a rank" => packet::limits(Some(limits(500)), &[]),
        "no limit" => packet::limits(None, &[]),
        "changed" => packet::changed(&headings, News::Changed, &[ada, bo]),
        "added" => packet::changed(&[], News::Added, &[bo]),
        "headings" => packet::changed(&headings, News::Changed, &[]),
        "removed" => packet::removed(&[2, 9]),
        "asks" => packet::asks(7, "Zoë", "hd-7"),
        "askers" => packet::askers(&[(2, "Ada", "hd-2"), (3, "Bo", "hd-3")].map(
            |(id, name, figure)| Asker {
                id,
                name: name.to_owned(),
                figure: figure.to_owned(),
            },
        )),
        "obstacles" => packet::obstacles(&[(9, obstacle(4)), (2, obstacle(1))]),
        "no meeting place" => meeting_place(false),
        "a meeting place" => meeting_place(true),
        "found" => found(),
        _ => return letters(what),
    })
}

fn letters(what: &str) -> Option<Result<Packet, WriteError>> {
    let letter = |id, from, kind, text: &str, extra: &str, at| Letter {
        id,
        conversation: 5,
        from,
        kind,
        text: text.to_owned(),
        extra: extra.to_owned(),
        at,
    };
    let first = letter(31, 2, TEXT, "hï", "", 900);
    let second = letter(32, 7, HABBICON, "12", "x", 901);
    let ada = Conversation {
        id: 5,
        is_group: false,
        with: 2,
        name: "Ada".to_owned(),
        last: 32,
        unread: 1,
        at: 901,
    };
    let group = Conversation {
        id: 6,
        is_group: true,
        with: 0,
        name: String::new(),
        last: 0,
        unread: 0,
        at: 5,
    };
    let read = Read {
        conversation: 5,
        letter: 32,
        members: Vec::new(),
    };
    Some(match what {
        "written" => post::written(2, "hï", Delivery::Now),
        "written before" => post::written(2, "hi", Delivery::Late(60)),
        "kept for them" => post::kept_for(2),
        "not written 4" => post::undelivered(Undelivered::Muted, 2, "hï"),
        "not written 6" => post::undelivered(Undelivered::NoFriend, 2, "hï"),
        "not written 10" => post::undelivered(Undelivered::TooFast, 2, "hï"),
        "invited" => post::invited(2, "come"),
        "not invited" => post::not_invited(&[3, 2]),
        "has read" => post::has_read(2),
        "types" => post::types(2, true),
        "types no more" => post::types(2, false),
        "conversations" => post::conversations(&[ada, group]),
        "history" => post::page(
            5,
            &Page {
                letters: vec![first, second],
                has_more: true,
            },
        ),
        "noted" => post::noted(77, &first),
        "worded" => post::worded(2, "bad", "b*d", 1_000),
        "message" => post::letter(&second),
        "not noted" => post::unsent(77, Unsent::NotAllowed),
        "read up to" => post::read_up_to(7, &read),
        _ => return None,
    })
}

#[test]
#[ignore = "tests/golden/friends.txt is still to be put there"]
fn friends_are_told_of_as_they_are_there() {
    let golden = golden();
    let mut seen = 0;
    for line in golden.lines().filter(|line| !line.starts_with('#')) {
        let (what, frame) = line.split_once('\t').unwrap();
        let ours = if let Some(size) = what.strip_prefix("friends ") {
            many(size.parse().unwrap())
        } else {
            let answer = answer(what).unwrap_or_else(|| panic!("{what}"));
            hex(&answer.unwrap())
        };
        assert_eq!(ours, frame, "{what}");
        seen += 1;
    }
    assert_eq!(seen, 46);
}
