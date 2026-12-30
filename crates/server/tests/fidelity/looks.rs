//! What people may look like, held to the emulator's own classes.

use octane_game::room::profile::Gender;
use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::sync::Arc;

use octane_server::looks::figures::Figures;
use octane_server::looks::pattern::{Pattern, Wearer};
use octane_server::looks::{Look, LooksCare, is_figure, is_kept, not_theirs, packet};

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

fn figures(data: &str) -> Arc<Figures> {
    let file = std::env::temp_dir().join(format!("octane-figures-{}.json", std::process::id()));
    std::fs::write(&file, data).unwrap();
    let figures = Figures::open(&LooksCare {
        figures: file.to_str().unwrap().to_owned(),
        ..LooksCare::default()
    });
    std::fs::remove_file(file).unwrap();
    figures
}

#[test]
fn people_look_as_they_may_in_the_emulator() {
    let path = std::env::var("OCTANE_LOOKS_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/looks.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let mut known = Arc::<Figures>::default();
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
fn clothes_are_made_over_as_in_the_emulator() {
    let path = std::env::var("OCTANE_PATTERN_GOLDEN").unwrap_or_else(|_| {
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

/// The address of a website that has this file and no other.
fn website(name: &'static str, data: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut asked = [0; 1024];
            let length = stream.read(&mut asked).unwrap();
            let asked = String::from_utf8_lossy(&asked[..length]).into_owned();
            let answer = if asked.starts_with(&format!("GET {name} ")) {
                format!("200 OK\r\nContent-Length: {}\r\n\r\n{data}", data.len())
            } else {
                "404 Not Found\r\nContent-Length: 0\r\n\r\n".to_owned()
            };
            let _ = stream.write_all(format!("HTTP/1.1 {answer}").as_bytes());
        }
    });
    address
}

#[test]
fn what_figures_are_made_of_can_be_on_the_web() {
    let data = r#"{"setTypes":[{"type":"hr","sets":[{"id":100},{"id":101,"sellable":true}]}]}"#;
    let address = website("/client/FigureData.json", data);
    let said = LooksCare {
        figures: format!("{address}/client/FigureData.json"),
        ..LooksCare::default()
    };
    // Or it is not said, but beside what the client knows of furniture.
    let beside = LooksCare {
        furniture: format!("{address}/client/FurnitureData.json?v=1"),
        ..LooksCare::default()
    };
    for care in [said, beside] {
        let figures = Figures::open(&care);
        assert!(figures.is_free(100) && !figures.is_free(101), "{care:?}");
    }
    let nowhere = LooksCare {
        figures: format!("{address}/nowhere.json"),
        ..LooksCare::default()
    };
    assert!(!Figures::open(&nowhere).is_free(100));
}

#[test]
fn what_figures_are_made_of_can_be_in_many_files() {
    let place = std::env::temp_dir().join(format!("octane-split-{}", std::process::id()));
    let write = |name: &str, text: &str| {
        let file = place.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    write("furnidata/core/manifest.json", r#"{"files": []}"#);
    write(
        "figuredata/core/manifest.jsonc",
        r#"{"files": ["ch.jsonc", "palettes.jsonc"]} // in this order"#,
    );
    write(
        "figuredata/core/ch.jsonc",
        r#"{"setTypes": [{"type": "ch", "paletteId": 1, "sets": [
            {"id": 1}, {"id": 2, "sellable": true}, {"id": 3, "club": 1}, {"id": 4, "sellable": true}
        ]}]}"#,
    );
    write(
        "figuredata/core/palettes.jsonc",
        r#"{"palettes": [{"id": 1, "colors": [{"id": 7, "club": 2}, {"id": 8, "club": 2}]}]}"#,
    );
    write(
        "figuredata/custom/manifest.json",
        r#"{"files": ["own.json"]}"#,
    );
    let own = r#"{
        "palettes": [{"id": 1, "colors": [{"id": 8, "club": 0}]}],
        "setTypes": [{"type": "ch", "paletteId": 1, "sets": [
            {"id": 1, "sellable": true}, {"id": 2}, {"id": 3}
        ]}]
    }"#;
    write("figuredata/custom/own.json", own);

    let folder = |name: &str| place.join(name).to_str().unwrap().to_owned();
    let said = LooksCare {
        figures: folder("figuredata"),
        ..LooksCare::default()
    };
    // Or it is beside what the client knows of furniture.
    let beside = LooksCare {
        furniture: folder("furnidata"),
        ..LooksCare::default()
    };
    for care in [said, beside] {
        let figures = Figures::open(&care);
        let for_all = |is_held| [1, 2, 3, 4, 5].map(|set| figures.is_for_all(set, is_held));
        assert_eq!(for_all(false), [false, true, true, false, true]);
        assert_eq!(for_all(true), [false, true, true, false, false]);
        let club = ["ch-3-1", "ch-1-7", "ch-1-8"].map(|figure| figures.needs_club(figure));
        assert_eq!(club, [false, true, false]);

        // One of its files is another from now on.
        write("figuredata/custom/own.json", "{}");
        assert!(figures.is_for_all(1, true) && !figures.is_for_all(2, false));
        write("figuredata/custom/own.json", own);
    }
    std::fs::remove_dir_all(place).unwrap();
}
