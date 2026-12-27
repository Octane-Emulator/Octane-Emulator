//! What a client is told about where somebody's pets are. What it is told about pets themselves is
//! [the game's](polaris_game::room::pet::packet), wherever they are.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::Whereabouts;

const WHEREABOUTS: Header = Header::new(10307);

/// The pets somebody has in rooms, and which rooms.
///
/// # Errors
///
/// [`WriteError`] when a name is too long to send, or there are too many of them.
pub fn whereabouts(pets: &[Whereabouts]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(WHEREABOUTS);
    packet.write_i32(i32::try_from(pets.len()).unwrap_or(i32::MAX));
    for pet in pets {
        packet.write_i32(pet.pet.get());
        packet.write_string(&pet.name)?;
        packet.write_i32(pet.species);
        packet.write_i32(pet.breed);
        packet.write_string(&pet.colour)?;
        packet.write_i32(pet.room);
        packet.write_string(&pet.room_name)?;
    }
    Packet::seal(packet)
}
