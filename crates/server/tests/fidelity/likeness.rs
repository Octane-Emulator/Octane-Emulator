//! Pictures that people put on their profiles, held to the emulator's own classes.

use std::fs;

use polaris_photo::{NoStrip, Picture, Spot, Strip};
use polaris_server::likeness::album::{Fault, still};
use polaris_server::likeness::{Kind, Mixture, is_picture};
use serde_json::Value;

fn text<'a>(line: &'a Value, name: &str) -> &'a str {
    line.get(name).and_then(Value::as_str).unwrap()
}

fn real(line: &Value, name: &str) -> f64 {
    let value = line.get(name).unwrap();
    let written = value.as_str().map(|text| text.parse().unwrap());
    written.or_else(|| value.as_f64()).unwrap()
}

fn whole(line: &Value, name: &str) -> i64 {
    line.get(name).and_then(Value::as_i64).unwrap()
}

fn bytes(written: &str) -> Vec<u8> {
    let (pairs, _) = written.as_bytes().as_chunks::<2>();
    let byte = |pair: &[u8; 2]| u8::from_str_radix(str::from_utf8(pair).unwrap(), 16).unwrap();
    pairs.iter().map(byte).collect()
}

/// The furthest any colour of these points is from what the emulator has there, and how far all are together.
fn apart(
    points: &[u8],
    size: (usize, usize),
    (columns, rows): (usize, usize),
    theirs: &str,
) -> (u8, usize) {
    let theirs = bytes(theirs);
    let mut theirs = theirs.iter();
    let (mut most, mut all) = (0, 0);
    for y in 0..rows {
        for x in 0..columns {
            let (left, top) = ((x * 97 + y * 31) % size.0, (y * size.1).div_euclid(rows));
            let first = (top * size.0 + left) * 3;
            for ours in points.iter().skip(first).take(3) {
                let apart = ours.abs_diff(*theirs.next().unwrap());
                most = most.max(apart);
                all += usize::from(apart);
            }
        }
    }
    assert_eq!(theirs.next(), None);
    (most, all)
}

fn spot(line: &Value) -> Spot {
    Spot {
        scale: real(line, "scale"),
        x: real(line, "x"),
        y: real(line, "y"),
        is_sharp: line.get("pixelated").is_some_and(|sharp| *sharp == true),
    }
}

/// A picture that moves, or why there is none.
fn check_moving(line: &Value) {
    let ours = Strip::cut(&bytes(text(line, "file")), spot(line));
    let ours = match ours {
        Ok(ours) => ours.0,
        Err(NoStrip::Unreadable) => return assert_eq!(text(line, "code"), "invalid"),
        Err(NoStrip::TooLarge) => return assert_eq!(text(line, "code"), "too_large"),
    };
    let theirs = line.get("frames").and_then(Value::as_array).unwrap();
    assert_eq!(ours.len(), theirs.len());
    for (ours, theirs) in ours.iter().zip(theirs) {
        let (most, _) = apart(&ours.points, (640, 110), (40, 11), text(theirs, "points"));
        assert_eq!(most, 0, "{:?}", spot(line));
        assert_eq!(i64::from(ours.stays), whole(theirs, "delay"));
    }
}

/// A picture that does not move. Two JPEGs of the same are never quite the same.
fn check_still(line: &Value) {
    let kind = Kind::named(text(line, "kind")).unwrap();
    let ours = match still(kind, &bytes(text(line, "file"))) {
        Ok(ours) => ours,
        Err(fault) => {
            assert_eq!((fault, text(line, "code")), (Fault::Invalid, "invalid"));
            return;
        }
    };
    let ours = Picture::read(&ours, |_, _| true).unwrap();
    let points = ours.points.iter();
    let points = points.flat_map(|&[red, green, blue, _]| [red, green, blue]);
    let points: Vec<u8> = points.collect();
    let (width, height) = kind.size();
    let size = (width.try_into().unwrap(), height.try_into().unwrap());
    let (most, all) = apart(&points, size, (60, 22), text(line, "points"));
    assert!(
        most <= 100 && all <= 60 * 22 * 3,
        "{most} at most, {all} in all"
    );
}

fn check_clamped(line: &Value) {
    let ours = spot(line).within((whole(line, "w"), whole(line, "h")));
    for (ours, name) in [(ours.scale, "to_scale"), (ours.x, "to_x"), (ours.y, "to_y")] {
        // Reading a number from JSON is not quite exact.
        let theirs = real(line, name);
        assert!(
            (ours - theirs).abs() <= theirs.abs() * 1e-12,
            "{ours} {theirs}"
        );
    }
}

fn check_mixture(line: &Value) {
    let ours = Mixture::read(text(line, "sent"));
    let theirs = line.get("is").map(|written| Mixture {
        written: written.as_str().unwrap().to_owned(),
        card: whole(line, "pattern").try_into().unwrap(),
    });
    assert_eq!(ours, theirs);
}

#[test]
#[ignore = "likeness.txt is made, and is still to be put into tests/golden by hand"]
fn pictures_for_a_profile_come_out_as_in_the_emulator() {
    let path = std::env::var("POLARIS_LIKENESS_GOLDEN");
    let path = path.unwrap_or_else(|_| "tests/golden/likeness.txt".to_owned());
    for line in fs::read_to_string(path).unwrap().lines() {
        let line: Value = serde_json::from_str(line).unwrap();
        match text(&line, "what") {
            "moving" | "fault" => check_moving(&line),
            "still" => check_still(&line),
            "clamp" => check_clamped(&line),
            "style" => check_mixture(&line),
            "file" => {
                let is_picture = is_picture(text(&line, "name"));
                assert_eq!(Some(is_picture), line.get("is").and_then(Value::as_bool));
            }
            what => panic!("{what}"),
        }
    }
}
