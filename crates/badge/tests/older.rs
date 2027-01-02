//! Codes from before elements had three digits.

use octane_badge::{BadgeCode, Family, Part, Place};

fn part(family: Family, element: u16, colour: u16, place: u16) -> Part {
    Part {
        family,
        element,
        colour,
        place: Place::of(place),
    }
}

#[test]
fn a_code_from_long_ago_is_read() {
    let read = |code: &str| BadgeCode::older(code).map(|code| code.parts().to_vec());
    let old = [
        part(Family::Base, 1, 2, 4),
        part(Family::Symbol, 5, 13, 3),
        part(Family::Symbol, 107, 1, 2),
    ];
    assert_eq!(read("b01024s05133t07012"), Some(old.to_vec()));
    let placeless = [
        part(Family::Base, 5, 3, 0),
        part(Family::Symbol, 9, 11, 4),
        part(Family::Symbol, 5, 1, 0),
    ];
    assert_eq!(read("b0503Xs09114s0501"), Some(placeless.to_vec()));
}

#[test]
fn what_is_no_such_code_is_not() {
    for code in [
        "",
        "b",
        "b010150",
        "b010",
        "b0503Y",
        "b05114X",
        "../b0503X",
        "x05114",
        "b05114b05114b05114b05114b05114b05114b05114b05114b05114b05114b05114",
    ] {
        assert_eq!(BadgeCode::older(code), None, "{code}");
    }
}
