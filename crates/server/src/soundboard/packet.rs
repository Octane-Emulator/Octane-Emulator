//! What clients are told of the soundboard.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{PadRefusal, PadVerdict, Pressers, Silence, Sound};

const SETTINGS: Header = Header::new(9405);
const SILENT: Header = Header::new(9440);
const CATALOGUE: Header = Header::new(9441);
const CHANGED: Header = Header::new(9442);

/// What somebody has done with pads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    /// Changed one or made it.
    Put,
    /// Sorted them.
    Order,
}

fn count(packet: &mut PacketWriter, of: usize) {
    packet.write_i32(i32::try_from(of).unwrap_or(i32::MAX));
}

/// Who may press pads in the room, how long the client's user waits between two, and which there are for them.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn settings(openness: Pressers, pause: i32, sounds: &[&Sound]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SETTINGS);
    packet.write_bool(openness != Pressers::Off);
    packet.write_i32(pause.max(0));
    count(&mut packet, sounds.len());
    for sound in sounds {
        packet.write_i32(sound.id);
        packet.write_string(&sound.name)?;
        packet.write_string(&sound.url)?;
    }
    // Older clients stop reading here, and others go on after all of them.
    for sound in sounds {
        packet.write_string(&sound.classname)?;
    }
    packet.write_i32(openness.number());
    Packet::seal(packet)
}

/// Nothing is heard, for this reason.
///
/// # Errors
///
/// None in practice: there is no text in it.
pub fn silent(why: Silence) -> Result<Packet, WriteError> {
    let (reason, left) = match why {
        Silence::TooSoon(left) => (1, left),
        Silence::Off => (2, 0),
        Silence::Unavailable => (3, 0),
        Silence::NoRights => (4, 0),
        Silence::SameTooSoon(left) => (5, left),
    };
    let mut packet = PacketWriter::with_capacity(SILENT, 8);
    packet.write_i32(reason);
    packet.write_i32(left);
    Packet::seal(packet)
}

/// Every pad there is, for those who look after them.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn catalogue(sounds: &[Sound]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CATALOGUE);
    count(&mut packet, sounds.len());
    for sound in sounds {
        packet.write_i32(sound.id);
        packet.write_string(&sound.name)?;
        packet.write_string(&sound.url)?;
        packet.write_bool(sound.is_on);
        packet.write_i32(sound.place);
        packet.write_i32(sound.rank);
    }
    for sound in sounds {
        packet.write_string(&sound.classname)?;
    }
    for sound in sounds {
        packet.write_i32(sound.pause);
    }
    Packet::seal(packet)
}

/// What came of changing pads.
///
/// # Errors
///
/// None in practice: there is no text in it.
pub fn changed(deed: Deed, verdict: PadVerdict) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(CHANGED, 12);
    packet.write_i32(match deed {
        Deed::Put => 1,
        Deed::Order => 2,
    });
    packet.write_i32(match verdict {
        Ok(_) => 0,
        Err(PadRefusal::Forbidden) => 1,
        Err(PadRefusal::Name) => 2,
        Err(PadRefusal::Address) => 3,
        Err(PadRefusal::Rank) => 4,
        Err(PadRefusal::Order) => 5,
        Err(PadRefusal::Unknown) => 6,
        Err(PadRefusal::Failed) => 7,
        Err(PadRefusal::Full) => 8,
        Err(PadRefusal::Pause) => 9,
    });
    packet.write_i32(verdict.unwrap_or_default());
    Packet::seal(packet)
}
