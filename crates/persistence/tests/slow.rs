//! What is left of statements that are reported for being slow, held to what the emulator leaves.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use polaris_persistence::slow::{bare, fingerprint};

fn text(hex: &str) -> String {
    let digits = hex.as_bytes().chunks(2);
    let byte = |two: &[u8]| u8::from_str_radix(std::str::from_utf8(two).unwrap(), 16).unwrap();
    String::from_utf8(digits.map(byte).collect()).unwrap()
}

#[test]
#[ignore = "slow.txt is made, and is still to be put into tests/golden by hand"]
fn as_much_is_left_of_a_statement_as_in_the_emulator() {
    let path = std::env::var("POLARIS_SLOW_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/slow.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let mut compared = 0;
    for line in golden.lines() {
        let line: Vec<&str> = line.split(' ').collect();
        let [most, statement, right, print] = line[..] else {
            panic!("what is this: {line:?}");
        };
        let statement = text(statement.trim_end_matches('.'));
        let ours = bare(&statement, most.parse().unwrap());
        assert_eq!(ours, text(right), "{statement:?}");
        assert_eq!(fingerprint(&statement), print, "{statement:?}");
        compared += 1;
    }
    assert_eq!(compared, 4000);
}
