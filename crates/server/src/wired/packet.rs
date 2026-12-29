//! What the creator tools are told of a room by the hotel.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Access, Masks};

const ERROR: Header = Header::new(289);
const NOTICE: Header = Header::new(1992);
const RULES: Header = Header::new(5102);

/// What the notice is called that staff get when wired is stopped in a room.
const STAFF_NOTICE: &str = "admin.staffalert";

/// Why something cannot be done in the creator tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuError {
    /// Only whoever a variable belongs to may do that with it.
    NotYourVariable,
}

/// Something cannot be done in the creator tools.
///
/// # Errors
///
/// Never.
pub fn error(why: MenuError) -> Result<Packet, WriteError> {
    let number = match why {
        MenuError::NotYourVariable => 7,
    };
    let mut packet = PacketWriter::with_capacity(ERROR, 2);
    packet.write_i16(number);
    Packet::seal(packet)
}

/// Who may do what with the boxes in a room, by which clocks they go, and what of that is so for whoever is told. They are
/// not told who may if they may not look into them themselves.
///
/// # Errors
///
/// None that can happen: the name of a place is short.
pub fn rules(
    room: i32,
    masks: Masks,
    access: Access,
    may_choose: bool,
    timezone: &str,
) -> Result<Packet, WriteError> {
    let shown = if access.inspect {
        masks
    } else {
        Masks::default()
    };
    let mut packet = PacketWriter::with_capacity(RULES, 17 + timezone.len());
    packet.write_i32(room);
    packet.write_i32(shown.inspect);
    packet.write_i32(shown.modify);
    packet.write_bool(access.inspect);
    packet.write_bool(access.modify);
    packet.write_bool(may_choose);
    packet.write_string(timezone)?;
    Packet::seal(packet)
}

/// Wired has been stopped in a room, which staff are told with a way to get there.
///
/// # Errors
///
/// [`WriteError`] when the hotel's texts for it are too long to send.
pub fn stopped(room: i32, title: &str, message: &str, link: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(NOTICE);
    packet.write_string(STAFF_NOTICE)?;
    let there = format!("event:navigator/goto/{room}");
    let parts = [
        ("linkTitle", link),
        ("linkUrl", there.as_str()),
        ("title", title),
        ("message", message),
    ];
    packet.write_i32(i32::try_from(parts.len()).unwrap_or(i32::MAX));
    for (name, text) in parts {
        packet.write_string(name)?;
        packet.write_string(text)?;
    }
    Packet::seal(packet)
}
