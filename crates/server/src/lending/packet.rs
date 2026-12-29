//! What a client is told of the builders' club.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

const STANDING: Header = Header::new(1452);
const WARNING: Header = Header::new(2075);
const PLACED: Header = Header::new(3828);
const ALERT: Header = Header::new(5100);

/// The place somebody has in mind for something, as their client has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Aim {
    /// On this square, turned this way.
    Floor(i32, i32, i32),
    /// Here on a wall.
    Wall(String),
}

/// How somebody stands with the club, for their client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Standing {
    /// How many seconds they have left in it.
    pub left: i64,
    /// How much they may have on loan.
    pub most: i32,
    /// Whether they may put nothing down for who is in the room.
    pub is_watched: bool,
    /// Whether they may put something down where they are.
    pub may_place: bool,
}

/// How much somebody has on loan.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn placed(count: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PLACED);
    packet.write_i32(count);
    Packet::seal(packet)
}

/// How somebody stands with the club.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn standing(standing: Standing) -> Result<Packet, WriteError> {
    let left = i32::try_from(standing.left.max(0)).unwrap_or(i32::MAX);
    let most = standing.most.max(0);
    let mut packet = PacketWriter::new(STANDING);
    packet.write_i32(left);
    // How much they may have, and how much anybody may.
    packet.write_i32(most);
    packet.write_i32(most);
    // How long it lasts with the days of grace, of which there are none.
    packet.write_i32(left);
    packet.write_bool(standing.is_watched);
    packet.write_bool(standing.may_place);
    Packet::seal(packet)
}

/// Asks somebody whether they mean it: their room is hidden once this is in it.
///
/// # Errors
///
/// [`WriteError`] when what they asked for is too long to send back.
pub fn warning((page, offer): (i32, i32), details: &str, aim: &Aim) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(WARNING);
    packet.write_i32(i32::from(matches!(aim, Aim::Wall(_))));
    packet.write_i32(page);
    packet.write_i32(offer);
    packet.write_string(details)?;
    match aim {
        &Aim::Floor(x, y, rotation) => {
            packet.write_i32(x);
            packet.write_i32(y);
            packet.write_i32(rotation);
        }
        Aim::Wall(place) => packet.write_string(place)?,
    }
    Packet::seal(packet)
}

/// Shows a text that the client has the words of.
///
/// # Errors
///
/// [`WriteError`] when its name is too long to send.
pub fn alert(text: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ALERT);
    packet.write_string(text)?;
    Packet::seal(packet)
}
