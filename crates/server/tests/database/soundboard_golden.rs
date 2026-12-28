//! Pads that are changed one after the other, held to what the emulator's own classes left in the same database.

use std::fmt::Write as _;

use polaris_server::soundboard::{PadDraft, PadRefusal, Soundboard, packet};
use polaris_server::store::Store as _;

use super::Fixture;

fn text(written: &str) -> String {
    let digits = written.strip_prefix('.').unwrap();
    let bytes = (0..digits.len()).step_by(2);
    let bytes = bytes.map(|at| u8::from_str_radix(&digits[at..at + 2], 16).unwrap());
    String::from_utf8(bytes.collect()).unwrap()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").unwrap();
        text
    })
}

fn code(refusal: PadRefusal) -> i32 {
    match refusal {
        PadRefusal::Forbidden => 1,
        PadRefusal::Name => 2,
        PadRefusal::Address => 3,
        PadRefusal::Rank => 4,
        PadRefusal::Order => 5,
        PadRefusal::Unknown => 6,
        PadRefusal::Failed => 7,
        PadRefusal::Full => 8,
        PadRefusal::Pause => 9,
    }
}

fn answer(hotel: &Fixture, line: &[&str]) -> String {
    let number = |at: usize| line[at].parse::<i32>().unwrap();
    match line[0] {
        "db_put" => {
            let draft = PadDraft {
                id: number(1),
                name: text(line[2]),
                classname: text(line[3]),
                url: text(line[4]),
                rank: number(5),
                is_on: line[6] == "1",
                pause: number(7),
            };
            let verdict = draft.checked(|rank| rank < 7).and_then(|draft| {
                let put = hotel.store.put_sound(number(8), &draft);
                put.unwrap_or(Err(PadRefusal::Failed))
            });
            let (code, id) = verdict.map_or_else(|refusal| (code(refusal), 0), |id| (0, id));
            format!("{code}\t{id}")
        }
        "db_order" => {
            let ids: Vec<i32> = line[2].split(',').map(|id| id.parse().unwrap()).collect();
            assert!(Soundboard::new(hotel.store.sounds().unwrap()).are_all(&ids));
            hotel.store.order_sounds(number(1), &ids).unwrap();
            "0".to_owned()
        }
        "db_all" => {
            let packet = packet::catalogue(&hotel.store.sounds().unwrap()).unwrap();
            hex(packet.frame())
        }
        _ => {
            let last = hotel.ask(
                "SELECT COALESCE((SELECT CONCAT_WS('|', (SELECT COUNT(*) FROM logs_soundboard), staff_user_id, \
                 action, COALESCE(sound_id, '-'), COALESCE(before_snapshot, '-'), after_snapshot) \
                 FROM logs_soundboard ORDER BY id DESC LIMIT 1), '')",
            );
            if last.is_empty() {
                return "-".to_owned();
            }
            format!(".{}", hex(last.as_bytes()))
        }
    }
}

#[test]
#[ignore = "sounds.txt is made, and is still to be put into tests/golden by hand"]
fn pads_are_kept_as_the_emulator_keeps_them() {
    let Some(hotel) = Fixture::new() else { return };
    let path = std::env::var("POLARIS_SOUNDS_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/sounds.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let mut compared = 0;
    for whole in golden.lines().filter(|line| line.starts_with("db_")) {
        let line: Vec<&str> = whole.split('\t').collect();
        if let ["db_sql", sql] = line[..] {
            hotel.run(sql);
            continue;
        }
        let answer = answer(&hotel, &line);
        assert!(whole.ends_with(&format!("\t{answer}")), "{whole}\n{answer}");
        compared += 1;
    }
    assert_eq!(compared, 1200);
}
