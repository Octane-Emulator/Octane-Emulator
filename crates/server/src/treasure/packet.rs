//! What clients are told of treasure hunts.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Hunt, Trail};
use crate::account::Account;

const FIRST_WINNER: Header = Header::new(9485);
const TOO_LOW: Header = Header::new(2383);
const TRAIL: Header = Header::new(3368);

/// Somebody has not enough points to find anything of this.
///
/// # Errors
///
/// [`WriteError`] when it does not fit in a packet.
pub fn too_low(hunt: &Hunt) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(TOO_LOW);
    packet.write_string(&hunt.code)?;
    packet.write_i32(hunt.level);
    packet.write_i32(hunt.level_in_club);
    Packet::seal(packet)
}

/// How far somebody has come with one.
///
/// # Errors
///
/// [`WriteError`] when it does not fit in a packet.
pub fn trail(code: &str, trail: Trail, pieces: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(TRAIL);
    packet.write_string(code)?;
    packet.write_i32(trail.found);
    packet.write_i32(pieces);
    packet.write_bool(trail.is_over);
    Packet::seal(packet)
}

/// Somebody is the first to have been through one.
///
/// # Errors
///
/// [`WriteError`] when it does not fit in a packet.
pub fn first_winner(code: &str, winner: &Account) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(FIRST_WINNER);
    packet.write_string(code)?;
    packet.write_i32(winner.id);
    packet.write_string(&winner.name)?;
    packet.write_string(&winner.figure)?;
    packet.write_string(winner.gender.letter())?;
    Packet::seal(packet)
}
