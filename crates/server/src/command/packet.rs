//! What a client is told by those who run the hotel.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

const SPECIAL_EFFECT: Header = Header::new(2163);
const FORWARD: Header = Header::new(160);
const ROOM_ALERT: Header = Header::new(934);
const CLOSING: Header = Header::new(1050);
const STAFF_CHAT: Header = Header::new(1587);
const ERROR: Header = Header::new(1600);
const HOTEL_ALERT: Header = Header::new(2030);
const NOTES: Header = Header::new(2035);
const OFFERED: Header = Header::new(4050);
const ALERT: Header = Header::new(3801);

/// The error that says somebody has been shown out of a room.
const KICKED: i32 = 4008;
/// Whom the messenger shows a line from that is for all the staff.
const ALL_STAFF: i32 = -1;

/// A text in a window of its own.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn alert(text: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ALERT);
    packet.write_string(text)?;
    Packet::seal(packet)
}

/// The window in which somebody is told something that is for them alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Window {
    /// The usual one.
    #[default]
    Plain,
    /// The one that is meant for long texts.
    Scroll,
}

impl Window {
    /// The older one of the two, if it is to be that.
    #[must_use]
    pub const fn older(is_older: bool) -> Self {
        if is_older { Self::Scroll } else { Self::Plain }
    }

    /// A text in it.
    ///
    /// # Errors
    ///
    /// [`WriteError`] when it is too long to send.
    pub fn show(self, text: &str) -> Result<Packet, WriteError> {
        match self {
            Self::Plain => alert(text),
            Self::Scroll => note(text),
        }
    }

    /// Several texts in it, of which the usual one only shows the first.
    ///
    /// # Errors
    ///
    /// [`WriteError`] when they are too long to send.
    pub fn show_all(self, texts: &[String]) -> Result<Packet, WriteError> {
        match self {
            Self::Plain => alert(texts.first().map_or("", String::as_str)),
            Self::Scroll => notes(texts),
        }
    }
}

/// A text from the hotel, with somewhere to go on reading, or nothing.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn hotel_alert(text: &str, link: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(HOTEL_ALERT);
    packet.write_string(text)?;
    packet.write_string(link)?;
    Packet::seal(packet)
}

/// A text from whoever runs the room.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn room_alert(text: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ROOM_ALERT);
    packet.write_i32(0);
    packet.write_string(text)?;
    Packet::seal(packet)
}

/// A long text, to scroll through.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn note(text: &str) -> Result<Packet, WriteError> {
    notes(&[text.to_owned()])
}

/// The same of several texts, one below the other.
///
/// # Errors
///
/// [`WriteError`] when they are too long to send.
pub fn notes(texts: &[String]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(NOTES);
    packet.write_i32(i32::try_from(texts.len()).unwrap_or(i32::MAX));
    for text in texts {
        packet.write_string(text)?;
    }
    Packet::seal(packet)
}

/// Has the client go to a room.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn forward(room: i32) -> Result<Packet, WriteError> {
    number(FORWARD, room)
}

/// The hotel closes in so many minutes.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn closing(minutes: u16) -> Result<Packet, WriteError> {
    number(CLOSING, minutes.into())
}

/// They are being shown out of the room.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn kicked() -> Result<Packet, WriteError> {
    number(ERROR, KICKED)
}

/// The room turns (0), shakes (1), grows (2) or flickers (3) for a while.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn special_effect(effect: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SPECIAL_EFFECT);
    packet.write_i32(effect);
    Packet::seal(packet)
}

/// A line for all the staff to read in their messenger, from this user.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn staff_chat(text: &str, user: i32, name: &str, figure: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(STAFF_CHAT);
    packet.write_i32(ALL_STAFF);
    packet.write_string(text)?;
    // How many seconds ago it was written.
    packet.write_i32(0);
    packet.write_string(&format!("{name}/{figure}/{user}"))?;
    Packet::seal(packet)
}

/// A line for the staff as if somebody had written it to them who need not be a friend of theirs.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn staff_notice(user: i32, text: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(STAFF_CHAT);
    packet.write_i32(user);
    packet.write_string(text)?;
    // How many seconds ago it was written.
    packet.write_i32(0);
    Packet::seal(packet)
}

fn number(header: Header, number: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(header, 4);
    packet.write_i32(number);
    Packet::seal(packet)
}

/// The commands a client offers whoever begins to type one, each with what it does.
///
/// # Errors
///
/// [`WriteError`] when that is more than goes into a packet.
pub fn offered(commands: &[(&str, String)]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(OFFERED);
    packet.write_i32(i32::try_from(commands.len()).unwrap_or(i32::MAX));
    for (word, text) in commands {
        packet.write_string(word)?;
        packet.write_string(text)?;
    }
    Packet::seal(packet)
}
