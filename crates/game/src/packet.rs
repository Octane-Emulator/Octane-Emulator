//! What a room tells its clients.
//!
//! A packet is put together once and shared by everybody it goes to. The layouts are the reference
//! implementation's, checked byte for byte against what its own composers write.

use core::fmt;
use std::sync::Arc;

use polaris_protocol::{Header, PacketWriter, WriteError};

use crate::height;
use crate::layout::Layout;
use crate::profile::{Gender, GroupRole, Profile};
use crate::unit::{StatusRecord, Unit};

const HOTEL_VIEW: Header = Header::new(122);
const USERS: Header = Header::new(374);
const FLOOR_MODEL: Header = Header::new(1301);
const USER_STATUS: Header = Header::new(1640);
const USER_IDLE: Header = Header::new(1797);
const USER_REMOVED: Header = Header::new(2661);
const HEIGHT_MAP: Header = Header::new(2753);

/// The kind of unit a record describes: a user, as opposed to a pet or a bot.
const KIND_USER: i32 = 1;

/// A finished packet, framed and ready to send. Cloning it shares the bytes.
#[derive(Clone, PartialEq, Eq)]
pub struct Packet {
    header: Header,
    frame: Arc<[u8]>,
}

impl Packet {
    fn finish(writer: PacketWriter) -> Result<Self, WriteError> {
        let header = writer.header();
        Ok(Self {
            header,
            frame: writer.finish()?.into(),
        })
    }

    /// Which packet it is.
    #[must_use]
    pub const fn header(&self) -> Header {
        self.header
    }

    /// The whole frame, length prefix included.
    #[must_use]
    pub fn frame(&self) -> &[u8] {
        &self.frame
    }
}

impl fmt::Debug for Packet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Packet")
            .field("header", &self.header)
            .field("bytes", &self.frame.len())
            .finish()
    }
}

/// Sends the client back to the hotel view.
///
/// # Errors
///
/// None that can happen: the packet has no body.
pub fn hotel_view() -> Result<Packet, WriteError> {
    Packet::finish(PacketWriter::with_capacity(HOTEL_VIEW, 0))
}

/// How high things stand on each square, and where nothing may be stacked.
///
/// For a model with a row of the wrong length this differs from the reference implementation, which
/// leaves such rows out of the count of squares, works the width out from that count, and then sends
/// every square after all. One model it ships has such a row, `the_den`: its clients are told of a
/// floor 15 wide where it is 16, and read every row but the first out of step.
///
/// # Errors
///
/// [`WriteError`] when the packet comes out too large to send.
pub fn height_map(layout: &Layout) -> Result<Packet, WriteError> {
    let width = i32::from(layout.width());
    let squares = width * i32::from(layout.length());
    let bytes = usize::from(layout.width()) * usize::from(layout.length()) * 2;

    let mut packet = PacketWriter::with_capacity(HEIGHT_MAP, bytes + 8);
    packet.write_i32(width);
    packet.write_i32(squares);
    for tile in layout.tiles() {
        packet.write_i16(tile.height_code());
    }
    Packet::finish(packet)
}

/// The floor itself, which the client draws. `wall_height` is `-1` for walls as high as the floor
/// makes them.
///
/// # Errors
///
/// [`WriteError`] when the model is too long to send.
pub fn floor_model(layout: &Layout, wall_height: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(FLOOR_MODEL, layout.map().len() + 7);
    // Which of its two scales the client starts from: true is 32, false 64.
    packet.write_bool(true);
    packet.write_i32(wall_height);
    packet.write_string(layout.map())?;
    Packet::finish(packet)
}

/// Who is in the room, or who has just come in.
///
/// # Errors
///
/// [`WriteError`] when somebody has a text too long to send, or there are too many of them.
pub fn users<'a, People>(people: People) -> Result<Packet, WriteError>
where
    People: IntoIterator<Item = (&'a Profile, &'a Unit)>,
    People::IntoIter: ExactSizeIterator + Clone,
{
    let people = people.into_iter();
    let count = length(people.len());

    let mut packet = PacketWriter::with_capacity(USERS, people.len() * 192);
    packet.write_i32(count);
    for (profile, unit) in people.clone() {
        user(&mut packet, profile, unit)?;
    }

    // Added to the packet later than the rest, and so written after the last record: a client that
    // knows nothing of them reads what it knows and leaves these.
    packet.write_i32(count);
    for (profile, unit) in people.clone() {
        packet.write_i32(unit.id());
        packet.write_i32(profile.pose.direction);
        packet.write_i32(profile.pose.offset_x);
        packet.write_i32(profile.pose.offset_y);
    }
    packet.write_i32(count);
    for (profile, unit) in people {
        packet.write_i32(unit.id());
        packet.write_i32(match profile.group_role {
            GroupRole::None => 0,
            GroupRole::Admin => 1,
            GroupRole::Owner => 2,
            GroupRole::Member => 3,
        });
    }
    Packet::finish(packet)
}

/// One user's record.
fn user(packet: &mut PacketWriter, profile: &Profile, unit: &Unit) -> Result<(), WriteError> {
    packet.write_i32(profile.id);
    packet.write_string(&profile.name)?;
    packet.write_string(&profile.motto)?;
    packet.write_i32(profile.backdrop.background);
    packet.write_i32(profile.backdrop.stand);
    packet.write_i32(profile.backdrop.overlay);
    packet.write_i32(profile.backdrop.card);
    packet.write_string(&profile.figure)?;

    packet.write_i32(unit.id());
    packet.write_i32(i32::from(unit.position().x));
    packet.write_i32(i32::from(unit.position().y));
    packet.write_string(&height::text(unit.height()))?;
    packet.write_i32(i32::from(unit.body().rotation()));

    packet.write_i32(KIND_USER);
    packet.write_string(match profile.gender {
        Gender::Male => "M",
        Gender::Female => "F",
    })?;
    if let Some(group) = &profile.favourite_group {
        packet.write_i32(group.id);
        // The group's status, which is only ever this.
        packet.write_i32(1);
        packet.write_string(&group.name)?;
    } else {
        packet.write_i32(-1);
        packet.write_i32(-1);
        packet.write_string("")?;
    }
    // A figure for the swimming pool, which nobody has.
    packet.write_string("")?;
    packet.write_i32(profile.achievement_score);
    // Whether they are a moderator. The reference implementation says so of everybody.
    packet.write_bool(true);

    let style = &profile.name_style;
    packet.write_string(&style.icon)?;
    packet.write_string(&style.prefix)?;
    packet.write_string(&style.prefix_colour)?;
    packet.write_string(&style.prefix_icon)?;
    packet.write_string(&style.prefix_effect)?;
    packet.write_string(&style.prefix_font)?;
    packet.write_string(&style.order)?;
    packet.write_i32(profile.badge_rank.unwrap_or(-1));

    // How they came in, and by which teleporter. Everybody comes by the door until there are items.
    packet.write_string("door")?;
    packet.write_i32(0);
    packet.write_i32(profile.backdrop.border);
    Ok(())
}

/// Where units are going and what they are doing.
///
/// # Errors
///
/// [`WriteError`] when there are too many of them to send.
pub fn user_status(records: &[StatusRecord]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(USER_STATUS, 4 + records.len() * 48);
    packet.write_i32(length(records.len()));
    for record in records {
        packet.write_i32(record.id);
        packet.write_i32(i32::from(record.position.x));
        packet.write_i32(i32::from(record.position.y));
        packet.write_string(&record.height)?;
        packet.write_i32(i32::from(record.head.rotation()));
        packet.write_i32(i32::from(record.body.rotation()));
        packet.write_string(&record.statuses)?;
    }
    Packet::finish(packet)
}

/// A unit fell asleep or woke up.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn user_idle(unit: i32, asleep: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(USER_IDLE, 5);
    packet.write_i32(unit);
    packet.write_bool(asleep);
    Packet::finish(packet)
}

/// A unit left the room. The client reads its number as text.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes.
pub fn user_removed(unit: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(USER_REMOVED, 13);
    packet.write_string(&unit.to_string())?;
    Packet::finish(packet)
}

/// A count as the wire has it. One too large for it is a packet too large to send in any case.
fn length(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}
