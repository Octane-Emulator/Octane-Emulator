//! Floor plans that people draw for their rooms, as their clients send them.

use polaris_game::{Hindrance, Redrawing};
use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::RoomRecord;
use crate::house::Settings;

const DOOR: Header = Header::new(1664);
const FLOOR_THICKNESS: Header = Header::new(3786);
/// What the client calls it when a plan cannot be had.
const REFUSED: &str = "floorplan_editor.error";

/// How large a floor plan may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    /// How long and how wide.
    pub side: usize,
    /// How many squares.
    pub area: usize,
    /// Whether it has to have a floor somewhere.
    pub needs_floor: bool,
}

impl Default for Bounds {
    fn default() -> Self {
        Self {
            side: 64,
            area: 4_096,
            needs_floor: false,
        }
    }
}

impl Bounds {
    pub(crate) fn read(settings: &Settings) -> Self {
        let otherwise = Self::default();
        Self {
            side: settings.number("hotel.floorplan.max.widthlength", otherwise.side),
            area: settings.number("hotel.floorplan.max.totalarea", otherwise.area),
            needs_floor: settings.flag("hotel.room.floorplan.check.enabled", false),
        }
    }
}

/// Why a plan is not looked at any further.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Flaw {
    /// It is none that a client makes, which nobody is told.
    Unreadable,
    /// It is wrong in all the ways this says, in words the client fills in.
    Wrong(String),
}

/// Reads a plan somebody has drawn, and finds what is wrong with it.
///
/// # Errors
///
/// [`Flaw`] when a room cannot have it.
pub fn check(mut drawn: Redrawing, bounds: Bounds) -> Result<Redrawing, Flaw> {
    let is_sign = |sign: char| sign.is_ascii_alphanumeric() || sign == '\r';
    if drawn.map.len() > bounds.area.saturating_add(bounds.side) || !drawn.map.chars().all(is_sign)
    {
        return Err(Flaw::Unreadable);
    }
    drawn.map = drawn.map.replace('X', "x");
    let rows: Vec<&str> = drawn.map.trim_end_matches('\r').split('\r').collect();
    let width = rows.first().map_or(0, |row| row.len());
    let is_even = rows.iter().all(|row| row.len() == width);
    if rows.len() > bounds.side || width == 0 || width > bounds.side || !is_even {
        return Err(Flaw::Unreadable);
    }

    let mut wrong = Vec::new();
    if rows.len().saturating_mul(width) > bounds.area {
        let (what, most, tiles) = (message("too_large_area"), message("max"), message("tiles"));
        wrong.push(format!("{what} ({most} {} {tiles})", bounds.area));
    }
    let mut find = |is_wrong: bool, what: &str| {
        if is_wrong {
            wrong.push(message(what));
        }
    };
    let has_floor = drawn.map.chars().any(|sign| sign != 'x' && sign != '\r');
    find(bounds.needs_floor && !has_floor, "effective_height_is_0");
    let (x, y) = (usize::try_from(drawn.door.0), usize::try_from(drawn.door.1));
    let door = x.ok().zip(y.ok());
    let door = door.and_then(|(x, y)| rows.get(y)?.as_bytes().get(x));
    find(door.is_none(), "entry_tile_outside_map");
    find(door == Some(&b'x'), "entry_not_on_tile");
    find(
        !(0..=7).contains(&drawn.direction),
        "invalid_entry_tile_direction",
    );
    find(!(-2..=1).contains(&drawn.walls), "invalid_wall_thickness");
    find(!(-2..=1).contains(&drawn.floor), "invalid_floor_thickness");
    find(
        !(-1..=15).contains(&drawn.height),
        "invalid_walls_fixed_height",
    );
    if wrong.is_empty() {
        Ok(drawn)
    } else {
        Err(Flaw::Wrong(wrong.join("<br />")))
    }
}

/// What the client has the words for.
fn message(what: &str) -> String {
    format!("${{notification.floorplan_editor.error.message.{what}}}")
}

/// Why a room does not get a plan, for the client to say.
#[must_use]
pub fn hindrance(why: Hindrance) -> String {
    match why {
        Hindrance::Taken(at) => {
            let what = message("change_blocked_by_room_item");
            format!("{what} ({}, {})", at.x, at.y)
        }
        Hindrance::TooMany(count) => format!(
            "Too many items would be picked up ({count} > {}). Remove some furniture manually and save again.",
            Hindrance::MOST
        ),
    }
}

/// Tells somebody why a room does not get the plan they drew.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn refused(why: &str) -> Result<Packet, WriteError> {
    crate::shop::notice::notice(REFUSED, &[("message", why)])
}

/// Where the door of a room is, and which way it is entered.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn door((x, y): (i32, i32), direction: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(DOOR);
    packet.write_i32(x);
    packet.write_i32(y);
    packet.write_i32(direction);
    Packet::seal(packet)
}

/// How thick the floor and the walls are, for whoever draws a plan.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn thickness(room: &RoomRecord) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(FLOOR_THICKNESS);
    packet.write_bool(room.hides_walls);
    packet.write_i32(room.floor_thickness);
    packet.write_i32(room.wall_thickness);
    Packet::seal(packet)
}
