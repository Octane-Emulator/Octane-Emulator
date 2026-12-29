//! What whoever watches the livecam is told of it.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

const ON_AIR: Header = Header::new(10325);

/// What is on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OnAir {
    /// The room, or 0 for none.
    pub room: i32,
    /// What it is called.
    pub name: String,
    /// Whose it is.
    pub owner: String,
    /// How long it is still on, in seconds.
    pub left: i32,
    /// How long one is on.
    pub turn: i32,
    /// How many people are in it.
    pub people: i32,
}

/// What is on now. A client goes there when it is another room than before.
///
/// # Errors
///
/// [`WriteError`] when a name is too long to send.
pub fn on_air(what: &OnAir) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ON_AIR);
    packet.write_i32(what.room);
    packet.write_string(&what.name)?;
    packet.write_string(&what.owner)?;
    packet.write_i32(what.left.max(0));
    packet.write_i32(what.turn);
    packet.write_i32(what.people);
    Packet::seal(packet)
}
