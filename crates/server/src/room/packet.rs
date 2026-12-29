//! What a client is told of a room before it is in it, and at the door.
//!
//! What it is told by the room itself is in [`polaris_game::room::packet`].

use polaris_game::Rights;
use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::line::{Aim, Position};
use super::{Papers, RoomRecord, Standing, Surface, estate};

const BUILD_HEIGHT: Header = Header::new(9350);
const RIGHTS: Header = Header::new(780);
const IS_OWNER: Header = Header::new(339);
const ROOM_DATA: Header = Header::new(687);
const PANE: Header = Header::new(749);
const OPENED: Header = Header::new(758);
const NOBODY_ANSWERED: Header = Header::new(878);
const REFUSED: Header = Header::new(899);
const ERROR: Header = Header::new(1600);
const EVENT: Header = Header::new(1840);
const MODEL: Header = Header::new(2031);
const PAPER: Header = Header::new(2454);
const THICKNESS: Header = Header::new(3547);
const DOORBELL_DONE: Header = Header::new(3783);
const RINGS: Header = Header::new(2309);
const IN_LINE: Header = Header::new(2208);
const NO_LONGER_WATCHES: Header = Header::new(3242);

/// Why the client is told that somebody cannot come in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// There is no more room.
    Full,
    /// Only the owner's friends may.
    FriendsOnly,
    /// They are banned.
    Banned,
    /// The owner has blocked them.
    Blocked,
}

/// Tells somebody why they cannot come in.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn refused(why: Refusal) -> Result<Packet, WriteError> {
    let (number, detail) = match why {
        Refusal::Full => (1, ""),
        Refusal::FriendsOnly => (2, "friends_only"),
        Refusal::Banned => (4, ""),
        Refusal::Blocked => (5, ""),
    };
    let mut packet = PacketWriter::new(REFUSED);
    packet.write_i32(number);
    packet.write_string(detail)?;
    Packet::seal(packet)
}

/// Tells somebody that what they typed is not the password.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn wrong_password() -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ERROR);
    packet.write_i32(-100_002);
    Packet::seal(packet)
}

/// Tells somebody at the door that nobody let them in.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn nobody_answered(room: i32) -> Result<Packet, WriteError> {
    at_the_door(NOBODY_ANSWERED, room, "")
}

/// Takes the doorbell away. Whoever has rung is told with nobody's name that the door is open, and those
/// inside with the name of whoever does not ring any more.
///
/// # Errors
///
/// [`WriteError`] when the name is too long to send.
pub fn doorbell_done(room: i32, who: &str) -> Result<Packet, WriteError> {
    at_the_door(DOORBELL_DONE, room, who)
}

fn at_the_door(header: Header, room: i32, who: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(header);
    packet.write_i32(room);
    packet.write_string(who)?;
    Packet::seal(packet)
}

/// Somebody rings the bell. Whoever does is told with nobody's name that they wait for an answer.
///
/// # Errors
///
/// [`WriteError`] when the name is too long to send.
pub fn rings(who: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(RINGS);
    packet.write_string(who)?;
    Packet::seal(packet)
}

/// Where somebody is in the line before a room that is full.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn in_line(room: i32, at: Position) -> Result<Packet, WriteError> {
    let (name, aim) = match at.aim {
        Aim::Watch => ("spectators", 1),
        Aim::Visit => ("visitors", 2),
    };
    let mut packet = PacketWriter::new(IN_LINE);
    packet.write_i32(room);
    // One set of lines, of which they are told the one they are in.
    packet.write_i32(1);
    packet.write_string(name)?;
    packet.write_i32(aim);
    packet.write_i32(1);
    packet.write_string(if at.is_in_club { "c" } else { "d" })?;
    packet.write_i32(at.ahead);
    Packet::seal(packet)
}

/// Somebody who waited to watch a room goes in instead.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn no_longer_watches(room: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(NO_LONGER_WATCHES);
    packet.write_i32(room);
    Packet::seal(packet)
}

/// Lets the client begin.
///
/// # Errors
///
/// None that can happen: the packet has no body.
pub fn opened() -> Result<Packet, WriteError> {
    Packet::seal(PacketWriter::with_capacity(OPENED, 0))
}

/// Which floor plan to put up.
///
/// # Errors
///
/// [`WriteError`] when the name is too long to send.
pub fn model(room: &RoomRecord) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(MODEL);
    packet.write_string(&room.model.name)?;
    packet.write_i32(room.id);
    Packet::seal(packet)
}

/// The papers to put up: one packet each, and none for walls or a floor that have none.
pub fn papers(papers: &Papers) -> impl Iterator<Item = Result<Packet, WriteError>> {
    [Surface::Wall, Surface::Floor, Surface::Landscape]
        .into_iter()
        .filter(|&surface| surface == Surface::Landscape || papers.on(surface) != Papers::NONE)
        .map(|surface| paper(surface, papers.on(surface)))
}

/// A paper to put up.
///
/// # Errors
///
/// [`WriteError`] when its number is too long to send.
pub fn paper(surface: Surface, number: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PAPER);
    packet.write_string(surface.name())?;
    packet.write_string(number)?;
    Packet::seal(packet)
}

/// Tells an owner that they are one.
///
/// # Errors
///
/// None that can happen: the packet has no body.
pub fn is_owner() -> Result<Packet, WriteError> {
    Packet::seal(PacketWriter::with_capacity(IS_OWNER, 0))
}

/// What somebody may do in the room.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn rights(rights: Rights) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(RIGHTS);
    packet.write_i32(rights.level());
    Packet::seal(packet)
}

/// Whether somebody may build at a height of their own, and from how far under the floor to how far above it
/// that goes.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn build_height(may: bool, (least, most): (i32, i32)) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(BUILD_HEIGHT, 9);
    packet.write_bool(may);
    packet.write_i32(least);
    packet.write_i32(most);
    Packet::seal(packet)
}

/// How many have liked the room, and whether somebody still may: not their own, and only once.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn score(room: &RoomRecord, standing: Standing) -> Result<Packet, WriteError> {
    estate::packet::score(room.score, standing.may_like())
}

/// What the room is advertised with, or that it is not by now, in seconds since 1970.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn event(room: &RoomRecord, now: i64) -> Result<Packet, WriteError> {
    let Some(promotion) = room.promotion.as_ref().filter(|p| p.until > now) else {
        return no_event();
    };
    let minutes = |seconds: i64| i32::try_from(seconds.div_euclid(60)).unwrap_or_default();
    let mut packet = PacketWriter::new(EVENT);
    // It is known by the number of the room.
    packet.write_i32(room.id);
    packet.write_i32(room.owner_id);
    packet.write_string(&room.owner_name)?;
    packet.write_i32(room.id);
    packet.write_i32(1);
    packet.write_string(&promotion.title)?;
    packet.write_string(&promotion.text)?;
    packet.write_i32(minutes(now - promotion.since));
    packet.write_i32(minutes(promotion.until - now));
    packet.write_i32(promotion.category);
    Packet::seal(packet)
}

/// There is no event on in the room.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn no_event() -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(EVENT);
    // The event, whose it is, their name, the room, what kind it is, its name and what is said of
    // it, and when it began, when it ends and its category.
    packet.write_i32(-1);
    packet.write_i32(-1);
    packet.write_string("")?;
    packet.write_i32(0);
    packet.write_i32(0);
    packet.write_string("")?;
    packet.write_string("")?;
    packet.write_i32(0);
    packet.write_i32(0);
    packet.write_i32(0);
    Packet::seal(packet)
}

/// Which room this is, and whether it is theirs.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn pane(room: &RoomRecord, rights: Rights) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PANE);
    packet.write_i32(room.id);
    packet.write_bool(rights == Rights::Owner);
    Packet::seal(packet)
}

/// How thick the walls and the floor are.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn thickness(room: &RoomRecord) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(THICKNESS);
    packet.write_bool(room.hides_walls);
    packet.write_i32(room.wall_thickness);
    packet.write_i32(room.floor_thickness);
    Packet::seal(packet)
}

/// What a room is described with besides itself.
#[derive(Debug, Clone, Copy)]
pub struct Occasion<'a> {
    /// Whether the client is going there.
    pub entering: bool,
    /// Whether it asked, rather than being told on coming in.
    pub asked: bool,
    /// How many people are in the room.
    pub people: i32,
    /// What the one it is described to is to the room.
    pub standing: Standing,
    /// What they may do in it.
    pub rights: Rights,
    /// Whether nobody but those with rights may speak in it.
    pub is_muted: bool,
    /// Who may show people out for now, whatever the room says.
    pub kicks_by: Option<i32>,
    /// Where the hotel is.
    pub timezone: &'a str,
    /// The time, in milliseconds since 1970.
    pub now: i64,
    /// How much furniture fits in a room.
    pub max_furniture: usize,
}

/// Everything the client shows of a room, in the navigator and in its settings.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn room_data(room: &RoomRecord, occasion: &Occasion<'_>) -> Result<Packet, WriteError> {
    const HAS_GROUP: i32 = 2;
    const HAS_OWNER: i32 = 8;
    const ALLOWS_PETS: i32 = 16;
    let flag = |is_set: bool, flag: i32| if is_set { flag } else { 0 };

    let mut packet = PacketWriter::new(ROOM_DATA);
    packet.write_bool(occasion.entering);
    packet.write_i32(room.id);
    packet.write_string(&room.name)?;
    if room.is_public {
        packet.write_i32(0);
        packet.write_string("")?;
    } else {
        packet.write_i32(room.owner_id);
        packet.write_string(&room.owner_name)?;
    }
    packet.write_i32(room.access.number());
    packet.write_i32(occasion.people);
    packet.write_i32(room.max_users);
    packet.write_string(&room.description)?;
    packet.write_i32(room.trade_mode);
    packet.write_i32(room.score);
    // Its place among the best liked, which the reference implementation says is two for all.
    packet.write_i32(2);
    packet.write_i32(room.category);
    packet.write_i32(i32::try_from(room.tags.len()).unwrap_or(i32::MAX));
    for tag in &room.tags {
        packet.write_string(tag)?;
    }

    packet.write_i32(
        flag(room.group.is_some(), HAS_GROUP)
            | flag(!room.is_public, HAS_OWNER)
            | flag(room.allows_pets, ALLOWS_PETS),
    );
    if let Some(group) = &room.group {
        packet.write_i32(group.id);
        packet.write_string(&group.name)?;
        packet.write_string(&group.badge)?;
    }

    packet.write_bool(occasion.asked);
    packet.write_bool(room.is_staff_pick);
    packet.write_bool(occasion.standing.group.is_some());
    packet.write_bool(occasion.is_muted);
    packet.write_i32(room.moderation.mute);
    packet.write_i32(occasion.kicks_by.unwrap_or(room.moderation.kick));
    packet.write_i32(room.moderation.ban);
    packet.write_bool(occasion.rights != Rights::None);
    packet.write_i32(room.chat.mode);
    packet.write_i32(room.chat.weight);
    packet.write_i32(room.chat.speed);
    packet.write_i32(room.chat.distance);
    packet.write_i32(room.chat.protection);
    packet.write_string(occasion.timezone)?;
    packet.write_string(&occasion.now.to_string())?;
    packet.write_i32(i32::try_from(occasion.max_furniture).unwrap_or(i32::MAX));
    Packet::seal(packet)
}
