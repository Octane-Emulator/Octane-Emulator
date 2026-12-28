//! Which ways furniture can face, and what comes of turning it.
//!
//! In `tests/golden/furniture_facings.txt` a `<` is followed by the description in a drawing and a `=` by
//! the ways it says there are. Then come lots of ways: `set 0,2 4 2` has two, of which the usual one is to
//! be south, which it cannot face. Each `way` after that is a way it might face, turned clockwise and the
//! other way, where it is turned to go that way (`-` is not at all), how it comes to face when somebody puts
//! it down like that, and what it is turned to that faces 0, 3 and 6 and is to face that way again.

use polaris_game::Direction;
use polaris_game::furniture::Facings;
use polaris_server::furniture::drawing;

const GOLDEN: &str = include_str!("../golden/furniture_facings.txt");

/// The directions in a list of numbers, leaving out what is none.
fn directions(numbers: &str) -> impl Iterator<Item = Direction> {
    let numbers = numbers.split(',').filter_map(|number| number.parse().ok());
    let is = |number: i32| move |way: &Direction| i32::from(way.rotation()) == number;
    numbers.filter_map(move |number: i32| Direction::ALL.into_iter().find(is(number)))
}

fn name(way: Option<Direction>) -> String {
    way.map_or_else(|| "-".to_owned(), |way| way.rotation().to_string())
}

#[test]
fn a_drawing_says_the_same_ways() {
    let mut description = None;
    let mut compared = 0;
    for line in GOLDEN.lines() {
        if let Some(text) = line.strip_prefix("< ") {
            description = Some(serde_json::from_str(text).unwrap());
        } else if let Some(theirs) = line.strip_prefix("= ") {
            let ours = drawing::ways(&description.take().unwrap());
            let theirs: Vec<_> = directions(theirs).collect();
            assert_eq!(ours, theirs, "{line}");
            compared += 1;
        }
    }
    assert_eq!(compared, 18);
}

#[test]
fn furniture_is_turned_the_same() {
    let mut facings = None;
    let mut compared = 0;
    for line in GOLDEN.lines() {
        let words: Vec<&str> = line.split(' ').collect();
        match *words.as_slice() {
            ["set", ways, usual, count] => {
                let made = Facings::new(directions(ways), directions(usual).next()).unwrap();
                assert_eq!(made.iter().count().to_string(), count, "{line}");
                assert_eq!(made.is_single(), count == "1", "{line}");
                facings = Some(made);
            }
            ["way", number, ref theirs @ ..] => {
                let facings = facings.unwrap();
                let number: i32 = number.parse().unwrap();
                let way = Direction::from_rotation(number);
                let is_way = (0..8).contains(&number);
                let was = u8::try_from(number).unwrap_or(u8::MAX);
                let back = |now: i32| facings.restored(Direction::from_rotation(now), was);
                let ours = [
                    is_way.then(|| facings.turned(way, true)),
                    is_way.then(|| facings.turned(way, false)),
                    facings.heading(way),
                    Some(facings.placed(way)),
                    Some(back(0)),
                    Some(back(3)),
                    Some(back(6)),
                ];
                for (index, (ours, theirs)) in ours.into_iter().zip(theirs).enumerate() {
                    // Nothing here faces a way that is none, so nothing is turned from one. Nor is anything
                    // put down facing one: what a client sends has been made a way by then.
                    if is_way || ![0, 1, 3].contains(&index) {
                        assert_eq!(name(ours), *theirs, "{line}, {index}");
                    }
                }
                compared += 1;
            }
            _ => {}
        }
    }
    assert!(compared > 400, "{compared}");
}
