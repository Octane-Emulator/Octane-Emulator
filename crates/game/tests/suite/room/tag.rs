//! Tag, on grass, ice and roller skates.

use polaris_game::furniture::FloorItem;
use polaris_game::{Command, ItemId, Rights};

use polaris_runtime::Room as _;

use super::building::enter;
use super::games::{hear, room_with, thing, walk};
use super::stage::at;

const NOTHING: [&str; 0] = [];

/// A field of two columns, and some poles behind it.
fn field(kind: &str, poles: i32) -> Vec<FloorItem> {
    let squares = (0..3).flat_map(|y| (2..4).map(move |x| at(x, y)));
    let name = format!("{kind}_field");
    let field = (20..).zip(squares);
    let mut things: Vec<_> = field
        .map(|(id, at)| thing(&name, ItemId::new(id), at, ""))
        .collect();
    let name = format!("{kind}_pole");
    let squares = (0..3).map(|y| at(4, y));
    let poles = (1..=poles).zip(squares);
    things.extend(poles.map(|(id, at)| thing(&name, ItemId::new(id), at, "")));
    things
}

#[test]
fn the_first_on_the_ice_is_it_and_touches_somebody_else() {
    let (mut room, _) = room_with(field("icetag", 1));
    let (one, ear) = enter(&mut room, 1, Rights::None);
    walk(&mut room, one, &[(1, 1)]);
    ear.take();
    walk(&mut room, one, &[(2, 1)]);
    let heard = hear(&mut room, &ear, 1);
    assert_eq!(heard, ["you play", "0 wears 39", "0 wears 46"]);

    let (two, _) = enter(&mut room, 2, Rights::None);
    walk(&mut room, two, &[(1, 1), (2, 2)]);
    let heard = hear(&mut room, &ear, 1);
    assert_eq!(heard.last().unwrap(), "1 wears 39");
    // Whoever is not it touches nobody.
    room.apply(Command::Look(two, at(2, 1)));
    assert_eq!(hear(&mut room, &ear, 0), NOTHING);
    room.apply(Command::Look(one, at(2, 2)));
    let heard = hear(&mut room, &ear, 0);
    assert_eq!(heard, ["1 wears 46", "0 wears 39", "item 1 is 1"]);
    assert_eq!(hear(&mut room, &ear, 3), ["item 1 is 0"]);
}

#[test]
fn whoever_steps_off_the_field_plays_no_more_and_the_next_step_makes_another_it() {
    let (mut room, _) = room_with(field("rollerskate", 0));
    let (one, _) = enter(&mut room, 1, Rights::None);
    walk(&mut room, one, &[(1, 1), (2, 1)]);
    let (two, ear) = enter(&mut room, 2, Rights::None);
    walk(&mut room, two, &[(1, 2), (2, 2)]);
    assert_eq!(hear(&mut room, &ear, 1), ["you play", "1 wears 56"]);
    walk(&mut room, one, &[(1, 1)]);
    assert_eq!(hear(&mut room, &ear, 0), ["0 wears 0"]);
    walk(&mut room, two, &[(3, 2)]);
    assert_eq!(hear(&mut room, &ear, 0), ["1 wears 58"]);
}

#[test]
fn there_is_one_who_is_it_for_each_pole() {
    let (mut room, _) = room_with(field("bunnyrun", 2));
    let (one, ear) = enter(&mut room, 1, Rights::None);
    walk(&mut room, one, &[(1, 1), (2, 1)]);
    let (two, _) = enter(&mut room, 2, Rights::None);
    let (three, _) = enter(&mut room, 3, Rights::None);
    walk(&mut room, two, &[(1, 2), (2, 2)]);
    walk(&mut room, three, &[(1, 1), (2, 0)]);
    hear(&mut room, &ear, 1);
    // Both are it, so that the third is instead of whoever touches them.
    room.apply(Command::Look(one, at(2, 0)));
    let heard = hear(&mut room, &ear, 0);
    assert_eq!(heard, ["2 wears 68", "0 wears 0", "item 1 is 1"]);
}
