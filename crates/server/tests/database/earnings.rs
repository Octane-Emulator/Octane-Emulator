//! The window in which people collect what they have earned, in the database.

use std::collections::HashMap;
use std::fmt::Write as _;

use polaris_protocol::Packet;
use polaris_server::club::{Bill, Club, Joining};
use polaris_server::earnings::{Category, Claimed, Earner, EarningsCare, Gain, Window, packet};
use polaris_server::house::Settings;
use polaris_server::lending::Allotment;
use polaris_server::pet::Fauna;
use polaris_server::purse::Currency;

use super::Fixture;

fn hex(packet: &Packet) -> String {
    let hex = packet.frame().iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").unwrap();
        text
    });
    if hex.len() <= 300 || std::env::var("POLARIS_EARNINGS_WHOLE").is_ok() {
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

/// What somebody has got, in the words of the recording.
fn given(claimed: &[Claimed]) -> Vec<String> {
    let mut given = Vec::new();
    let mut money = |currency: Currency, amount: i32| {
        given.push(format!("money={},{amount}", currency.get()));
    };
    let mut things = Vec::new();
    for claimed in claimed {
        match &claimed.gain {
            Some(Gain::Prize(receipt, _)) => {
                for (currency, amount, _) in &receipt.paid {
                    money(*currency, *amount);
                }
                things.extend(
                    receipt
                        .badges
                        .iter()
                        .map(|badge| format!("badge={}", written(&badge.code))),
                );
                things.extend(
                    receipt
                        .furniture
                        .iter()
                        .map(|item| format!("item={}", item.article)),
                );
            }
            Some(Gain::Paydays(payments)) => {
                for payment in payments {
                    if let Some((currency, _)) = &payment.booked {
                        money(*currency, payment.amount);
                    }
                }
            }
            Some(Gain::Wired(credits, _)) => money(Currency::CREDITS, *credits),
            // Where the emulator pays for it was stood in for.
            Some(Gain::Sold(..)) | None => {}
        }
    }
    given.append(&mut things);
    given
}

const CLUB: &str = "SELECT COALESCE(SUM(duration), 0) FROM users_subscriptions WHERE user_id = 1";

struct Desk<'a> {
    hotel: &'a Fixture,
    care: EarningsCare,
    /// Which offer they have sold, for how much.
    offer: i32,
    sold: i32,
    currency: Currency,
}

impl Desk<'_> {
    fn open<'a>(hotel: &'a Fixture, number: i32, row: &[&str]) -> Desk<'a> {
        hotel.run(&text(row[1]));
        hotel.run("DELETE FROM marketplace_items;\nDELETE FROM users_subscriptions;");
        let sold: i32 = row[3].parse().unwrap();
        if sold > 0 {
            hotel.run(&format!(
                "INSERT INTO marketplace_items (id, item_id, user_id, price, timestamp, state) \
                 VALUES ({number}, {number}, 1, {sold}, 0, 2);"
            ));
        }
        let settings = text(row[2]);
        let settings = settings.split(';').filter_map(|line| line.split_once('='));
        let settings: HashMap<String, String> = settings
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        let currency = row[4].parse().unwrap();
        Desk {
            hotel,
            offer: number,
            care: polaris_server::house::House::new(&Settings::new(settings))
                .earnings
                .as_ref()
                .clone(),
            sold,
            currency: if currency == 0 {
                Currency::CREDITS
            } else {
                Currency::new(currency)
            },
        }
    }

    fn answer(&mut self, row: &[&str]) -> (String, String) {
        let number = |column: usize| row[column].parse::<i32>().unwrap();
        let now = i64::from(number(2));
        let mut window = Window {
            store: &self.hotel.store,
            care: &self.care,
            fauna: &Fauna::default(),
            earner: Earner {
                user: 1,
                score: number(3),
                level: number(4),
                sold: (
                    if self.sold > 0 {
                        vec![self.offer]
                    } else {
                        vec![]
                    },
                    self.sold,
                ),
                currency: self.currency,
                pieces: vec![5, 6],
            },
            joining: Joining {
                user: 1,
                payer: 1,
                club: Club::Habbo,
                bill: Bill {
                    days: 1,
                    seconds: 86_400,
                    credits: 0,
                    points: 0,
                    currency: Currency::CREDITS,
                },
                is_spared: (true, true),
                limits: None,
                allotment: Allotment::default(),
                counts_from: now,
                now,
            },
            now,
        };
        self.hotel.run("DELETE FROM users_subscriptions;");
        let claimed = match row[1] {
            "look" => {
                let window = packet::window(&window.entries()).unwrap();
                return (String::new(), hex(&window));
            }
            "all" => window.claim_all(),
            name => vec![
                Category::called(&text(name))
                    .map_or_else(Claimed::unknown, |category| window.claim(category)),
            ],
        };
        let mut given = given(&claimed);
        if window.earner.sold.1 != self.sold {
            given.push(format!("money={},{}", self.currency.get(), self.sold));
            self.sold = 0;
        }
        let club = self.hotel.ask(CLUB);
        if club != "0" {
            given.push(format!("club={club}"));
        }
        given.sort_unstable();
        (given.join(";"), hex(&packet::claimed(&claimed).unwrap()))
    }
}

#[test]
#[ignore = "earnings.txt is made, and is still to be put into tests/golden by hand"]
fn what_people_have_earned_is_as_the_emulator_has_it() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    let path = std::env::var("POLARIS_EARNINGS_GOLDEN")
        .unwrap_or_else(|_| "tests/golden/earnings.txt".to_owned());
    let golden = std::fs::read_to_string(path).unwrap();
    hotel.run(
        "INSERT INTO users (id, username, password, account_created, ip_register, ip_current, mail) \
         VALUES (1, 'user-1', '', 0, '', '', '');",
    );
    let mut desk = None;
    let mut seen = 0;
    for (number, line) in golden.lines().enumerate().skip(1) {
        let row: Vec<&str> = line.split('\t').collect();
        match row[0] {
            "hotel" => desk = Some(Desk::open(&hotel, i32::try_from(number).unwrap(), &row)),
            "news" => {
                let category = Category::called(row[1]).unwrap();
                assert_eq!(hex(&packet::news(category).unwrap()), row[2]);
                seen += 1;
            }
            _ => {
                let (given, told) = desk.as_mut().unwrap().answer(&row);
                // Days in the club are one stay here, and as many calls there as there were rows.
                let (club, there): (Vec<&str>, Vec<&str>) = row[5]
                    .split(';')
                    .partition(|line| line.starts_with("club="));
                let club = club.iter().map(|line| line[5..].parse::<i64>().unwrap());
                // It ends when the last second there is to write down does.
                let longest = i64::from(i32::MAX) - row[2].parse::<i64>().unwrap();
                let club = club.sum::<i64>().min(longest);
                let mut there: Vec<String> = there.into_iter().map(str::to_owned).collect();
                if club > 0 {
                    there.push(format!("club={club}"));
                }
                there.sort_unstable();
                let there = there.join(";");
                assert_eq!(
                    (given, told),
                    (there.trim_start_matches(';').to_owned(), row[6].to_owned()),
                    "line {}: {row:?}",
                    number + 1
                );
                seen += 1;
            }
        }
    }
    assert_eq!(seen, 60 * 14 + 12);
}
