use polaris_game::furniture::wired::{Blueprint, DrawnBox, DrawnPiece, Form, Pick};
use polaris_game::{Appraisal, Construction, Fate, Finding, ItemId};
use serde_json::Value;

use super::{MARK, Status, read, refusal, report, write};

fn drawn(text: &str) -> DrawnBox {
    DrawnBox {
        name: "wf_act_show_message*2".to_owned(),
        family: "ACTION".to_owned(),
        offset: (1, 2),
        rotation: 4,
        is_fresh: false,
        form: Some(Form {
            numbers: vec![1, -2],
            text: text.to_owned(),
            furni_sources: vec![100; 13],
            user_sources: vec![0],
            variables: vec!["#0".to_owned(), "n".to_owned()],
            delay: -50,
            ..Form::default()
        }),
        picks: vec![Pick::Box(0), Pick::Piece(0)],
        second_picks: vec![Pick::Piece(0)],
    }
}

fn blueprint(boxes: Vec<DrawnBox>) -> Blueprint {
    Blueprint {
        corner: (3, 4),
        boxes,
        pieces: vec![Some(DrawnPiece {
            name: "lamp".to_owned(),
            offset: (-1, 0),
            below: 2,
        })],
    }
}

#[test]
fn a_code_says_all_that_is_on_a_blueprint() {
    let all = blueprint(vec![drawn("è\n\"\u{2028}<&>"), drawn("")]);
    let code = write(&all).unwrap();
    assert!(code.starts_with(MARK));
    assert_eq!(read(&code), Ok(all.clone()));
    // It has gone through a letter.
    let broken: Vec<&str> = code
        .as_bytes()
        .chunks(40)
        .map(|line| std::str::from_utf8(line).unwrap())
        .collect();
    assert_eq!(read(&format!(" {}\n", broken.join("\r\n"))), Ok(all));
}

#[test]
fn a_code_is_only_so_long() {
    // Nothing makes this any shorter.
    let mut seed = 7_u32;
    let mut noise = || {
        let letters = (0..3_000).map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            char::from(b'0' + u8::try_from((seed >> 20) % 74).unwrap())
        });
        letters.collect::<String>()
    };
    let some = |count: usize, noise: &mut dyn FnMut() -> String| {
        blueprint((0..count).map(|_| drawn(&noise())).collect())
    };
    let code = write(&some(12, &mut noise)).unwrap();
    assert!(code.len() > 30_000 && read(&code).is_ok());
    assert_eq!(write(&some(40, &mut noise)), Err(Status::TooLong));

    assert_eq!(read(&"x".repeat(65_001)), Err(Status::TooLong));
    let zeros = |count| format!("{MARK}{}", "A".repeat(count));
    assert_eq!(read(&zeros(64_995)), Err(Status::Unreadable));
    assert_eq!(read(&zeros(64_996)), Err(Status::TooLong));
}

fn construction(count: usize) -> Construction {
    Construction {
        blueprint: blueprint(vec![drawn(""); count]),
        is_meant: true,
        ..Construction::default()
    }
}

fn appraisal(count: usize, fate: Fate, why: &str) -> Appraisal {
    let finding = Finding {
        at: (4, 6),
        fate,
        item: Some(ItemId::new(77)),
        why: why.to_owned(),
    };
    Appraisal {
        corner: (3, 4),
        findings: vec![finding; count],
    }
}

#[test]
fn a_report_says_what_becomes_of_each_box() {
    let ours = report(&construction(1), &appraisal(1, Fate::Refused, "no"));
    let theirs = r#"{"confirmed":true,"status":0,"anchorX":3,"anchorY":4,"total":1,"configured":0,"placed":0,"missing":0,"refused":1,"entries":[{"index":0,"type":"wf_act_show_message*2","holder":"ACTION","x":4,"y":6,"status":4,"itemId":77,"reason":"no"}]}"#;
    assert_eq!(ours, theirs);
    let nothing: Value = serde_json::from_str(&refusal(Status::Unknown, false)).unwrap();
    assert_eq!(nothing["status"], 6);
}

#[test]
fn a_report_that_is_too_long_leaves_out_why_and_then_the_last_boxes() {
    let read = |text: &str| -> Value {
        assert!(text.len() <= 60_000, "{}", text.len());
        serde_json::from_str(text).unwrap()
    };
    let entries = |report: &Value| report["entries"].as_array().unwrap().len();
    let long = "y".repeat(200);
    let without = read(&report(
        &construction(300),
        &appraisal(300, Fate::Refused, &long),
    ));
    assert_eq!((entries(&without), &without["total"]), (300, &300.into()));
    assert_eq!(without["entries"][0]["reason"], "");

    let mut huge = construction(300);
    for drawn in &mut huge.blueprint.boxes {
        drawn.name = "z".repeat(100);
        drawn.family = "è".repeat(20);
    }
    let cut = read(&report(&huge, &appraisal(300, Fate::Set, "")));
    assert_eq!((entries(&cut), &cut["configured"]), (150, &300.into()));
}
