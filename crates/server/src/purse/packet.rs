//! What somebody's client is told of their money.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Currency, MoneyCare, Purse};

const ALL: Header = Header::new(2018);
const CHANGED: Header = Header::new(2275);
const CREDITS: Header = Header::new(3475);

/// How many credits they have.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn credits(purse: &Purse) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CREDITS);
    // The client reads a number with something behind the point, which there never is.
    packet.write_string(&format!("{}.0", purse.amount(Currency::CREDITS)))?;
    Packet::seal(packet)
}

/// How much they have of everything else. `None` when the hotel does not say what that is.
///
/// # Errors
///
/// None that can happen: the packet is as short as the list of currencies.
#[must_use]
pub fn all(purse: &Purse, care: &MoneyCare) -> Option<Result<Packet, WriteError>> {
    let currencies = care.told()?;
    let write = || {
        let mut packet = PacketWriter::new(ALL);
        packet.write_i32(i32::try_from(currencies.len()).unwrap_or(i32::MAX));
        for &currency in &currencies {
            packet.write_i32(currency.get());
            packet.write_i32(purse.amount(currency));
        }
        Packet::seal(packet)
    };
    Some(write())
}

/// How much they have of a currency, after so much of it has come or gone.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn changed(purse: &Purse, currency: Currency, by: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CHANGED);
    packet.write_i32(purse.amount(currency));
    packet.write_i32(by);
    packet.write_i32(currency.get());
    Packet::seal(packet)
}
