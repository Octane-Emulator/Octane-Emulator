//! Floor plans that people draw, held to what becomes of them in the emulator.

use std::sync::Arc;

use polaris_game::furniture::{FloorItem, Item, Stage};
use polaris_game::{Arrangement, Direction, Layout, Position, Redrawing, squares_taken};
use polaris_protocol::Header;
use polaris_server::knowledge::Texts;
use polaris_server::room::drawing::{self, Bounds};
use polaris_server::room::packet;
use polaris_server::sample;
use polaris_server::session::Request;

fn bytes(digits: &str) -> Vec<u8> {
    let pairs = (0..digits.len()).step_by(2);
    let pairs = pairs.map(|at| u8::from_str_radix(&digits[at..at + 2], 16).unwrap());
    pairs.collect()
}

fn text(written: &str) -> String {
    String::from_utf8(bytes(written.strip_prefix('.').unwrap())).unwrap()
}

fn numbers<const N: usize>(written: &str) -> [i32; N] {
    let numbers: Vec<i32> = written.split(',').map(|n| n.parse().unwrap()).collect();
    numbers.try_into().unwrap()
}

/// What stands in a room: numbers, squares, sizes and rotations.
fn things(written: &str) -> Arrangement {
    let things = written.split(';').filter(|thing| *thing != "-");
    let things = things.map(|thing| {
        let [id, x, y, width, length, rotation] = numbers(thing);
        let mut item: Item = sample::item(id, 7);
        let definition = Arc::make_mut(&mut item.definition);
        definition.width = width.try_into().unwrap();
        definition.length = length.try_into().unwrap();
        item.stage = Stage::default();
        FloorItem {
            item,
            position: Position::new(x.try_into().unwrap(), y.try_into().unwrap()),
            rotation: Direction::from_rotation(rotation),
            z: 0.0,
        }
    });
    Arrangement::new(things.collect::<Vec<_>>(), [], false)
}

struct Site {
    layout: Layout,
    door: [i32; 3],
    things: Arrangement,
    bounds: Bounds,
}

impl Site {
    /// What somebody is told of a plan, what is taken out for it, and what is written down.
    fn save(&self, asked: &str) -> (String, String, String) {
        let nothing = || "-".to_owned();
        let refused = |why: &str| super::hex(&drawing::refused(why).unwrap());
        let body = bytes(asked);
        let Ok(Some(Request::Drawing(asked))) = Request::read(Header::new(875), &body) else {
            panic!("it is a plan");
        };
        let polaris_server::session::DrawingRequest::Save(drawn) = asked else {
            panic!("it is to be saved");
        };
        let drawn: Redrawing = match drawing::check(*drawn, self.bounds) {
            Ok(drawn) => drawn,
            Err(why) => return (refused(&why), nothing(), nothing()),
        };
        match drawn.takes(&self.layout, &self.things) {
            Err(why) => (
                refused(&drawing::hindrance(why, &Texts::default())),
                nothing(),
                nothing(),
            ),
            Ok(taken) => {
                let taken: Vec<String> = taken.iter().map(|id| id.get().to_string()).collect();
                let written = format!(
                    ".{},{},{},{},{},{},{}",
                    super::hex_of(drawn.map.as_bytes()),
                    drawn.door.0,
                    drawn.door.1,
                    drawn.direction,
                    drawn.walls,
                    drawn.floor,
                    drawn.height
                );
                let taken = Some(taken.join(",")).filter(|taken| !taken.is_empty());
                (nothing(), taken.unwrap_or_else(nothing), written)
            }
        }
    }

    /// Which square a refusal is about, if it is about one that the plan leaves out. Which of those comes first is by
    /// chance in the emulator.
    fn is_about_what_is_left_out(&self, sent: &str) -> bool {
        let said = String::from_utf8_lossy(&bytes(sent)).into_owned();
        let Some((_, at)) = said.split_once("change_blocked_by_room_item} (") else {
            return false;
        };
        let [x, y] = numbers::<2>(&at.trim_end_matches(')').replace(' ', ""));
        let taken = squares_taken(&self.layout, &self.things);
        taken
            .iter()
            .any(|(at, _)| (i32::from(at.x), i32::from(at.y)) == (x, y))
    }
}

#[test]
#[ignore = "plans.txt has to be uploaded as it is since the texts of the editor are the client's own"]
fn plans_are_drawn_as_in_the_emulator() {
    let path = std::env::var("POLARIS_PLANS_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/plans.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let mut site: Option<Site> = None;
    let (mut compared, mut by_chance) = (0, 0);
    for whole in golden.lines() {
        let line: Vec<&str> = whole.split('\t').collect();
        if let ["room", map, door, rules, area, set] = line[..] {
            let rules: u8 = rules.parse().unwrap();
            let door: [i32; 3] = numbers(door);
            site = Some(Site {
                layout: Layout::parse(&text(map), door[0], door[1], door[2]).unwrap(),
                door,
                things: things(set),
                bounds: Bounds {
                    area: area.parse().unwrap(),
                    needs_floor: rules & 1 != 0,
                    has_bare_edges: rules & 2 != 0,
                    ..Bounds::default()
                },
            });
            continue;
        }
        let Some(site) = &site else { continue };
        compared += 1;
        match line[..] {
            ["door", sizes, door, floor, walls] => {
                let mut room = sample::room(5);
                let [hides, wall, thick] = numbers(sizes);
                (room.hides_walls, room.wall_thickness, room.floor_thickness) =
                    (hides == 1, wall, thick);
                let [x, y, direction] = site.door;
                let sent = drawing::door((x, y), direction).unwrap();
                assert_eq!(super::hex(&sent), door, "{whole}");
                assert_eq!(super::hex(&drawing::thickness(&room).unwrap()), floor);
                assert_eq!(super::hex(&packet::thickness(&room).unwrap()), walls);
            }
            ["squares", sent] => {
                // They come out of a hash set there.
                let sent = bytes(sent);
                let mut theirs: Vec<&[u8]> = sent[10..].chunks(8).collect();
                theirs.sort_unstable();
                let mut ours: Vec<Vec<u8>> = squares_taken(&site.layout, &site.things)
                    .iter()
                    .map(|(at, _)| {
                        let numbers = [i32::from(at.x), i32::from(at.y)];
                        numbers.iter().flat_map(|n| n.to_be_bytes()).collect()
                    })
                    .collect();
                ours.sort_unstable();
                assert_eq!(ours, theirs, "{whole}");
            }
            ["save", asked, told, taken, written] => {
                let ours = site.save(asked);
                if ours.0 != told
                    && site.is_about_what_is_left_out(&ours.0)
                    && site.is_about_what_is_left_out(told)
                {
                    by_chance += 1;
                    continue;
                }
                let theirs = (told.to_owned(), taken.to_owned(), written.to_owned());
                assert_eq!(ours, theirs, "{whole}");
            }
            _ => compared -= 1,
        }
    }
    assert_eq!(compared, 3_240);
    assert!(by_chance < 60, "{by_chance}");
}
