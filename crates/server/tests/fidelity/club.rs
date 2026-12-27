//! What is told of the clubs and of codes, held to the emulator's own packets.

use std::sync::Arc;

use polaris_game::furniture::Definition;
use polaris_server::account::Account;
use polaris_server::chat::Bubbles;
use polaris_server::club::packet::{self, Occasion};
use polaris_server::club::payday::{Due, Payday};
use polaris_server::club::{ClubCare, Membership, Plan, Plans, Sort, Spell};
use polaris_server::furniture::{Article, Catalogue, Sort as ArticleSort};
use polaris_server::sample;
use polaris_server::shop::packet::Counter;
use polaris_server::shop::{Assortment, Shop, ShopCare, StoredOffer, StoredPage};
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

/// The gifts there are to choose from. The last number is where each is on the page.
fn gifts() -> (Shop, Catalogue) {
    let catalogue: Catalogue = [sample::article(1)].into_iter().collect();
    let offers = [
        (11, "first", "5", true, 3),
        (12, "second", "", false, 1),
        (13, "third", "31", true, 2),
        (14, "fourth", "x", true, 2),
        (15, "fifth", "1000", true, 9),
    ];
    let assortment = Assortment {
        pages: vec![StoredPage {
            id: 1,
            parent: -1,
            layout: "club_gift".to_owned(),
            min_rank: 1,
            is_visible: true,
            is_enabled: true,
            ..StoredPage::default()
        }],
        offers: offers
            .into_iter()
            .map(
                |(id, name, details, is_for_the_club, position)| StoredOffer {
                    id,
                    contents: "1".to_owned(),
                    page: 1,
                    name: name.to_owned(),
                    details: details.to_owned(),
                    is_for_the_club,
                    position,
                    amount: 1,
                    ..StoredOffer::default()
                },
            )
            .collect(),
        ..Assortment::default()
    };
    let shop = Shop::new(assortment, &catalogue, &ShopCare::default());
    (shop, catalogue)
}

fn told_of_gifts(who: usize) -> String {
    let (shop, catalogue) = gifts();
    let counter = Counter {
        shop: &shop,
        catalogue: &catalogue,
        care: &ShopCare::default(),
        bubbles: &Bubbles::default(),
        now: NOW,
    };
    let mut account = people().swap_remove(who);
    account.club_gifts = who.try_into().unwrap();
    hex(&packet::gifts(counter, &account).unwrap())
}

/// A gift, by its name, the letter of its sort, and what else there is to know of it.
fn gift(name: &str, letter: &str, details: &str) -> String {
    let plain = sample::article(1);
    let article = Article {
        definition: Arc::new(Definition {
            sprite: 77,
            name: name.to_owned(),
            ..(*plain.definition).clone()
        }),
        sort: ArticleSort::of(letter),
        details: details.to_owned(),
        ..plain
    };
    hex(&packet::gift_taken("Gift_ë", &[&article]).unwrap())
}

fn centre(who: usize, is_held: bool, percent: i32) -> String {
    let payday = Payday {
        is_held,
        next: Some(NOW + 12345),
        every: String::new(),
        question: String::new(),
        currency: String::new(),
        percent,
        for_staying: vec![(7, 5), (30, 10), (60, 15)],
        begins_anew: false,
        is_fetched: false,
    };
    let club = &people()[who].club;
    let due = if is_held && club.is_open {
        payday.due(club.since, 100, NOW)
    } else {
        Due::default()
    };
    hex(&packet::centre(club, &due, &payday, "UTC", NOW).unwrap())
}

fn answer(what: &str) -> String {
    if let Some(of) = what.strip_prefix("gift ") {
        let of: Vec<&str> = of.split('/').collect();
        return gift(of[0], of[1], of[2]);
    }
    if let Some(of) = what.strip_prefix("centre ") {
        let of: Vec<usize> = of.split('/').map(|of| of.parse().unwrap()).collect();
        return centre(of[0], of[1] == 1, of[2].try_into().unwrap());
    }
    if let Some(who) = what.strip_prefix("gifts ") {
        return told_of_gifts(who.trim_end_matches("/0/").parse().unwrap());
    }
    let told = match what {
        "wait 3" => packet::gifts_wait(3),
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
    assert_eq!(count, 218);
}
