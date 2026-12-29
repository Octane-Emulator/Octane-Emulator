//! What is left of what somebody types as the text of a page in the shop, held to the emulator's own answers.

use polaris_server::studio::html::clean;

fn text(written: &str) -> String {
    let digits = written.strip_prefix('.').unwrap();
    let bytes = (0..digits.len()).step_by(2);
    let bytes = bytes.map(|at| u8::from_str_radix(&digits[at..at + 2], 16).unwrap());
    String::from_utf8(bytes.collect()).unwrap()
}

#[test]
#[ignore = "html.txt is made, and is still to be put into tests/golden by hand"]
fn a_page_keeps_of_its_text_what_it_keeps_in_the_emulator() {
    let path = std::env::var("POLARIS_HTML_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/html.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let mut compared = 0;
    for line in golden.lines() {
        let [_, typed, kept] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("not a line of answers: {line}");
        };
        let typed = text(typed);
        assert_eq!(clean(&typed), text(kept), "{typed:?}");
        compared += 1;
    }
    assert!(compared > 2_000, "{compared}");
}
