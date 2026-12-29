//! What a room tells its clients, held to the reference implementation byte for byte.
//!
//! `tests/golden/packets.txt` and `orders.txt` hold whole frames written by the emulator's own
//! composers, over made-up floors, users and units.

use polaris_game::floor::Tells;
use polaris_game::floor::height;
use polaris_game::room::packet;
use polaris_game::room::profile::{Backdrop, Gender, Group, GroupRole, NameStyle, Pose};
use polaris_game::{Direction, Entrance, Layout, Position, Profile, Status, StatusRecord, Unit};
use polaris_protocol::Packet;

const GOLDEN: &str = include_str!("../../golden/packets.txt");
const ORDERS: &str = include_str!("../../golden/orders.txt");

/// The fields of one line, taken in order.
struct Fields(std::vec::IntoIter<&'static str>);

impl Fields {
    fn text(&mut self) -> String {
        self.0.next().expect("another field").to_owned()
    }

    fn read<T: std::str::FromStr>(&mut self) -> T {
        let field = self.text();
        field
            .parse()
            .unwrap_or_else(|_| panic!("a field that cannot be read: {field:?}"))
    }

    fn direction(&mut self) -> Direction {
        Direction::from_rotation(self.read())
    }

    fn position(&mut self) -> Position {
        Position::new(self.read(), self.read())
    }
}

/// Every line, by the word it starts with.
fn lines() -> impl Iterator<Item = (&'static str, Fields)> {
    lines_of(GOLDEN)
}

fn lines_of(golden: &'static str) -> impl Iterator<Item = (&'static str, Fields)> {
    golden
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| {
            let mut fields = line.split('\t').collect::<Vec<_>>().into_iter();
            (fields.next().expect("a kind"), Fields(fields))
        })
}

fn hex(packet: &Packet) -> String {
    use std::fmt::Write;
    packet.frame().iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").expect("writing to a string");
        hex
    })
}

#[test]
fn a_floor_is_described_as_the_emulator_describes_it() {
    let mut compared = 0;
    let mut ragged = 0;

    for (_, mut line) in lines().filter(|(kind, _)| *kind == "model") {
        let (door_x, door_y, direction, wall_height) =
            (line.read(), line.read(), line.read(), line.read());
        let model = line.text().replace("\\r", "\r").replace("\\n", "\n");
        let (height_map, floor_model) = (line.text(), line.text());

        let Ok(layout) = Layout::parse(&model, door_x, door_y, direction) else {
            // All wall and the door outside it: the emulator makes a room nobody can enter.
            assert!(model.chars().all(|c| "xX\r\n".contains(c)), "{model:?}");
            continue;
        };
        let ours = hex(&packet::height_map(&layout, Tells::Stacks).unwrap());
        let width = usize::from(layout.width());
        let is_even = layout
            .map()
            .trim_end_matches('\r')
            .split('\r')
            .all(|row| row.chars().count() == width);

        if is_even {
            assert_eq!(ours, height_map, "{model:?}");
            compared += 1;
        } else {
            // The emulator counts the squares wrongly here, and sends them all the same. Skips the
            // length, the header and the two counts.
            assert_ne!(ours, height_map, "{model:?}");
            assert_eq!(ours.get(28..), height_map.get(28..), "{model:?}");
            ragged += 1;
        }
        let ours = packet::floor_model(&layout, wall_height).unwrap();
        assert_eq!(hex(&ours), floor_model, "{model:?}");
    }

    assert!(compared > 150, "only {compared} floors compared");
    assert!(ragged > 5, "only {ragged} uneven floors compared");
}

fn profile(line: &mut Fields) -> Profile {
    let id = line.read();
    let name = line.text();
    let motto = line.text();
    let backdrop = Backdrop {
        background: line.read(),
        stand: line.read(),
        overlay: line.read(),
        card: line.read(),
        border: line.read(),
    };
    let figure = line.text();
    let gender = match line.text().as_str() {
        "M" => Gender::Male,
        "F" => Gender::Female,
        other => panic!("a gender that is neither: {other}"),
    };
    let group = Group {
        id: line.read(),
        name: line.text(),
        ..Group::default()
    };
    let achievement_score = line.read();
    let name_style = NameStyle {
        icon: line.text(),
        prefix: line.text(),
        prefix_colour: line.text(),
        prefix_icon: line.text(),
        prefix_effect: line.text(),
        prefix_font: line.text(),
        order: line.text(),
    };
    let badge_rank = Some(line.read()).filter(|&rank: &i32| rank != -1);
    let pose = Pose {
        direction: line.read(),
        offset_x: line.read(),
        offset_y: line.read(),
    };

    Profile {
        id,
        name,
        motto,
        figure,
        gender,
        backdrop,
        pose,
        name_style,
        favourite_group: Some(group).filter(|group| group.id != 0),
        // Written at the end of the line, after the unit.
        group_role: GroupRole::None,
        groups: Vec::new(),
        achievement_score,
        badge_rank,
        tags: Vec::new(),
    }
}

#[test]
fn users_are_introduced_as_the_emulator_introduces_them() {
    let mut people: Vec<(Profile, Unit)> = Vec::new();
    let mut rosters = 0;

    for (kind, mut line) in lines() {
        match kind {
            "user" => {
                let mut profile = profile(&mut line);
                let unit = Unit::new(line.read(), line.position(), line.read(), line.direction());
                profile.group_role = match line.read::<u8>() {
                    0 => GroupRole::None,
                    1 => GroupRole::Admin,
                    2 => GroupRole::Owner,
                    3 => GroupRole::Member,
                    other => panic!("a role that is none of them: {other}"),
                };
                people.push((profile, unit));
            }
            "users" => {
                let ours = packet::users(
                    people
                        .iter()
                        .map(|(profile, unit)| (profile, unit, Entrance::Door)),
                );
                assert_eq!(hex(&ours.unwrap()), line.text(), "{people:#?}");
                people.clear();
                rosters += 1;
            }
            _ => {}
        }
    }
    assert_eq!(rosters, 12);
}

#[test]
fn units_are_followed_as_the_emulator_follows_them() {
    let mut records: Vec<StatusRecord> = Vec::new();
    let mut updates = 0;

    for (kind, mut line) in lines() {
        match kind {
            "unit" => {
                let (id, position) = (line.read(), line.position());
                let (height, head, body) = (line.read::<f64>(), line.direction(), line.direction());
                let (key, value) = (line.text(), line.text());

                let mut unit = Unit::new(id, position, height, body);
                if let Some(status) = Status::ALL.iter().find(|status| status.key() == key) {
                    unit.set_status(*status, value);
                } else {
                    assert_eq!(key, "-");
                }
                let record = unit.announce();
                assert_eq!(record.height, height::text(height));
                // A unit's head follows its body; the emulator's here faces wherever it was put.
                records.push(StatusRecord { head, ..record });
            }
            "status" => {
                let ours = packet::user_status(&records).unwrap();
                assert_eq!(hex(&ours), line.text(), "{records:#?}");
                records.clear();
                updates += 1;
            }
            _ => {}
        }
    }
    assert_eq!(updates, 40);
}

#[test]
fn the_small_packets_are_the_emulators() {
    let mut compared = 0;
    for (kind, mut line) in lines() {
        let ours = match kind {
            "removed" => packet::user_removed(line.read()),
            "idle" => packet::user_idle(line.read(), line.read()),
            "hotelview" => packet::hotel_view(),
            _ => continue,
        };
        assert_eq!(hex(&ours.unwrap()), line.text());
        compared += 1;
    }
    assert_eq!(compared, 10);
}

#[test]
fn what_somebody_does_is_told_as_the_emulator_tells_it() {
    let mut compared = 0;
    for (kind, mut line) in lines_of(ORDERS) {
        let unit = line.read();
        let ours = match kind {
            "dance" => packet::dance(unit, line.read()),
            "effect" => packet::effect(unit, line.read()),
            "held" => packet::hand_item(unit, line.read()),
            "action" => packet::action(unit, line.read()),
            "leapt" => {
                let from = (line.position(), line.read());
                packet::leapt(unit, None, from, (line.position(), line.read()))
            }
            other => panic!("no such line: {other}"),
        };
        assert_eq!(hex(&ours.unwrap()), line.text(), "{kind} {unit}");
        compared += 1;
    }
    assert!(compared > 40, "{compared}");
}
