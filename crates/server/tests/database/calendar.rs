//! Calendars with a door for each day, in the database.

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use polaris_protocol::Packet;
use polaris_server::calendar::packet::{self, Eyes};
use polaris_server::calendar::records::{CalendarRecords as _, Opening};
use polaris_server::calendar::{CalendarCare, Campaign, Opened, Reward};
use polaris_server::furniture::Catalogue;
use polaris_server::pet::Fauna;
use polaris_server::sample;

use super::Fixture;

fn hex(packet: &Packet) -> String {
    let hex = packet.frame().iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").unwrap();
        text
    });
    if hex.len() <= 300 {
        return hex;
    }
    let digest = hex.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |digest, byte| {
        (digest ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("#{digest:016x}")
}

fn text(field: &str) -> String {
    let digits = field.strip_prefix('.').unwrap().as_bytes();
    let byte = |pair: &[u8]| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap();
    String::from_utf8(digits.chunks(2).map(byte).collect()).unwrap()
}

fn written(text: &str) -> String {
    text.bytes().fold(".".to_owned(), |mut hex, byte| {
        write!(hex, "{byte:02x}").unwrap();
        hex
    })
}

fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    i64::try_from(since.as_secs()).unwrap()
}

fn furniture() -> Catalogue {
    let named = |id, name: &str| {
        let mut article = sample::article(id);
        name.clone_into(&mut Arc::make_mut(&mut article.definition).name);
        article
    };
    [named(5, "chair"), named(6, "täble")].into_iter().collect()
}

/// What somebody is given, in the emulator's order.
fn given(reward: &Reward, times: f64) -> Vec<String> {
    let mut given = Vec::new();
    let duckets = if reward.duckets > 0 {
        reward.duckets_for(times)
    } else {
        0
    };
    let money = [
        (-1, reward.credits),
        (0, duckets),
        (reward.currency, reward.points),
    ];
    let money = money.iter().filter(|(_, amount)| *amount > 0);
    given.extend(money.map(|(currency, amount)| format!("money={currency},{amount}")));
    if !reward.badge.is_empty() {
        given.push(format!("badge={}", written(&reward.badge)));
    }
    if let Some(club) = reward.club.as_deref().filter(|club| !club.is_empty()) {
        given.push(format!("club={club},{}", reward.club_days * 86_400));
    }
    if [5, 6].contains(&reward.item) {
        given.push(format!("item={}", reward.item));
    }
    given
}

struct Desk<'a> {
    hotel: &'a Fixture,
    catalogue: &'a Catalogue,
    campaigns: Vec<Campaign>,
    in_club: f64,
    at: i64,
}

impl Desk<'_> {
    fn answer(&self, row: &[&str], number: i64) -> Vec<String> {
        let (name, day) = (text(row[1]), row[2].parse::<i32>().unwrap());
        let is = |column: usize| row[column] == "1";
        let care = CalendarCare {
            is_on: is(4),
            campaign: text(row[5]),
            ..CalendarCare::default()
        };
        let eyes = |is_in_club| Eyes {
            catalogue: self.catalogue,
            times: if is_in_club { self.in_club } else { 1.0 },
        };
        let campaign = self.campaigns.iter().find(|other| other.name == name);
        let calendar = |campaign: &Campaign| {
            let opened = self.hotel.store.opened_doors(1, campaign.id).unwrap();
            let packet = packet::calendar(campaign, &opened, eyes(is(8)), self.at).unwrap();
            campaign.is_on(self.at).then(|| hex(&packet))
        };
        if row[0] == "show" {
            return campaign.and_then(calendar).into_iter().collect();
        }
        let campaign = campaign.filter(|campaign| care.opens(&campaign.name, is(6)));
        let shut = || {
            let shut = hex(&packet::door(None, eyes(is(8))).unwrap());
            let calendar = campaign.and_then(calendar);
            [Some(shut), calendar].into_iter().flatten().collect()
        };
        // Which of several there is behind it was a matter of chance there.
        let chosen = |chance| {
            campaign?.behind(day, self.at, is(3) && is(7), |many| {
                usize::min(chance, many - 1)
            })
        };
        let rewards = (0..20).filter_map(chosen);
        let mut rewards = rewards.filter(|reward| row[9] == reward.id.to_string());
        let any = chosen(0);
        let Some((campaign, any)) = campaign.zip(any) else {
            return shut();
        };
        let reward = rewards.next().unwrap_or(any);
        let opening = Opening {
            user: 1,
            campaign: campaign.id,
            door: Opened {
                day,
                reward: reward.id,
            },
            goods: Vec::new(),
            pay: Vec::new(),
            club: None,
            // One after the other, so that they are told of in that order.
            now: self.at + number,
        };
        let found = self.hotel.store.open_door(&opening, &Fauna::default());
        if found.unwrap().is_none() {
            return shut();
        }
        let mut answers = vec![hex(&packet::door(Some(reward), eyes(is(8))).unwrap())];
        answers.extend(given(reward, eyes(is(8)).times));
        let joins = reward.club.as_deref() == Some("HABBO_CLUB") && reward.club_days > 0;
        let bubbles = packet::bubbles(reward, eyes(is(8) || joins)).unwrap();
        answers.extend(bubbles.iter().map(hex));
        answers
    }
}

#[test]
#[ignore = "calendar.txt is made, and is still to be put into tests/golden by hand"]
fn calendars_are_as_the_emulator_has_them() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    let path = std::env::var("POLARIS_CALENDAR_GOLDEN")
        .unwrap_or_else(|_| "tests/golden/calendar.txt".to_owned());
    let golden = std::fs::read_to_string(path).unwrap();
    // A hotel that has run for years does not let anybody have the same reward twice. The answers are of one that does.
    hotel.run(
        "ALTER TABLE calendar_rewards_claimed DROP KEY IF EXISTS uniq_crc_user_campaign_reward",
    );
    let catalogue = furniture();
    let mut desk = None;
    let mut seen = 0;
    for (number, line) in golden.lines().enumerate().skip(1) {
        let row: Vec<&str> = line.split('\t').collect();
        match row[0] {
            "hotel" => {
                let at = now();
                hotel.run(&text(row[1]).replace("NOW", &at.to_string()));
                desk = Some(Desk {
                    hotel: &hotel,
                    catalogue: &catalogue,
                    campaigns: hotel.store.campaigns().unwrap(),
                    in_club: row[2].parse().unwrap(),
                    at,
                });
            }
            "offer" => {
                let care = CalendarCare {
                    offers: text(row[1]),
                    ..CalendarCare::default()
                };
                let offer = care.offer(row[2].parse().unwrap()).unwrap_or(0);
                assert_eq!(offer.to_string(), row[3], "line {number}: {}", care.offers);
                seen += 1;
            }
            _ => {
                let answer = desk
                    .as_ref()
                    .unwrap()
                    .answer(&row, i64::try_from(number).unwrap())
                    .join(";");
                assert_eq!(answer, row[10], "line {}: {row:?}", number + 1);
                seen += 1;
            }
        }
    }
    assert_eq!(seen, 70 * 25 + 120);
}
