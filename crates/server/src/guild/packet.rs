//! What a client is told about groups.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::badge::{self, PartKind, Parts};
use super::invitation::Invited;
use super::{Candidate, Guild, Leaf, MOST_MEMBERS, Member, PER_PAGE, Tie};
use crate::date::DateFormat;

const CHANGED: Header = Header::new(265);
const LISTED: Header = Header::new(420);
const LISTED_FOR_BOXES: Header = Header::new(9488);
const NOT_JOINED: Header = Header::new(762);
const NOT_LET_IN: Header = Header::new(818);
const MEMBERS: Header = Header::new(1200);
const DETAILS_CHANGED: Header = Header::new(1459);
const INFO: Header = Header::new(1702);
const TO_REMOVE: Header = Header::new(1876);
const ROOMS: Header = Header::new(2159);
const PARTS: Header = Header::new(2238);
const LIST_CHANGED: Header = Header::new(2445);
const FOUNDED: Header = Header::new(2808);
const GONE: Header = Header::new(3129);
const FURNITURE: Header = Header::new(3293);
const MANAGED: Header = Header::new(3965);
const REFUSED: Header = Header::new(3988);

/// A badge the client shows in the window where one is made, before anything is chosen.
const FIRST_BADGE: [i32; 16] = [5, 10, 3, 4, 25, 17, 5, 25, 17, 3, 29, 11, 4, 0, 0, 0];

/// Why somebody has no group made, for a client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The room has one.
    RoomIsTaken,
    /// It may not be called that.
    Name,
    /// It is for the club.
    ForTheClub,
    /// They are in too many.
    InTooMany,
}

/// Why somebody does not get into a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unjoined {
    /// There are too many in it.
    Full,
    /// They are in too many.
    InTooMany,
    /// It is closed, for all or for them.
    Closed,
    /// Too many are waiting.
    TooManyAsk,
    /// Whoever would be let in is in too many, and is not in the club.
    TheyAreInTooMany,
    /// The same, and is in the club.
    TheyAreInTooManyForTheClub,
}

/// Why somebody who has asked is not let in after all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missed {
    /// They do not ask any more.
    Gone,
    /// They are in already.
    IsIn,
}

fn length(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}

fn numbers(header: Header, numbers: &[i32]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(header);
    for &number in numbers {
        packet.write_i32(number);
    }
    Packet::seal(packet)
}

/// What badges can be made of, and which colours groups can have.
///
/// # Errors
///
/// [`WriteError`] when there are too many of them to send.
pub fn parts(parts: &Parts) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PARTS);
    for (kind, has_two) in [
        (PartKind::Base, true),
        (PartKind::Symbol, true),
        (PartKind::BaseColour, false),
        (PartKind::SymbolColour, false),
        (PartKind::BackgroundColour, false),
    ] {
        let parts = parts.all(kind);
        packet.write_i32(length(parts.len()));
        for part in parts {
            packet.write_i32(part.id);
            packet.write_string(&part.first)?;
            if has_two {
                packet.write_string(&part.second)?;
            }
        }
    }
    Packet::seal(packet)
}

/// What a group costs, and the rooms that somebody could make one for.
///
/// # Errors
///
/// [`WriteError`] when there are too many of them to send.
pub fn rooms(price: i32, rooms: &[Candidate]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ROOMS);
    packet.write_i32(price);
    packet.write_i32(length(rooms.len()));
    for room in rooms {
        packet.write_i32(room.id);
        packet.write_string(&room.name)?;
        packet.write_bool(room.has_right_holders);
    }
    for number in FIRST_BADGE {
        packet.write_i32(number);
    }
    Packet::seal(packet)
}

/// Somebody has a group made.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn founded(guild: &Guild) -> Result<Packet, WriteError> {
    numbers(FOUNDED, &[guild.room, guild.id])
}

/// Somebody has no group made.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn refused(why: Refusal) -> Result<Packet, WriteError> {
    let why = match why {
        Refusal::RoomIsTaken => 0,
        Refusal::Name => 1,
        Refusal::ForTheClub => 2,
        Refusal::InTooMany => 3,
    };
    numbers(REFUSED, &[why])
}

/// How somebody who is shown a group stands to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "they are that many things a client is told"
)]
pub struct View {
    /// Who.
    pub user: i32,
    /// What they are to it, as far as they are to hear of that.
    pub tie: Option<Tie>,
    /// Whether they run it, by being who they are in it or in the hotel.
    pub runs: bool,
    /// Whether they run every group there is.
    pub runs_all: bool,
    /// Whether it is the group they show.
    pub is_shown: bool,
    /// Whether it opens in a window.
    pub in_window: bool,
}

/// What there is to know about a group.
///
/// # Errors
///
/// [`WriteError`] when it has a text too long to send.
pub fn info(guild: &Guild, view: View, timezone: &str) -> Result<Packet, WriteError> {
    let is_owner = guild.owner == view.user;
    let mut packet = PacketWriter::new(INFO);
    packet.write_i32(guild.id);
    packet.write_bool(true);
    packet.write_i32(guild.openness.number());
    packet.write_string(&guild.name)?;
    packet.write_string(&guild.description)?;
    packet.write_string(&guild.badge)?;
    packet.write_i32(guild.room);
    packet.write_string(&guild.room_name)?;
    packet.write_i32(match view.tie {
        None | Some(Tie::Blocked) => 0,
        Some(Tie::Owner | Tie::Admin | Tie::Member) => 1,
        Some(Tie::Asking) => 2,
    });
    packet.write_i32(guild.members);
    packet.write_bool(view.is_shown);
    packet.write_string(&DateFormat::new("dd-MM-yyyy").write(guild.made, timezone))?;
    packet.write_bool(view.runs || is_owner);
    packet.write_bool(view.runs || view.tie == Some(Tie::Admin));
    packet.write_string(&guild.owner_name)?;
    packet.write_bool(view.in_window);
    packet.write_bool(guild.members_decorate);
    packet.write_i32(if view.runs || is_owner {
        guild.asking
    } else {
        0
    });
    packet.write_bool(guild.has_forum);
    packet.write_i32(MOST_MEMBERS);
    // Whether only the owner may ask others to join.
    let is_shut = guild.openness.is_closed() && !guild.members_invite;
    packet.write_bool(is_shut && !is_owner && !view.runs_all);
    Packet::seal(packet)
}

/// One of the groups somebody is in. `second` is among which colours the emulator looks for the second one of it.
pub(crate) fn entry(
    packet: &mut PacketWriter,
    guild: &Guild,
    is_shown: bool,
    parts: &Parts,
    second: PartKind,
) -> Result<(), WriteError> {
    packet.write_i32(guild.id);
    packet.write_string(&guild.name)?;
    packet.write_string(&guild.badge)?;
    for (kind, id) in [
        (PartKind::SymbolColour, guild.colours.0),
        (second, guild.colours.1),
    ] {
        packet.write_string(parts.get(kind, id).map_or("", |part| &part.first))?;
    }
    packet.write_bool(is_shown);
    packet.write_i32(guild.owner);
    packet.write_bool(guild.has_forum);
    Ok(())
}

/// The groups somebody is in.
///
/// # Errors
///
/// [`WriteError`] when one has a text too long to send.
pub fn listed(guilds: &[Guild], shown: i32, parts: &Parts) -> Result<Packet, WriteError> {
    list(LISTED, guilds, shown, parts)
}

/// The same, for them to choose one for a wired box.
///
/// # Errors
///
/// [`WriteError`] when one has a text too long to send.
pub fn listed_for_boxes(guilds: &[Guild], shown: i32, parts: &Parts) -> Result<Packet, WriteError> {
    list(LISTED_FOR_BOXES, guilds, shown, parts)
}

fn list(header: Header, guilds: &[Guild], shown: i32, parts: &Parts) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(header);
    packet.write_i32(length(guilds.len()));
    for guild in guilds {
        entry(
            &mut packet,
            guild,
            guild.id == shown,
            parts,
            PartKind::BackgroundColour,
        )?;
    }
    Packet::seal(packet)
}

/// How a group is set, for somebody who may set it otherwise.
///
/// # Errors
///
/// [`WriteError`] when it has a text too long to send.
pub fn managed(guild: &Guild) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(MANAGED);
    // The rooms it could have, of which there is one: whether others have rights in that, and
    // whether it is chosen.
    packet.write_i32(1);
    packet.write_i32(guild.room);
    packet.write_string(&guild.room_name)?;
    packet.write_bool(false);
    packet.write_bool(true);
    packet.write_i32(guild.id);
    packet.write_string(&guild.name)?;
    packet.write_string(&guild.description)?;
    packet.write_i32(guild.room);
    packet.write_i32(guild.colours.0);
    packet.write_i32(guild.colours.1);
    packet.write_i32(guild.openness.number());
    packet.write_i32(i32::from(!guild.members_decorate));
    packet.write_bool(false);
    packet.write_string("")?;
    let pieces = badge::taken_apart(&guild.badge);
    packet.write_i32(5);
    for place in 0..5 {
        let piece = pieces.get(place);
        packet.write_i32(piece.map_or(0, |piece| piece.id));
        packet.write_i32(piece.map_or(0, |piece| piece.colour));
        packet.write_i32(piece.map_or(0, |piece| piece.place));
    }
    packet.write_string(&guild.badge)?;
    packet.write_i32(guild.members);
    packet.write_bool(guild.has_forum);
    packet.write_bool(guild.members_invite);
    Packet::seal(packet)
}

/// Some of those who are something to a group.
///
/// # Errors
///
/// [`WriteError`] when one has a text too long to send.
pub fn members(
    guild: &Guild,
    (members, count): (&[Member], i32),
    leaf: &Leaf,
    is_run_by_them: bool,
    timezone: &str,
) -> Result<Packet, WriteError> {
    let mut packet = roster(guild, count, members.len())?;
    let format = DateFormat::new("d/M/yyyy");
    for member in members {
        packet.write_i32(member.tie.number());
        packet.write_i32(member.user);
        packet.write_string(&member.name)?;
        packet.write_string(&member.figure)?;
        let since = member
            .tie
            .rank()
            .map(|_| format.write(member.since, timezone));
        packet.write_string(&since.unwrap_or_default())?;
    }
    sign(&mut packet, leaf, is_run_by_them)?;
    Packet::seal(packet)
}

/// A page of those who were asked to join a group.
///
/// # Errors
///
/// [`WriteError`] when they do not fit.
pub fn invited(
    guild: &Guild,
    (invited, count): (&[Invited], i32),
    leaf: &Leaf,
    is_run_by_them: bool,
    timezone: &str,
) -> Result<Packet, WriteError> {
    let mut packet = roster(guild, count, invited.len())?;
    let format = DateFormat::new("d/M/yyyy");
    for asked in invited {
        packet.write_i32(5);
        packet.write_i32(asked.invitation.user);
        packet.write_string(&asked.name)?;
        packet.write_string(&asked.figure)?;
        packet.write_string(&format.write(asked.invitation.since, timezone))?;
        packet.write_i32(asked.invitation.id);
    }
    sign(&mut packet, leaf, is_run_by_them)?;
    Packet::seal(packet)
}

/// What a page of people begins with.
fn roster(guild: &Guild, count: i32, on_page: usize) -> Result<PacketWriter, WriteError> {
    let mut packet = PacketWriter::new(MEMBERS);
    packet.write_i32(guild.id);
    packet.write_string(&guild.name)?;
    packet.write_i32(guild.room);
    packet.write_string(&guild.badge)?;
    packet.write_i32(count);
    packet.write_i32(length(on_page));
    Ok(packet)
}

/// What it ends with.
fn sign(packet: &mut PacketWriter, leaf: &Leaf, is_run: bool) -> Result<(), WriteError> {
    packet.write_bool(is_run);
    packet.write_i32(PER_PAGE);
    packet.write_i32(leaf.page);
    packet.write_i32(leaf.level);
    packet.write_string(&leaf.query)
}

/// Somebody has come to be something else in a group.
///
/// # Errors
///
/// [`WriteError`] when they have a text too long to send.
pub fn changed(guild: i32, member: &Member) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CHANGED);
    packet.write_i32(guild);
    packet.write_i32(member.tie.number());
    packet.write_i32(member.user);
    packet.write_string(&member.name)?;
    packet.write_string(&member.figure)?;
    packet.write_string(&if member.tie == Tie::Owner {
        String::new()
    } else {
        member.since.to_string()
    })?;
    Packet::seal(packet)
}

/// The list of those in a group is another now, and has to be asked for again.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn list_changed(guild: i32) -> Result<Packet, WriteError> {
    numbers(LIST_CHANGED, &[guild, 0])
}

/// Something about a group is otherwise now, and has to be asked for again.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn details_changed(guild: i32) -> Result<Packet, WriteError> {
    numbers(DETAILS_CHANGED, &[guild])
}

/// Somebody does not get into a group.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn not_joined(why: Unjoined) -> Result<Packet, WriteError> {
    let why = match why {
        Unjoined::Full => 0,
        Unjoined::InTooMany => 1,
        Unjoined::Closed => 2,
        Unjoined::TooManyAsk => 3,
        Unjoined::TheyAreInTooMany => 5,
        Unjoined::TheyAreInTooManyForTheClub => 6,
    };
    numbers(NOT_JOINED, &[why])
}

/// Somebody who had asked is not let into a group.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn not_let_in(guild: i32, why: Missed) -> Result<Packet, WriteError> {
    let why = match why {
        Missed::Gone => 0,
        Missed::IsIn => 2,
    };
    numbers(NOT_LET_IN, &[guild, why])
}

/// How much furniture somebody has in the room of a group, before they are put out of it.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn to_remove(user: i32, furniture: i32) -> Result<Packet, WriteError> {
    numbers(TO_REMOVE, &[user, furniture])
}

/// The room somebody is in has no group any more.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn gone(guild: i32) -> Result<Packet, WriteError> {
    numbers(GONE, &[guild])
}

/// What group a piece of furniture is of.
///
/// # Errors
///
/// [`WriteError`] when it has a name too long to send.
pub fn furniture(item: i32, guild: &Guild, is_in: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(FURNITURE);
    packet.write_i32(item);
    packet.write_i32(guild.id);
    packet.write_string(&guild.name)?;
    packet.write_i32(guild.room);
    packet.write_bool(is_in);
    packet.write_bool(guild.has_forum);
    Packet::seal(packet)
}
