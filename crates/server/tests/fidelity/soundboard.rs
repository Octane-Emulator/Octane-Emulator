//! The soundboard, held to what the emulator's own classes answered. What they left in a database is compared in the tests
//! of that.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;

use polaris_game::Pad;
use polaris_game::room::packet::pad_pressed;
use polaris_server::account::Rank;
use polaris_server::soundboard::packet::{self, Deed};
use polaris_server::soundboard::{
    Added, FolderCare, PadDraft, PadRefusal, Pressers, Silence, Sound, Soundboard, is_address,
    is_classname, name_for, sync, title_for,
};

/// How long the ranks the emulator was asked about wait.
const PAUSES: [i32; 7] = [60, 0, 3, -5, 10, 60, 60];

fn golden() -> String {
    let path = std::env::var("POLARIS_SOUNDS_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/sounds.txt").into());
    fs::read_to_string(path).unwrap()
}

/// A text that is written by its bytes, with a point before it.
fn text(written: &str) -> String {
    let digits = written.strip_prefix('.').unwrap();
    let bytes = (0..digits.len()).step_by(2);
    let bytes = bytes.map(|at| u8::from_str_radix(&digits[at..at + 2], 16).unwrap());
    String::from_utf8(bytes.collect()).unwrap()
}

fn texts(written: &str) -> Vec<String> {
    let all = written.split(',').filter(|one| *one != "-");
    all.map(text).collect()
}

fn number<T: std::str::FromStr>(written: &str) -> T {
    written.parse().ok().unwrap()
}

fn numbers(written: &str) -> Vec<i32> {
    let all = written.split(',').filter(|one| *one != "-");
    all.map(number).collect()
}

fn board(written: &str) -> Soundboard {
    let all = written.split(';').filter(|one| *one != "-");
    let sound = |one: &str| {
        let parts: Vec<&str> = one.split(',').collect();
        Sound {
            id: number(parts[0]),
            is_on: parts[1] == "1",
            place: number(parts[2]),
            rank: number(parts[3]),
            pause: number(parts[4]),
            name: text(parts[5]),
            classname: text(parts[6]),
            url: text(parts[7]),
        }
    };
    Soundboard::new(all.map(sound).collect())
}

fn rank(id: &str) -> Rank {
    let id = number(id);
    Rank {
        id,
        sound_pause: PAUSES[usize::try_from(id).unwrap()],
        ..Rank::default()
    }
}

const REFUSALS: [PadRefusal; 9] = [
    PadRefusal::Forbidden,
    PadRefusal::Name,
    PadRefusal::Address,
    PadRefusal::Rank,
    PadRefusal::Order,
    PadRefusal::Unknown,
    PadRefusal::Failed,
    PadRefusal::Full,
    PadRefusal::Pause,
];

fn code(refusal: PadRefusal) -> usize {
    1 + REFUSALS.iter().position(|one| *one == refusal).unwrap()
}

/// What the emulator said when it had no database to do it in: it would have been done.
const DONE: usize = 7;

/// What happens to a folder: the report, which pads were asked for, what is in it afterwards, the list, and whether there is
/// one from before.
fn synced(line: &[&str]) -> Vec<String> {
    let root = std::env::temp_dir().join(format!("polaris-golden-{}", std::process::id()));
    drop(fs::remove_dir_all(&root));
    let (folder, manifest) = (root.join("s"), root.join("SoundData.json"));
    fs::create_dir_all(&folder).unwrap();
    for file in texts(line[1]) {
        fs::write(folder.join(&file), &file).unwrap();
    }
    if line[2] != "-" {
        fs::write(&manifest, text(line[2])).unwrap();
    }
    let care = FolderCare {
        sounds: folder.to_str().unwrap().to_owned(),
        manifest: manifest.to_str().unwrap().to_owned(),
        category: text(line[3]),
        ..FolderCare::default()
    };
    let (known, stop) = (texts(line[4]), number::<usize>(line[5]));
    let asked = RefCell::new(Vec::new());
    let report = sync(
        &care,
        |name| known.iter().any(|one| one == name),
        |name, title| {
            let mut asked = asked.borrow_mut();
            asked.push(format!("{name}={title}"));
            match asked.len() - 1 {
                at if at == stop => Added::Stopped,
                at if at % 3 == 2 => Added::Skipped,
                _ => Added::Done,
            }
        },
    );
    let mut answer = report.map_or_else(
        |_| vec!["error".to_owned()],
        |report| {
            let lists = [report.renamed, report.listed, report.added];
            let mut told: Vec<String> = lists.iter().map(|list| list.join("\n")).collect();
            told.push(format!("{} {}", report.unchanged, report.has_stopped));
            told
        },
    );
    answer.push(asked.into_inner().join("\n"));
    let there = fs::read_dir(&folder).unwrap().map(|file| {
        let file = file.unwrap();
        let holds = fs::read_to_string(file.path()).unwrap();
        format!("{}={holds}", file.file_name().into_string().unwrap())
    });
    let there: BTreeSet<String> = there.collect();
    answer.push(there.into_iter().collect::<Vec<_>>().join("\n"));
    answer.push(fs::read_to_string(&manifest).unwrap_or_default());
    answer.push(root.join("SoundData.json.bak").exists().to_string());
    fs::remove_dir_all(root).unwrap();
    answer
}

fn synced_there(line: &[&str]) -> Vec<String> {
    let lists = |list: &[&str]| -> Vec<String> {
        list.iter()
            .map(|written| texts(written).join("\n"))
            .collect()
    };
    let mut answer = if line[6] == "error" {
        vec!["error".to_owned()]
    } else {
        let mut told = lists(&line[6..9]);
        told.push(format!("{} {}", line[9], line[10] == "1"));
        told
    };
    answer.extend(lists(&line[11..12]));
    let there: BTreeSet<String> = texts(line[12]).into_iter().collect();
    answer.push(there.into_iter().collect::<Vec<_>>().join("\n"));
    answer.extend(lists(&line[13..14]));
    answer.push((line[14] == "1").to_string());
    answer
}

fn answer(line: &[&str], board: &mut Soundboard) -> String {
    match *line {
        ["url", url, _] => u8::from(is_address(&text(url))).to_string(),
        ["classname", name, _] => u8::from(is_classname(&text(name))).to_string(),
        ["clean", stem, _] => format!(".{}", bytes(&name_for(&text(stem)))),
        ["title", stem, _] => format!(".{}", bytes(&title_for(&text(stem)))),
        ["catalogue", _] => super::hex(&packet::catalogue(board.all()).unwrap()),
        ["settings", of, pressers, _] => {
            let pressers = Pressers::of(number(pressers));
            super::hex(&board.settings_for(&rank(of), pressers).unwrap())
        }
        ["order", ids, _] => {
            let refusal = if board.are_all(&numbers(ids)) {
                DONE
            } else {
                code(PadRefusal::Order)
            };
            refusal.to_string()
        }
        ["draft", id, name, classname, url, of, is_on, pause, _] => {
            let draft = PadDraft {
                id: number(id),
                name: text(name),
                classname: text(classname),
                url: text(url),
                rank: number(of),
                is_on: is_on == "1",
                pause: number(pause),
            };
            let checked = draft.checked(|rank| rank < 7);
            checked.map_or_else(code, |_| DONE).to_string()
        }
        ["silent", reason, left, _] => {
            let left = number(left);
            let why = match reason {
                "1" => Silence::TooSoon(left),
                "2" => Silence::Off,
                "3" => Silence::Unavailable,
                "4" => Silence::NoRights,
                _ => Silence::SameTooSoon(left),
            };
            super::hex(&packet::silent(why).unwrap())
        }
        ["changed", deed, code, _] => {
            let deed = if deed == "1" { Deed::Put } else { Deed::Order };
            let refusal = number::<usize>(code).checked_sub(1);
            let verdict = refusal.map_or(Ok(12), |at| Err(REFUSALS[at]));
            super::hex(&packet::changed(deed, verdict).unwrap())
        }
        ["pressed", _] => {
            let pad = Pad {
                id: 5,
                name: "Bélla".to_owned(),
                classname: "bell".to_owned(),
                url: "/a.mp3".to_owned(),
            };
            super::hex(&pad_pressed(&pad, 7, 3, "Somebody").unwrap())
        }
        _ => panic!("what is {line:?}"),
    }
}

fn bytes(text: &str) -> String {
    text.bytes().fold(String::new(), |mut digits, byte| {
        write!(digits, "{byte:02x}").unwrap();
        digits
    })
}

#[test]
#[ignore = "sounds.txt is made, and is still to be put into tests/golden by hand"]
fn pads_are_pressed_changed_and_made_of_files_as_in_the_emulator() {
    let (mut pads, mut compared) = (Soundboard::default(), 0);
    for whole in golden().lines().filter(|line| !line.starts_with('#')) {
        let line: Vec<&str> = whole.split('\t').collect();
        match line[..] {
            ["board", written] => pads = board(written),
            ["sync", ..] => assert_eq!(synced(&line), synced_there(&line), "{whole}"),
            ["press", user, of, pad, now, why, left] => {
                let pressed = pads.press(number(user), &rank(of), number(pad), number(now));
                let said = match pressed {
                    Ok(_) => (0, 0),
                    Err(Silence::TooSoon(left)) => (2, left),
                    Err(Silence::SameTooSoon(left)) => (3, left),
                    Err(_) => (1, 0),
                };
                assert_eq!(said, (number(why), number(left)), "{whole}");
            }
            [what, ..] if what.starts_with("db_") => continue,
            _ => {
                let of = line
                    .get(1)
                    .filter(|of| of.starts_with('.'))
                    .map(|of| text(of));
                assert_eq!(
                    answer(&line, &mut pads),
                    *line.last().unwrap(),
                    "{of:?} {whole}"
                );
            }
        }
        compared += 1;
    }
    assert!(compared > 12_000, "{compared}");
}
