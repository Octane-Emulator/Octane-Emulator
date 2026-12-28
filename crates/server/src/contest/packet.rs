//! What a client is told of it.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Contest, Standing};

const STANDING: Header = Header::new(1177);
const MAKE_ROOM: Header = Header::new(2064);
const VOTING: Header = Header::new(3506);
const IS_IN: Header = Header::new(3841);
const PAGE: Header = Header::new(3954);

fn begin(header: Header, contest: &Contest) -> Result<PacketWriter, WriteError> {
    let mut packet = PacketWriter::new(header);
    packet.write_i32(contest.id);
    packet.write_string(&contest.code)?;
    Ok(packet)
}

/// How things stand with somebody's room.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn standing(contest: &Contest, standing: &Standing) -> Result<Packet, WriteError> {
    let nothing = Vec::new();
    let (number, needs, lacking) = match standing {
        Standing::Entered => (0, &nothing, &nothing),
        Standing::Ready(needs) => (1, needs, &nothing),
        Standing::Confirm => (2, &nothing, &nothing),
        Standing::Lacking(needs, lacking) => (3, needs, lacking),
        Standing::Closed => (4, &nothing, &nothing),
        Standing::Unfit => (5, &nothing, &nothing),
        Standing::Rules => (6, &nothing, &nothing),
    };
    let mut packet = begin(STANDING, contest)?;
    packet.write_i32(number);
    for names in [needs, lacking] {
        packet.write_i32(i32::try_from(names.len()).unwrap_or(i32::MAX));
        for name in names {
            packet.write_string(name)?;
        }
    }
    Packet::seal(packet)
}

/// How often somebody can still vote, and whether they have voted for this room.
///
/// # Errors
///
/// [`WriteError`] when the code is too long to send.
pub fn voting(contest: &Contest, left: i32, has_voted: bool) -> Result<Packet, WriteError> {
    let mut packet = begin(VOTING, contest)?;
    packet.write_i32(if has_voted { 3 } else { 0 });
    packet.write_i32(left);
    Packet::seal(packet)
}

/// Which room somebody has entered, if any.
///
/// # Errors
///
/// None that can happen: this packet and the ones below are a few bytes long.
pub fn is_in(room: Option<i32>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(IS_IN);
    packet.write_bool(room.is_some());
    packet.write_i32(room.unwrap_or(0));
    Packet::seal(packet)
}

/// Which page of the rooms goes with the list before it.
///
/// # Errors
///
/// See [`is_in`].
pub fn page(contest: &Contest, page: i32, pages: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PAGE);
    for number in [contest.id, page, pages] {
        packet.write_i32(number);
    }
    Packet::seal(packet)
}

/// Has the client open the window in which a room is made.
///
/// # Errors
///
/// See [`is_in`].
pub fn make_room() -> Result<Packet, WriteError> {
    Packet::seal(PacketWriter::new(MAKE_ROOM))
}
