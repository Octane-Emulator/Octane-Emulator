//! What people may look like, held to the emulator's own classes.

use polaris_game::room::profile::Gender;
use polaris_server::looks::figures::Figures;
use polaris_server::looks::pattern::{Pattern, Wearer};
use polaris_server::looks::{Look, LooksCare, is_figure, is_kept, not_theirs, packet};

fn text(digits: &str) -> String {
    if digits == "-" {
        return String::new();
    }
    let pairs = (0..digits.len()).step_by(2);
    let bytes = pairs.map(|at| u8::from_str_radix(&digits[at..at + 2], 16).unwrap());
    String::from_utf8(bytes.collect()).unwrap()
}

fn numbers(written: &str) -> Vec<i32> {
    let numbers = written.split(',').filter(|number| !number.is_empty());
    numbers.map(|number| number.parse().unwrap()).collect()
}

fn looks(written: &str) -> Vec<Look> {
    let looks = written.split(';').filter(|look| *look != "-");
    let looks = looks.map(|look| {
        let parts: Vec<&str> = look.split(',').collect();
        Look {
            slot: parts[0].parse().unwrap(),
            figure: parts[1].to_owned(),
            gender: if parts[2] == "M" {
                Gender::Male
            } else {
                Gender::Female
            },
        }
    });
    looks.collect()
}

fn figures(data: &str) -> Figures {
    let file = std::env::temp_dir().join(format!("polaris-figures-{}.json", std::process::id()));
    std::fs::write(&file, data).unwrap();
    let figures = Figures::open(&LooksCare {
        figures: file.to_str().unwrap().to_owned(),
        ..LooksCare::default()
    });
    std::fs::remove_file(file).unwrap();
    figures
}

#[test]
#[ignore = "looks.txt is made, and is still to be put into tests/golden by hand"]
fn people_look_as_they_may_in_the_emulator() {
    let path = std::env::var("POLARIS_LOOKS_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/looks.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let mut known = Figures::default();
    let mut compared = 0;
    for whole in golden.lines() {
        let line: Vec<&str> = whole.split('\t').collect();
        match line[..] {
            ["data", data] => {
                known = figures(&text(data));
                continue;
            }
            ["figure", figure, is_one] => {
                assert_eq!(
                    is_figure(&text(figure)),
                    is_one == "1",
                    "{:?}",
                    text(figure)
                );
            }
            ["keep", slot, figure, is_one] => {
                let ours = is_kept(slot.parse().unwrap(), &text(figure));
                assert_eq!(ours, is_one == "1", "{slot} {:?}", text(figure));
            }
            ["free", free] => {
                let ours: String = (0..32)
                    .map(|set| if known.is_free(set) { '1' } else { '0' })
                    .collect();
                assert_eq!(ours, free);
            }
            ["club", figure, is_one] => {
                assert_eq!(known.needs_club(figure), is_one == "1", "{whole}");
            }
            ["sold", figure, sold, own, left] => {
                let sold = numbers(sold);
                let ours = not_theirs(figure, |set| sold.contains(&set), &numbers(own));
                assert_eq!(ours, numbers(left), "{whole}");
            }
            ["wardrobe", kept, sent] => {
                assert_eq!(super::hex(&packet::wardrobe(&looks(kept)).unwrap()), sent);
            }
            ["changed", user, sent] => {
                let ours = packet::profile_changed(user.parse().unwrap()).unwrap();
                assert_eq!(super::hex(&ours), sent);
            }
            _ => continue,
        }
        compared += 1;
    }
    assert_eq!(compared, 1228);
}

#[test]
#[ignore = "pattern.txt is made, and is still to be put into tests/golden by hand"]
fn clothes_are_made_over_as_in_the_emulator() {
    let path = std::env::var("POLARIS_PATTERN_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/pattern.txt").into()
    });
    let golden = std::fs::read_to_string(path).unwrap();
    let mut pattern = None;
    let mut compared = 0;
    for whole in golden.lines() {
        let line: Vec<&str> = whole.split('\t').collect();
        match line[..] {
            ["pattern", file] => pattern = Some(Pattern::read(file).unwrap()),
            ["look", figure, gender, is_in_club, owns, right] => {
                let wearer = Wearer {
                    gender,
                    is_in_club: is_in_club == "1",
                    owns: &numbers(owns),
                };
                let ours = pattern.as_ref().unwrap().make_over(figure, wearer);
                assert_eq!(ours, right, "{whole}");
                compared += 1;
            }
            _ => panic!("what is this? {whole}"),
        }
    }
    assert_eq!(compared, 4800);
}
