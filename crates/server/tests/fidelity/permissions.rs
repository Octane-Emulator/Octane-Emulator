//! Why somebody may do something, held to what the emulator says of it.

use polaris_server::account::{Grant, Rank};
use polaris_server::permission::{Deed, Own, duration, end, explained, line, until};

const UTC: &str = "UTC";

fn grant(value: &str) -> Grant {
    polaris_server::permission::grant(value).unwrap()
}

#[test]
#[ignore = "perms.txt is made, and is still to be put into tests/golden by hand"]
fn permissions_are_told_of_as_the_emulator_does() {
    let path = std::env::var("POLARIS_PERMS_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/perms.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let number = |text: &str| -> i64 { text.parse().unwrap() };
    let mut count = 0;
    for row in golden.lines() {
        let row: Vec<&str> = row.split('\t').collect();
        match row[..] {
            ["time", typed, seconds] => {
                // They have -1 for what is no time, and take less than nothing as that as well.
                let ours = duration(typed).filter(|&ours| ours >= 0).unwrap_or(-1);
                assert_eq!(ours, number(seconds).max(-1), "{typed}");
            }
            ["end", now, lasts, over] => {
                assert_eq!(end(number(now), number(lasts)), number(over));
            }
            ["until", at, told] => assert_eq!(until(number(at), UTC), told),
            ["rank", value, known, here, told] => {
                check(&[value, known, here], None, told);
            }
            ["own", value, known, here, own, at, reason, by, told] => {
                let own = Own {
                    key: "acc_x".to_owned(),
                    grant: grant(own),
                    until: number(at),
                    reason: reason.to_owned(),
                    by: by.to_owned(),
                };
                check(&[value, known, here], Some(&own), told);
            }
            [
                "deed",
                at,
                by,
                kind,
                target,
                subject,
                before,
                after,
                via,
                told,
            ] => {
                let deed = Deed {
                    at: number(at),
                    by: by.to_owned(),
                    to_rank: kind == "rank",
                    target: target.parse().unwrap(),
                    subject: subject.to_owned(),
                    before: before.to_owned(),
                    after: after.to_owned(),
                    via: via.to_owned(),
                };
                assert_eq!(line(&deed, UTC), told);
            }
            _ => panic!("nothing is known of {row:?}"),
        }
        count += 1;
    }
    assert_eq!(count, 454);
}

fn check(row: &[&str; 3], own: Option<&Own>, told: &str) {
    let [value, known, here] = *row;
    let held = (value != "-1").then(|| ("acc_x".to_owned(), grant(value)));
    let rank = Rank {
        id: 4,
        name: "Helper".to_owned(),
        level: 3,
        permissions: held.into_iter().collect(),
        ..Rank::default()
    };
    let is = (known == "1", here == "1");
    let ours = explained(("Ada", "acc_x"), &rank, own, is, UTC);
    assert_eq!(ours.join("|"), told, "{row:?} {own:?}");
}
