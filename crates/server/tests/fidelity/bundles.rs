//! What is told of a room that is bought, held to the emulator's own packets.

use std::collections::HashMap;

use polaris_server::bundle::packet::bought;
use polaris_server::room::estate::packet::may_create;
use polaris_server::shop::notice::done;

use super::hex;

/// The answers, which only somebody who works on the hotel can put beside the others.
fn golden() -> String {
    let path = std::env::var("POLARIS_BUNDLES_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/bundles.txt").into()
    });
    std::fs::read_to_string(path).unwrap()
}

#[test]
#[ignore = "the emulator's answers are not beside the others yet"]
fn a_room_that_is_bought_is_told_of_as_by_the_emulator() {
    let mut told = HashMap::from([
        ("bought", bought(12, 345, "A room", "one")),
        ("bought with odd names", bought(7, 1, "Zoë's & <café>", "")),
        ("too many", may_create(50, 50)),
        ("more than too many", may_create(80, 75)),
        ("done", done()),
    ]);
    let golden = golden();
    let answers: Vec<_> = golden
        .lines()
        .filter(|line| !line.starts_with('#'))
        .collect();
    assert_eq!(answers.len(), told.len());
    for answer in answers {
        let (what, theirs) = answer.split_once('\t').unwrap();
        assert_eq!(hex(&told.remove(what).unwrap().unwrap()), theirs, "{what}");
    }
}
