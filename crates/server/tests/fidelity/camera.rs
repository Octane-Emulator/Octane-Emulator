//! Photos: what clients are told of them, what the furniture says of them and who took them, held to what the emulator's
//! own classes answered.

use polaris_server::camera::packet::{self, Published};
use polaris_server::camera::picture::Picture;
use polaris_server::camera::{Mode, Payload, Refused, described, photographer};
use polaris_server::house::House;
use polaris_server::purse::Currency;

use super::hex;

const SIGNS: [&str; 11] = [
    r#"{"t":%timestamp%, "u":"%id%", "s":%room_id%, "w":"%url%"}"#,
    "{}",
    " { }",
    "}",
    "",
    r#"{"n":"x"}"#,
    r#"{"o":"%username%"}"#,
    r#"{"a":{"b":1} } tail"#,
    "%user_id%/%room_id%/%timestamp%",
    r#"{"w":"%url%""#,
    "x}%url%",
];
const NAMES: [&str; 5] = [
    "Ada",
    "a\"b\\c/d",
    "<b>&'=é€\u{2028}\t\n\u{1}",
    "%room_id%",
    "\u{1f600}\u{7f}",
];
const DATA: [&str; 17] = [
    "7_12.png",
    r#"{"w":"http://x/77_12_small.png"}"#,
    "a7_12.png",
    "x/7_.png y/8_1.png",
    "9999999999_1.png",
    "12345678901_1.png",
    "0_1.png",
    "\\3_4.png",
    "x\"5_6.png",
    "5_6.PNG",
    "/5_6_small_small.png",
    "/1_2_3.png",
    "/1_2.png/4_5.png",
    "2147483647_1.png",
    "/12/3_4.png",
    "é/3_4.png",
    "",
];
const HEADS: [&[u8]; 12] = [
    &[0x89, 0x50, 0x4e, 0x47],
    &[0x89, 0x50, 0x4e],
    &[0x78, 0x9c, 1, 2],
    &[0x78, 0x01],
    &[0x78, 0xda],
    &[0x78, 0x9d],
    &[0x18, 0x19],
    &[0x88, 0x1c],
    &[0x78],
    &[],
    &[0, 0, 0, 0],
    &[0x08, 0x1d],
];

fn decided(head: &str, mode: &str, can_draw: &str) -> &'static str {
    let sent = Payload::of(HEADS[head.parse::<usize>().unwrap()]);
    match Mode::parse(mode).leaves_drawing(sent, can_draw == "1") {
        Ok(true) => "RENDER",
        Ok(false) => "STORE_UPLOAD",
        Err(Refused::Picture) => "REFUSE_UPLOAD_DISABLED",
        Err(Refused::Scene) => "REFUSE_RENDER_DISABLED",
        Err(Refused::NothingToDrawWith) => "REFUSE_RENDER_UNAVAILABLE",
        Err(Refused::Unknown) => "REFUSE_UNKNOWN",
    }
}

/// A picture of eight by six points at half its size, as `alpha red green blue` for each point.
fn halved(is_clear: bool) -> String {
    let points = (0..6_u8).flat_map(|y| {
        (0..8_u8).map(move |x| {
            let alpha = if y == 3 && is_clear { 128 } else { 255 };
            [x * 30, y * 40, x * y, alpha]
        })
    });
    let whole = Picture {
        width: 8,
        height: 6,
        points: points.collect(),
    };
    let half = whole.halved();
    assert_eq!((half.width, half.height), (4, 3));
    let points = half.points.iter();
    let points: Vec<String> = points
        .map(|[red, green, blue, alpha]| format!("{alpha:02x}{red:02x}{green:02x}{blue:02x}"))
        .collect();
    points.join(" ")
}

fn answer(what: &str) -> String {
    use std::fmt::Write as _;
    let words: Vec<&str> = what.split(' ').collect();
    let packet = match words[..] {
        ["photo"] => packet::photo("7_12.png"),
        ["photo", "none"] => packet::photo(""),
        ["thumbnail", is_there] => packet::thumbnail(is_there == "1"),
        ["prices"] => {
            let mut care = House::default().camera;
            (care.credits, care.points, care.publish_points) = (1, 2, 3);
            (care.currency, care.publish_currency) = (Currency::new(4), Currency::new(5));
            packet::prices(&care)
        }
        ["bought", is_theirs] => packet::bought(is_theirs == "1"),
        ["published"] => packet::published(Published::Done("http://é/7_12.png")),
        ["published", "wait"] => packet::published(Published::Wait(17, "http://x/7_12.png")),
        ["published", _] => packet::published(Published::Failed),
        ["entered"] => packet::entered(None),
        ["entered", why] => packet::entered(Some(why)),
        _ => {
            let number = |word: &str| word.parse::<usize>().unwrap();
            let text = match words[..] {
                ["says", signs, name] => described(
                    SIGNS[number(signs)],
                    (1234, 56, "http://x/7_1234.png"),
                    (7, NAMES[number(name)]),
                ),
                ["by", data] => photographer(DATA[number(data)])
                    .unwrap_or_default()
                    .to_string(),
                ["sent", head, mode, can_draw] => decided(head, mode, can_draw).to_owned(),
                ["halved", kind] => halved(kind == "clear"),
                _ => panic!("{what} is not known"),
            };
            return text.bytes().fold(String::new(), |mut hex, byte| {
                write!(hex, "{byte:02x}").unwrap();
                hex
            });
        }
    };
    hex(&packet.unwrap())
}

#[test]
#[ignore = "camera.txt is made, and is still to be put into tests/golden by hand"]
fn photos_are_as_the_emulator_has_them() {
    let path = std::env::var("POLARIS_CAMERA_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/camera.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let mut count = 0;
    for line in golden.lines().filter(|line| !line.starts_with('#')) {
        let (what, right) = line.split_once('\t').unwrap();
        assert_eq!(answer(what), right, "{what}");
        count += 1;
    }
    assert_eq!(count, 158);
}
