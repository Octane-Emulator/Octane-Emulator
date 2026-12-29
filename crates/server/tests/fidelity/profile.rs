//! What is said of people in the window about them, and how they like their client, held to the emulator's own classes.

use polaris_game::room::profile::{Backdrop, NameStyle};
use polaris_protocol::Header;
use polaris_server::account::Preferences;
use polaris_server::account::packet::preferences;
use polaris_server::guild::badge::{Part as GuildPart, PartKind, Parts};
use polaris_server::guild::forum::Rules;
use polaris_server::guild::{Guild, Openness};
use polaris_server::profile::packet::{Viewer, bonds, portrait};
use polaris_server::profile::{
    Bond, Chooser, Flourish, Gallery, Part, Portrait, ProfileCare, Reserve, Seen, Setting, settle,
    stood,
};
use polaris_server::sample;
use polaris_server::session::{ProfileRequest, Request, WiredRequest};

const NOW: i64 = 1_790_000_000;

fn number(written: &str) -> i32 {
    written.parse().unwrap()
}

fn numbers<const N: usize>(written: &str) -> [i32; N] {
    let numbers: Vec<i32> = written.split(',').map(number).collect();
    numbers.try_into().unwrap()
}

fn bytes(written: &str) -> Vec<u8> {
    let pairs = (0..written.len()).step_by(2);
    pairs
        .map(|at| u8::from_str_radix(&written[at..at + 2], 16).unwrap())
        .collect()
}

fn text(written: &str) -> String {
    String::from_utf8(bytes(written.strip_prefix('.').unwrap())).unwrap()
}

fn each(written: &str) -> impl Iterator<Item = &str> {
    written.split(';').filter(|part| *part != "-")
}

fn is(written: &str) -> bool {
    written == "1"
}

fn care(written: &str) -> ProfileCare {
    let [has_pictures, has_banners, has_colours] = [0, 1, 2].map(|at| is(&written[at..=at]));
    ProfileCare {
        has_pictures,
        has_banners,
        has_colours,
    }
}

fn parts() -> Parts {
    let kinds = [
        (PartKind::SymbolColour, "SYMBOL_COLOR"),
        (PartKind::BackgroundColour, "BACKGROUND_COLOR"),
    ];
    let part = |(kind, name)| {
        [17, 3, 1, 33].map(|id| GuildPart {
            kind,
            id,
            first: format!("{name}_{id}"),
            second: String::new(),
        })
    };
    kinds.into_iter().flat_map(part).collect()
}

fn guild(written: &str) -> Guild {
    let [id, first, second] = numbers(written);
    Guild {
        id,
        room: 40 + id,
        room_name: String::new(),
        name: format!("Group ë{id}"),
        description: String::new(),
        openness: Openness::numbered(0).unwrap(),
        owner: 100 + id,
        owner_name: String::new(),
        colours: (first, second),
        badge: format!("b00{id}"),
        made: 0,
        members_decorate: false,
        has_forum: id % 2 == 0,
        rules: Rules::default(),
        room_owner: 7,
        members_invite: false,
        members: 1,
        asking: 0,
    }
}

fn setting(numbers: [i32; 7], pose: [i32; 3]) -> Setting {
    let [background, stand, overlay, card, border, banner, accent] = numbers;
    Setting {
        backdrop: Backdrop {
            background,
            stand,
            overlay,
            card,
            border,
        },
        flourish: Flourish { banner, accent },
        pose: stood(pose),
    }
}

fn shown(row: &[&str]) -> String {
    let is_there = is(row[0]);
    let texts = |written: &str| written.split(';').map(text).collect::<Vec<_>>();
    let style = texts(row[16]);
    let mut pictures = texts(row[15]);
    let mixture = pictures.pop().unwrap();
    let mut guilds: Vec<Guild> = each(row[17]).map(guild).collect();
    if is_there {
        guilds.reverse();
    }
    let who = Portrait {
        id: 1,
        name: "Ada ë".to_owned(),
        figure: "hd-1".to_owned(),
        motto: "<hi>".to_owned(),
        joined: number(row[12]).into(),
        score: number(row[7]),
        is_hidden: is(row[1]),
        friends: number(row[8]),
        is_asked: is(row[6]),
        seen: match (is_there, is(row[2])) {
            (false, _) => Seen::Away,
            (true, false) => Seen::Here,
            (true, true) => Seen::Hidden,
        },
        guilds,
        shown_guild: is_there.then(|| number(row[10])),
        last_here: number(row[11]).into(),
        setting: setting(numbers(row[13]), numbers(row[14])),
        name_style: NameStyle {
            icon: style[0].clone(),
            prefix: style[1].clone(),
            prefix_colour: style[2].clone(),
            prefix_icon: style[3].clone(),
            prefix_effect: style[4].clone(),
            prefix_font: style[5].clone(),
            order: style[6].clone(),
        },
        badges: number(row[9]),
        pictures: pictures.try_into().unwrap(),
        mixture,
    };
    let viewer = Viewer {
        is_self: is(row[3]),
        sees_all: is(row[4]),
        is_friend: is(row[5]),
    };
    let clock = (NOW, "Europe/Amsterdam");
    super::hex(&portrait(&who, viewer, care(row[18]), &parts(), clock).unwrap())
}

fn gallery(written: &str) -> Gallery {
    Gallery::new(each(written).map(|part| {
        let (name, rest) = part.split_once(',').unwrap();
        let [number, rank, club, ambassador] = numbers(rest);
        let reserve = Reserve {
            rank,
            is_for_club: club == 1,
            is_for_ambassadors: ambassador == 1,
        };
        ((Part::named(name).unwrap(), number), reserve)
    }))
}

fn asked(header: u16, body: &str) -> ProfileRequest {
    match Request::read(Header::new(header), &bytes(body)) {
        Ok(Some(Request::Profile(request))) => request,
        other => panic!("{header} {body} is {other:?}"),
    }
}

fn picked(row: &[&str], gallery: &Gallery) -> [i32; 10] {
    let had = numbers::<10>(row[4]);
    let (parts, pose) = had.split_at(7);
    let ProfileRequest::Pick(choice) = asked(1031, row[5]) else {
        panic!("{row:?} picks nothing");
    };
    let chooser = Chooser {
        rank: number(row[1]),
        is_in_club: is(row[2]),
        is_ambassador: is(row[3]),
    };
    let had = setting(parts.try_into().unwrap(), pose.try_into().unwrap());
    let has = settle(choice, had, gallery, chooser, care(row[0]));
    assert_eq!(has != had, is(row[6]), "{row:?}");
    let backdrop = has.backdrop;
    [
        backdrop.background,
        backdrop.stand,
        backdrop.overlay,
        backdrop.card,
        backdrop.border,
        has.flourish.banner,
        has.flourish.accent,
        has.pose.direction,
        has.pose.offset_x,
        has.pose.offset_y,
    ]
}

#[test]
#[ignore = "portraits.txt is of an older emulator, and a newer one is still to be put there by hand"]
fn people_are_told_of_as_the_emulator_does() {
    let golden = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/portraits.txt");
    let golden = std::env::var("POLARIS_PORTRAITS_GOLDEN").unwrap_or_else(|_| golden.to_owned());
    let golden = std::fs::read_to_string(golden).unwrap();
    let mut there_is = Gallery::default();
    let mut account = sample::account(1);
    let mut held = 0;
    for line in golden.lines().filter(|line| !line.starts_with('#')) {
        let row: Vec<&str> = line.split('\t').collect();
        held += 1;
        match row[0] {
            "portrait" => assert_eq!(shown(&row[1..]), row[20], "{line}"),
            "bonds" => {
                let bond = |written: &str| {
                    let [relation, friend] = numbers(written);
                    Bond {
                        relation,
                        friend,
                        name: format!("Bo {friend}"),
                        figure: format!("hd-{friend}"),
                    }
                };
                let felt: Vec<Bond> = each(row[2]).map(bond).collect();
                let told = bonds(number(row[1]), &felt, |_| 0).unwrap();
                assert_eq!(super::hex(&told), row[3], "{line}");
            }
            "gallery" => there_is = gallery(row[1]),
            "pick" => assert_eq!(
                picked(&row[1..], &there_is),
                numbers::<10>(row[8]),
                "{line}"
            ),
            "start" => {
                account.preferences = Preferences::default();
                assert_eq!(super::hex(&preferences(&account).unwrap()), row[1]);
            }
            "prefer" => {
                let body = row[2].strip_prefix('.').unwrap();
                let likes = &mut account.preferences;
                match Request::read(Header::new(row[1].parse().unwrap()), &bytes(body)) {
                    Ok(Some(Request::Profile(ProfileRequest::Prefer(one)))) => one.settle(likes),
                    Ok(Some(Request::Wired(WiredRequest::KeepMenu(menu)))) => {
                        likes.no_wired_whispers = menu.mutes_whispers;
                        likes.wired_menu = menu.text();
                    }
                    other => panic!("{line} is {other:?}"),
                }
                assert_eq!(
                    super::hex(&preferences(&account).unwrap()),
                    row[3],
                    "{line}"
                );
            }
            other => panic!("nobody knows what {other} is"),
        }
    }
    assert!(held > 4_000, "{held}");
}
