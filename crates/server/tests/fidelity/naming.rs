//! Names that somebody would like, held to the emulator's own classes.

use polaris_game::room::packet::renamed as seen_as;
use polaris_server::naming::packet::{checked, offer, renamed, sold};
use polaris_server::naming::{NamingCare, Sale, Verdict, is_written_well, measure};

fn number(written: &str) -> i32 {
    written.parse().unwrap()
}

fn text(written: &str) -> String {
    let digits = written.strip_prefix('.').unwrap();
    let pairs = (0..digits.len()).step_by(2);
    let bytes = pairs.map(|at| u8::from_str_radix(&digits[at..at + 2], 16).unwrap());
    String::from_utf8(bytes.collect()).unwrap()
}

/// What is said of a name in a hotel where Ada asks, somebody is called Taken and the filter knows one word.
fn judged(name: &str) -> Verdict {
    let small = name.to_lowercase();
    match measure(name) {
        Verdict::Free if ["ada", "taken"].contains(&small.as_str()) => Verdict::Taken,
        Verdict::Free if small.contains("bad") || !is_written_well(name) => Verdict::Unfit,
        verdict => verdict,
    }
}

#[test]
#[ignore = "namings.txt is made, and is still to be put into tests/golden by hand"]
fn names_are_judged_as_the_emulator_does() {
    let golden = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/namings.txt");
    let golden = std::env::var("POLARIS_NAMINGS_GOLDEN").unwrap_or_else(|_| golden.to_owned());
    let golden = std::fs::read_to_string(golden).unwrap();
    let price = |written: &str| Some(number(written)).filter(|price| *price >= 0);
    let mut held = 0;
    for line in golden.lines().filter(|line| !line.starts_with('#')) {
        let row: Vec<&str> = line.split('\t').collect();
        held += 1;
        match row[0] {
            "check" => {
                let name = text(row[1]);
                let verdict = judged(&name);
                let instead = match verdict {
                    Verdict::Taken => vec![format!("{name}7"); 4],
                    _ => Vec::new(),
                };
                let told = checked(verdict, &name, &instead).unwrap();
                assert_eq!(
                    (verdict == Verdict::Free, super::hex(&told).as_str()),
                    (row[2] == "1", row[3]),
                    "{line}"
                );
            }
            "days" => {
                let care = NamingCare {
                    price: Some(1),
                    pause: number(row[3]).into(),
                };
                let days = care.days_left(number(row[1]).into(), number(row[2]).into());
                assert_eq!(days, number(row[4]), "{line}");
            }
            "buy" => {
                let care = NamingCare {
                    price: price(row[1]),
                    pause: 30,
                };
                let [cost, money] = [1, 3].map(|at| number(row[at]));
                let sale = match care.refuses(row[4] == "1", number(row[2])) {
                    Some(why) => why,
                    None if money < cost => Sale::TooPoor,
                    None if row[5] == "0" => Sale::Failed,
                    None => Sale::Done,
                };
                let left = if sale == Sale::Done {
                    money - cost
                } else {
                    money
                };
                assert_eq!(
                    (sale as i32, left),
                    (number(row[6]), number(row[7])),
                    "{line}"
                );
                assert_eq!(super::hex(&sold(sale).unwrap()), row[8]);
            }
            "offer" => {
                let told = offer(price(row[1]), number(row[2]), row[3] == "1").unwrap();
                assert_eq!(super::hex(&told), row[4], "{line}");
            }
            "named" => {
                let name = text(row[1]);
                assert_eq!(super::hex(&renamed(&name).unwrap()), row[2]);
                assert_eq!(super::hex(&seen_as(77, 12, &name).unwrap()), row[3]);
            }
            other => panic!("nobody knows what {other} is"),
        }
    }
    assert!(held > 600, "{held}");
}
