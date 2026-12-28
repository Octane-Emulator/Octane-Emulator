//! Small things that have little to do with each other, held to the emulator's own answers.

use polaris_server::furniture::{Catalogue, Sort};
use polaris_server::sample;
use polaris_server::shop::StoredPage;
use polaris_server::shop::{Assortment, Shop, ShopCare, StoredOffer};
use polaris_server::sundry::packet::{self, Donated};
use polaris_server::sundry::quiz::{Quiz, Quizzes};
use polaris_server::sundry::{Discord, TakenBack, engraved, is_claim, values};

use super::hex;

fn text(field: &str) -> String {
    let digits = field.strip_prefix('.').unwrap().as_bytes();
    let byte = |pair: &[u8]| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap();
    String::from_utf8(digits.chunks(2).map(byte).collect()).unwrap()
}

fn short(hex: String) -> String {
    if hex.len() <= 300 {
        return hex;
    }
    let digest = hex.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |digest, byte| {
        (digest ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("#{digest:016x}")
}

fn numbers(list: &str, between: char) -> Vec<i32> {
    let numbers = list.split(between).filter(|number| !number.is_empty());
    numbers.map(|number| number.parse().unwrap()).collect()
}

fn catalogue(pieces: &str) -> Catalogue {
    let pieces = pieces.split(';').map(|piece| {
        let parts: Vec<&str> = piece.split(',').collect();
        let mut article = sample::article(parts[0].parse().unwrap());
        article.definition = std::sync::Arc::new(polaris_game::furniture::Definition {
            sprite: parts[1].parse().unwrap(),
            ..(*article.definition).clone()
        });
        article.sort = Sort::of(parts[2]);
        article
    });
    pieces.collect()
}

fn shop(pages: &str, offers: &str, catalogue: &Catalogue) -> Shop {
    let page = |id| StoredPage {
        id,
        parent: -1,
        layout: "default_3x3".to_owned(),
        ..StoredPage::default()
    };
    let offer = |line: &str| {
        let (rest, contents) = line.rsplit_once(',').unwrap();
        let [id, page, amount, credits, points, currency] = numbers(rest, ',')[..] else {
            panic!("{line}");
        };
        StoredOffer {
            id,
            page,
            amount,
            credits,
            points,
            currency,
            contents: contents.replace('+', ";"),
            ..StoredOffer::default()
        }
    };
    let assortment = Assortment {
        pages: numbers(pages, ',').into_iter().map(page).collect(),
        offers: offers.split(';').map(offer).collect(),
        ..Assortment::default()
    };
    Shop::new(assortment, catalogue, &ShopCare::default())
}

fn answered(quizzes: &mut Quizzes, row: &[&str]) -> String {
    let (now, user) = (row[1].parse().unwrap(), row[2].parse().unwrap());
    let quiz = Quiz::called(row[3]).unwrap();
    let given = numbers(row[4], ',');
    if row[0] == "quiz" {
        let mut drawn = given.into_iter();
        let asked = quizzes.begin(user, quiz, now, |_| drawn.next().unwrap());
        return hex(&packet::questions(quiz, &asked).unwrap());
    }
    quizzes
        .end(user, quiz, &given, now)
        .map_or_else(String::new, |wrong| {
            let prize = if wrong.is_empty() {
                quiz.achievement()
            } else {
                ""
            };
            format!("{prize}:{}", hex(&packet::wrong(quiz, &wrong).unwrap()))
        })
}

#[test]
#[ignore = "sundry.txt is made, and is still to be put into tests/golden by hand"]
fn small_things_are_as_the_emulator_has_them() {
    let path = std::env::var("POLARIS_SUNDRY_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/sundry.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let mut quizzes = Quizzes::default();
    let mut pieces = Catalogue::default();
    let mut seen = 0;
    for (number, line) in golden.lines().enumerate().skip(1) {
        let row: Vec<&str> = line.split('\t').collect();
        let answer = match row[0] {
            "pieces" => {
                pieces = catalogue(row[1]);
                continue;
            }
            "quiz" | "answers" => answered(&mut quizzes, &row),
            "values" => {
                let shop = shop(row[1], row[2], &pieces);
                let values = values(&shop, &pieces, 5);
                short(hex(&packet::values(&values, 5).unwrap()))
            }
            "name" => is_claim(&text(row[1])).to_string(),
            "back" => {
                let what = match row[2] {
                    "0" => TakenBack::Done(12),
                    "1" => TakenBack::Off,
                    _ => TakenBack::Nothing,
                };
                hex(&packet::taken_back(7, what).unwrap())
            }
            "discord" => {
                let switches: i32 = row[2].parse().unwrap();
                let is_on = |switch: i32| switches & switch != 0;
                let discord = Discord {
                    version: row[1].parse::<i32>().unwrap().max(0),
                    shows_user: is_on(1),
                    shares_activity: is_on(2),
                    hides_in_hidden_rooms: is_on(4),
                    lets_join: is_on(8),
                };
                hex(&packet::discord(&discord).unwrap())
            }
            "donated" => {
                let what = match row[1] {
                    "0" => Donated::Done,
                    "1" => Donated::Forbidden,
                    _ => Donated::Failed,
                };
                hex(&packet::donated(what).unwrap())
            }
            "poster" => {
                assert_eq!(engraved(row[1], &text(row[2])), text(row[3]), "{row:?}");
                seen += 1;
                continue;
            }
            // Those are for the tests with a database.
            _ => continue,
        };
        let there = row.last().unwrap();
        assert_eq!(&answer, there, "line {}: {row:?}", number + 1);
        seen += 1;
    }
    assert_eq!(seen, 400 + 40 + 9 + 3 + 16 + 3 + 27);
}
