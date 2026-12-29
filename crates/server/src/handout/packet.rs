//! What a client is told of prizes.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{BadLuck, Winnings};

const OUTCOME: Header = Header::new(178);

/// Somebody has won something.
///
/// # Errors
///
/// Never.
pub fn won(winnings: &Winnings) -> Result<Packet, WriteError> {
    outcome(match winnings {
        Winnings::Badge(_) => 7,
        _ => 6,
    })
}

/// Somebody has not.
///
/// # Errors
///
/// Never.
pub fn unlucky(why: BadLuck) -> Result<Packet, WriteError> {
    outcome(match why {
        BadLuck::NoneLeft => 0,
        BadLuck::HadBefore => 1,
        BadLuck::HadThisDay => 2,
        BadLuck::HadThisHour => 3,
        BadLuck::NothingDrawn => 4,
        BadLuck::HadAll => 5,
        BadLuck::HadThisMinute => 8,
    })
}

fn outcome(code: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(OUTCOME);
    packet.write_i32(code);
    Packet::seal(packet)
}
