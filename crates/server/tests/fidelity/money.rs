//! What is told of money, and what furniture is worth by its name, held to the emulator's own answers.

use polaris_server::purse::{Currency, MoneyCare, Purse, Worth, packet};

use super::hex;

/// The answers, which only somebody who works on the hotel can put beside the others.
fn golden() -> String {
    let path = std::env::var("POLARIS_MONEY_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/money.txt").into());
    std::fs::read_to_string(path).unwrap()
}

fn care(shown: &str) -> MoneyCare {
    let names = [("shell", 103), ("ducket", 0), ("diamond", 5), ("ghost", -2)];
    MoneyCare {
        shown: shown
            .trim_end_matches(';')
            .split(';')
            .map(str::to_owned)
            .collect(),
        names: names.map(|(name, number)| (name.to_owned(), number)).into(),
        ..MoneyCare::default()
    }
}

fn purse(credits: i32) -> Purse {
    let much = [(-1, credits), (0, 50), (5, 7), (103, i32::MAX)];
    Purse::new(much.map(|(currency, much)| (Currency::new(currency), much)))
}

fn answer(what: &str, about: &str) -> String {
    let packet = match what {
        "credits" => packet::credits(&purse(about.parse().unwrap())),
        "all" => packet::all(&purse(0), &care(about)).unwrap(),
        "changed" => {
            let numbers: Vec<i32> = about.split(' ').map(|n| n.parse().unwrap()).collect();
            let [now, by, currency] = numbers[..] else {
                panic!("three numbers, and not {about}");
            };
            let currency = Currency::new(currency);
            packet::changed(&Purse::new([(currency, now)]), currency, by)
        }
        "named" => {
            let worth = Worth::of(about, &care(""));
            return worth.map_or("-".to_owned(), |worth| {
                format!("{} {}", worth.currency.get(), worth.amount)
            });
        }
        other => panic!("nothing is told of {other}"),
    };
    hex(&packet.unwrap())
}

#[test]
#[ignore = "the emulator's answers are not beside the others yet"]
fn money_is_told_of_and_read_as_the_emulator_does() {
    let golden = golden();
    let lines = golden.lines().filter(|line| !line.starts_with('#'));
    let mut count = 0;
    for line in lines {
        let (what, expected) = line.split_once('\t').unwrap();
        let (what, about) = what.split_once(' ').unwrap();
        assert_eq!(answer(what, about), expected, "{what} {about}");
        count += 1;
    }
    assert_eq!(count, 32);
}
