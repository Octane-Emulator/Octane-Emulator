//! What clients are told in the creator tools of variables and of what has them.

use jiff::tz::TimeZone;
use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::absent::Face;
use super::overview::{Belongings, Overview, Side};
use crate::furniture::ItemId;
use crate::furniture::wired::{Described, Held, Listed, remarks};
use crate::room::wired::monitor::packet::date;

const INSPECTION: Header = Header::new(238);
const MENU_ERROR: Header = Header::new(289);
const KEPT_CHANGED: Header = Header::new(2425);
const KEPT: Header = Header::new(2933);
const OVERVIEW: Header = Header::new(5103);
const PIECE: Header = Header::new(5108);
const CELLS: Header = Header::new(5111);
const HOLDERS_PAGE: Header = Header::new(9461);
const HOLDERS: Header = Header::new(9462);

/// What somebody is told who may not do that with a variable of somebody else.
const NOT_THEIRS: i16 = 7;
/// What they are told if nothing came of what they did to what they look at.
const UNCHANGED: i16 = 100;

/// How long the text can be that comes last in the overview, in bytes.
const LONGEST_TEXT: usize = u16::MAX as usize;

fn length(length: usize) -> i32 {
    i32::try_from(length).unwrap_or(i32::MAX)
}

fn write_long(packet: &mut PacketWriter, number: i64) {
    packet.write_raw(&number.to_be_bytes());
}

/// A time in seconds, as thousandths and as people read it. None is said of the time before there were any.
fn write_time(packet: &mut PacketWriter, seconds: i32, zone: &TimeZone) -> Result<(), WriteError> {
    let at = i64::from(seconds.max(0)) * 1_000;
    write_long(packet, at);
    packet.write_string(&date(at, zone))
}

fn write_known(
    packet: &mut PacketWriter,
    known: &[Described<'_>],
    overview: &Overview<'_>,
) -> Result<(), WriteError> {
    packet.write_i32(length(known.len()));
    for variable in known {
        packet.write_i32(variable.id().get());
        packet.write_string(variable.name())?;
        // A table counts as a number if it is another room's.
        let has_number = variable.has_number() || overview.borrowed.contains(&variable.id());
        packet.write_bool(has_number);
        packet.write_i32(if variable.is_pointer() {
            0
        } else {
            variable.availability()
        });
        packet.write_bool(variable.is_named_by_boxes());
        packet.write_bool(variable.is_fixed());
    }
    Ok(())
}

fn write_belongings(packet: &mut PacketWriter, belongings: &Belongings) {
    packet.write_i32(length(belongings.len()));
    for (variable, held) in belongings {
        packet.write_i32(variable.get());
        packet.write_bool(held.number.is_some());
        packet.write_i32(held.number.unwrap_or_default());
        packet.write_i32(held.since);
        packet.write_i32(held.changed);
    }
}

fn write_side(
    packet: &mut PacketWriter,
    side: &Side<'_>,
    overview: &Overview<'_>,
) -> Result<(), WriteError> {
    write_known(packet, &side.known, overview)?;
    packet.write_i32(length(side.holders.len()));
    for (holder, belongings) in &side.holders {
        packet.write_i32(*side.loans.get(holder).unwrap_or(holder));
        write_belongings(packet, belongings);
    }
    Ok(())
}

/// All variables of a room and what has them. What there is to say beside that is left out if it is too long to be sent.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send at once.
pub(super) fn overview(room: i32, overview: &Overview<'_>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(OVERVIEW);
    packet.write_i32(room);
    write_side(&mut packet, &overview.people, overview)?;
    write_side(&mut packet, &overview.furniture, overview)?;
    write_known(&mut packet, &overview.room, overview)?;
    write_belongings(&mut packet, &overview.kept);
    write_known(&mut packet, &overview.occasion, overview)?;
    let remarks = remarks(&overview.known());
    if let Some(remarks) = remarks.filter(|remarks| remarks.len() <= LONGEST_TEXT) {
        packet.write_string(&remarks)?;
    }
    Packet::seal(packet)
}

/// What a piece, somebody or the room has of each variable, by the client's names for those, and the boxes that a piece was
/// picked for.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send at once.
pub(super) fn inspection(
    sort: i32,
    number: Option<i32>,
    values: &[(String, i32)],
    boxes: Option<&[ItemId]>,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(INSPECTION);
    packet.write_i32(sort);
    if let Some(number) = number {
        packet.write_i32(number);
    }
    packet.write_i32(length(values.len()));
    for (name, value) in values {
        packet.write_string(name)?;
        packet.write_i32(*value);
    }
    if let Some(boxes) = boxes {
        packet.write_i32(length(boxes.len()));
        for id in boxes {
            packet.write_i32(id.shown());
        }
    }
    Packet::seal(packet)
}

/// What somebody wanted to change about what they look at could not be.
///
/// # Errors
///
/// None that can happen.
pub(super) fn unchanged() -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(MENU_ERROR);
    packet.write_i16(UNCHANGED);
    Packet::seal(packet)
}

/// Somebody cannot do that with a variable of whoever is not there, as they do not have its box.
///
/// # Errors
///
/// None that can happen.
pub(super) fn not_theirs() -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(MENU_ERROR);
    packet.write_i16(NOT_THEIRS);
    Packet::seal(packet)
}

/// A variable, and what it is for all that have it.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send at once.
pub(super) fn holders(
    room: i32,
    variable: &Listed<'_>,
    holders: &[(i32, i32)],
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(HOLDERS);
    packet.write_i32(room);
    variable.write(&mut packet)?;
    packet.write_i32(length(holders.len()));
    for (holder, number) in holders {
        packet.write_i32(*holder);
        packet.write_i32(*number);
    }
    Packet::seal(packet)
}

/// Something that has a variable, as a page of them says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Holding {
    /// What sort of thing it is: `0` is the room, `1` somebody and `2` a piece.
    pub(super) sort: i32,
    pub(super) number: i32,
    pub(super) name: String,
    pub(super) value: i32,
    pub(super) since: i32,
    pub(super) changed: i32,
}

/// Which page of all that have a variable it is, and of how many.
#[derive(Debug, Clone, Copy)]
pub(super) struct Page {
    pub(super) all: usize,
    pub(super) number: i32,
    pub(super) size: i32,
    /// Whom somebody wants to see, and in which order.
    pub(super) people: i32,
    pub(super) order: i32,
}

/// A page of all that have a variable.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send at once.
pub(super) fn holders_page(
    variable: &str,
    page: Page,
    shown: &[Holding],
    zone: &TimeZone,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(HOLDERS_PAGE);
    packet.write_string(variable)?;
    packet.write_i32(length(page.all));
    packet.write_i32(page.number);
    packet.write_i32(page.size);
    packet.write_i32(length(shown.len()));
    for holding in shown {
        packet.write_i32(holding.sort);
        packet.write_i32(holding.number);
        packet.write_string(&holding.name)?;
        packet.write_i32(holding.value);
        write_time(&mut packet, holding.since, zone)?;
        write_time(&mut packet, holding.changed, zone)?;
    }
    packet.write_i32(page.people);
    packet.write_i32(page.order);
    Packet::seal(packet)
}

/// Whether something somebody has for good could be changed.
///
/// # Errors
///
/// None that can happen.
pub(super) fn kept_changed(is_done: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(KEPT_CHANGED);
    packet.write_bool(is_done);
    Packet::seal(packet)
}

/// What somebody has for good, and who they are. With a pet or a bot comes whose it is.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send at once.
pub(super) fn kept(
    holder: i32,
    face: &Face,
    owner: Option<&Face>,
    held: &[(ItemId, Held)],
    zone: &TimeZone,
) -> Result<Packet, WriteError> {
    const A_PERSON: i32 = 1;
    const A_PET: i32 = 2;
    const A_BOT: i32 = 4;
    let mut packet = PacketWriter::new(KEPT);
    packet.write_i32(match owner {
        None => A_PERSON,
        Some(_) if holder % 2 == 0 => A_PET,
        Some(_) => A_BOT,
    });
    packet.write_i32(holder);
    packet.write_string(&face.name)?;
    packet.write_string(&face.figure)?;
    if let Some(owner) = owner {
        packet.write_i32(owner.user);
        packet.write_string(&owner.name)?;
        packet.write_string(&owner.figure)?;
    }
    packet.write_i32(length(held.len()));
    for (variable, held) in held {
        packet.write_string(&format!("user:{variable}"))?;
        packet.write_i32(held.number.unwrap_or_default());
        write_time(&mut packet, held.since, zone)?;
        write_time(&mut packet, held.changed, zone)?;
    }
    Packet::seal(packet)
}

/// Something about a piece that is there by itself: what it is, whether there is any such thing, and whether what was wanted
/// with it is done.
///
/// # Errors
///
/// None that can happen: the names are short.
pub(super) fn piece(
    item: ItemId,
    name: &str,
    number: Option<i32>,
    is_done: bool,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PIECE);
    packet.write_i32(item.shown());
    packet.write_string(name)?;
    packet.write_i32(number.unwrap_or_default());
    packet.write_bool(number.is_some());
    packet.write_bool(is_done);
    Packet::seal(packet)
}

/// A page of what is in a table.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send at once.
pub(super) fn cells(text: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CELLS);
    packet.write_string(text)?;
    Packet::seal(packet)
}
