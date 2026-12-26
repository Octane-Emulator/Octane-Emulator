//! Holds the drawing of badges to what the reference implementation answered.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::collections::HashMap;
use std::str::{FromStr, Split};

use polaris_badge::{BadgeCode, Colour, Element, Elements, Picture, Pixel, Place, SIZE};

/// What the reference implementation answered. Its opening comment says how to read it.
const GOLDEN: &str = include_str!("golden/badges.txt");

/// The elements the reference implementation ships, as its database has them.
const SHIPPED: &str = include_str!("shipped/guilds_elements.csv");

/// What a line of [`GOLDEN`] says after its first word.
struct Fields(Split<'static, char>);

impl Fields {
    fn text(&mut self) -> &'static str {
        self.0.next().unwrap()
    }

    fn read<T: FromStr>(&mut self) -> T {
        let text = self.text();
        text.parse().unwrap_or_else(|_| panic!("{text}"))
    }

    fn pixel(&mut self) -> Pixel {
        pixel(self.text())
    }
}

/// Every line of [`GOLDEN`] that starts with this word. There have to be some.
fn lines(kind: &str) -> impl Iterator<Item = Fields> {
    let lines: Vec<Fields> = GOLDEN
        .lines()
        .map(|line| Fields(line.split('\t')))
        .filter_map(|mut fields| (fields.text() == kind).then_some(fields))
        .collect();
    assert!(!lines.is_empty(), "no {kind}");
    lines.into_iter()
}

/// A pixel, written with how solid it is in front.
fn pixel(text: &str) -> Pixel {
    let [alpha, red, green, blue] = u32::from_str_radix(text, 16).unwrap().to_be_bytes();
    [red, green, blue, alpha]
}

/// Pixels, those in a row that are the same written once with their number.
fn pixels(text: &str) -> Vec<Pixel> {
    text.split(' ')
        .flat_map(|run| {
            let (count, colour) = run.split_once('*').unwrap_or(("1", run));
            vec![pixel(colour); count.parse().unwrap()]
        })
        .collect()
}

fn shipped() -> Elements {
    let pictures: HashMap<&str, Picture> = lines("picture")
        .map(|mut line| {
            let name = line.text();
            let (width, height) = (line.read(), line.read());
            let picture = Picture::new(width, height, pixels(line.text())).unwrap();
            (name, picture)
        })
        .collect();
    let mut elements = Elements::default();
    for row in SHIPPED.lines().skip(1) {
        let [id, first, second, kind, _] = row.split(',').collect::<Vec<_>>()[..] else {
            panic!("{row}")
        };
        let id = id.parse().unwrap();
        let element = || Element {
            tinted: pictures.get(first).cloned(),
            plain: pictures.get(second).cloned(),
        };
        match kind {
            "base" => drop(elements.bases.insert(id, element())),
            "symbol" => drop(elements.symbols.insert(id, element())),
            "base_color" => drop(elements.colours.insert(id, Colour::from_hex(first))),
            _ => {}
        }
    }
    elements
}

#[test]
fn the_same_texts_are_badge_codes() {
    for mut line in lines("code") {
        let code = line.text().replace("\\n", "\n");
        let is_one: bool = line.read();
        assert_eq!(BadgeCode::from_str(&code).is_ok(), is_one, "{code:?}");
    }
}

#[test]
fn colours_are_read_the_same() {
    for mut line in lines("colour") {
        let text = line.text();
        let [red, green, blue, _] = line.pixel();
        assert_eq!(Colour::from_hex(text), Colour([red, green, blue]), "{text}");
    }
}

#[test]
fn parts_go_to_the_same_place() {
    for mut line in lines("place") {
        let digit = line.read();
        let (width, height) = (line.read(), line.read());
        let corner = (line.read(), line.read());
        let ours = Place::of(digit).corner(width, height);
        assert_eq!(ours, corner, "{width} by {height} at {digit}");
    }
}

/// The elements of a hotel that has one base, and draws it in colour 0 at the top left.
fn only(base: Element) -> Elements {
    let mut elements = Elements::default();
    elements.bases.insert(0, base);
    elements
}

#[test]
fn every_shade_is_tinted_the_same_by_every_other() {
    let shades = (0..=255).map(|shade| [shade, shade, shade, 255]);
    let mut hotel = only(Element {
        tinted: Picture::new(16, 16, shades.collect()),
        plain: None,
    });
    let code = "b000000".parse().unwrap();
    for mut line in lines("tint") {
        let by: u8 = line.read();
        hotel.colours.insert(0, Colour([by; 3]));
        let badge = hotel.draw(&code).unwrap();
        let rows = badge.pixels().chunks(SIZE).take(16);
        let ours = rows.flat_map(|row| &row[..16]).fold(
            String::new(),
            |shades, &[shade, green, blue, alpha]| {
                assert_eq!([green, blue, alpha], [shade, shade, 255]);
                shades + &format!("{shade:02x}")
            },
        );
        assert_eq!(ours, line.text(), "by {by}");
    }
}

/// Two pixels one over the other, on a badge with nothing on it.
#[test]
fn what_can_be_seen_through_mixes_the_same() {
    let code = "b000000s000000".parse().unwrap();
    for mut line in lines("pile") {
        let [below, above, mixed] = [line.pixel(), line.pixel(), line.pixel()];
        let element = |pixel| Element {
            tinted: None,
            plain: Picture::new(1, 1, vec![pixel]),
        };
        let mut hotel = only(element(below));
        hotel.symbols.insert(0, element(above));
        let ours = hotel.draw(&code).unwrap().pixels()[0];
        // It does not matter what colour it is that is not there.
        if ours[3] != 0 || mixed[3] != 0 {
            assert_eq!(ours, mixed, "{above:?} over {below:?}");
        }
    }
}

#[test]
fn badges_are_drawn_pixel_for_pixel() {
    let hotel = shipped();
    for mut line in lines("badge") {
        let code = line.text();
        let badge = line.text();
        let ours = hotel.draw(&code.parse().unwrap());
        let theirs = (badge != "none").then(|| pixels(badge));
        let Some((ours, theirs)) = ours.as_ref().map(Picture::pixels).zip(theirs.as_deref()) else {
            assert_eq!(ours.is_none(), theirs.is_none(), "{code}");
            continue;
        };
        let differs = ours
            .iter()
            .zip(theirs)
            .position(|(ours, theirs)| ours != theirs);
        let at = differs.map(|at| (at % SIZE, at.div_euclid(SIZE), ours[at], theirs[at]));
        assert_eq!(at, None, "{code}");
        assert_eq!(ours.len(), theirs.len(), "{code}");
    }
}
