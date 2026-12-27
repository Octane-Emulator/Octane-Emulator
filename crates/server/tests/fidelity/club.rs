//! What is told of the clubs and of codes, held to the emulator's own packets.

use polaris_server::account::Account;
use polaris_server::club::packet::{self, Occasion};
use polaris_server::club::{ClubCare, Membership, Plan, Plans, Sort, Spell};
use polaris_server::sample;
use polaris_server::voucher::packet as vouchers;

use super::hex;

const NOW: i64 = 1_790_000_000;
const DAY: i64 = 86_400;

/// The answers, which only somebody who works on the hotel can put beside the others.
fn golden() -> String {
    let path = std::env::var("POLARIS_CLUB_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/club.txt").into());
    std::fs::read_to_string(path).unwrap()
}

fn spell(since: i64, lasts: i64, is_open: bool) -> Spell {
    Spell {
        since: NOW - since,
        lasts,
        is_open,
    }
}

fn people() -> Vec<Account> {
    let one = |club: &[Spell], builders: &[Spell]| Account {
        club: Membership::of(club),
        builders: Membership::of(builders),
        ..sample::account(7)
    };
    let since_forty = |lasts| one(&[spell(40 * DAY, lasts, true)], &[]);
    vec![
        one(&[], &[]),
        one(&[spell(10 * DAY, 31 * DAY, true)], &[]),
        one(
            &[
                spell(100 * DAY, 40 * DAY + 5, false),
                spell(40 * DAY, 45 * DAY + 61, true),
            ],
            &[spell(DAY, 20 * DAY, true)],
        ),
        since_forty(40 * DAY + 3599),
        since_forty(40 * DAY),
        since_forty(47 * DAY + 100),
        since_forty(48 * DAY),
    ]
}

fn plans() -> Plans {
    let plan = |id, name: &str, days, (credits, points, currency), sort, is_a_deal| Plan {
        id,
        name: name.to_owned(),
        days,
        credits,
        points,
        currency,
        sort,
        is_a_deal,
        is_giftable: id == 1,
    };
    Plans::new(vec![
        plan(1, "HABBO_CLUB_1_MONTH", 31, (50, 50, 5), Sort::Vip, false),
        plan(2, "HABBO_CLUB_3_MONTHS", 93, (120, 0, 0), Sort::Club, false),
        plan(3, "loyal", 400, (0, 30, 5), Sort::Vip, false),
        plan(4, "loyal too", 10, (0, 30, 103), Sort::Club, false),
        plan(5, "builder", 31, (9, 0, 0), Sort::Builders, false),
        plan(6, "more", 600, (9, 0, 0), Sort::MoreFurniture, false),
        plan(16, "other deal", 31, (70, 7, 5), Sort::Vip, true),
        plan(23, "deal", 93, (60, 7, 5), Sort::Vip, true),
    ])
}

fn answer(what: &str) -> String {
    let told = match what {
        "taken" => vouchers::taken(),
        "unknown" => vouchers::unknown(),
        "failed" => vouchers::failed(),
        "enough" => vouchers::enough(),
        _ => {
            let (about, of) = what.split_once(' ').unwrap();
            let mut of = of.split('/');
            let who: usize = of.next().unwrap().parse().unwrap();
            let account = &people()[who];
            let care = ClubCare {
                deals_within: (of.next() == Some("1")).then_some(7),
                ..ClubCare::default()
            };
            let club = of.next().unwrap();
            let plans = plans();
            let standing = |club: &str, occasion| {
                packet::standing(account, club, occasion, &care, (NOW - 200, NOW))
            };
            let extension = match about {
                "standing" => return hex(&standing(club, Occasion::Any).unwrap()),
                "arrival" => return hex(&standing("HABBO_CLUB", Occasion::Arrival).unwrap()),
                "purchase" => return hex(&standing("HABBO_CLUB", Occasion::Purchase).unwrap()),
                "plans" => {
                    let window = club.parse().unwrap();
                    return hex(&packet::plans(&plans, window, account, &care, NOW).unwrap());
                }
                "deal" => plans
                    .deal()
                    .filter(|_| care.has_deal_for(&account.club, NOW)),
                "stay" => plans.extension(&care),
                other => panic!("nobody is told of {other}"),
            };
            let Some(extension) = extension else {
                return String::new();
            };
            packet::extension(extension, &account.club, NOW)
        }
    };
    hex(&told.unwrap())
}

#[test]
#[ignore = "the emulator's answers are not beside the others yet"]
fn the_club_tells_people_the_same() {
    let golden = golden();
    let mut count = 0;
    for line in golden.lines().filter(|line| !line.starts_with('#')) {
        let (what, expected) = line.split_once('\t').unwrap();
        assert_eq!(answer(what), expected, "{what}");
        count += 1;
    }
    assert_eq!(count, 172);
}
