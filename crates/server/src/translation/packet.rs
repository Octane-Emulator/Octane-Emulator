//! What a client is told of it.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{LANGUAGES, Translation};

const LISTED: Header = Header::new(5106);
const TRANSLATED: Header = Header::new(5107);

/// The languages there are.
///
/// # Errors
///
/// None that can happen: they are always the same.
pub fn languages() -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(LISTED);
    packet.write_bool(true);
    packet.write_string("")?;
    packet.write_i32(i32::try_from(LANGUAGES.len()).unwrap_or(i32::MAX));
    for (code, name) in LANGUAGES {
        packet.write_string(code)?;
        packet.write_string(name)?;
    }
    Packet::seal(packet)
}

/// A text that has been translated or not, with the number the client gave it.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn translated(number: i32, translation: &Translation) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(TRANSLATED);
    packet.write_i32(number);
    packet.write_bool(translation.is_done());
    packet.write_string(&translation.refusal)?;
    packet.write_string(&translation.text)?;
    packet.write_string(&translation.translated)?;
    packet.write_string(&translation.from)?;
    packet.write_string(&translation.to)?;
    Packet::seal(packet)
}
