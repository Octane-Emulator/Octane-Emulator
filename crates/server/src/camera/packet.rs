//! What clients are told of photos.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::CameraCare;

const ENTERED: Header = Header::new(133);
const PUBLISHED: Header = Header::new(2057);
const BOUGHT: Header = Header::new(2783);
const THUMBNAIL: Header = Header::new(3595);
const PHOTO: Header = Header::new(3696);
const PRICES: Header = Header::new(3878);
const NOT_BOUGHT: Header = Header::new(10327);

/// What came of publishing a photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Published<'a> {
    /// Others can see it, at this address.
    Done(&'a str),
    /// The last one was so short ago that they have to wait for so many seconds.
    Wait(i64, &'a str),
    /// Nothing.
    Failed,
}

/// A photo is ready, in a file of this name. Without one there is none.
///
/// # Errors
///
/// [`WriteError`] when the name is too long.
pub fn photo(file: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PHOTO);
    packet.write_string(file)?;
    Packet::seal(packet)
}

/// The navigator has a picture of the room, or has not.
///
/// # Errors
///
/// Never.
pub fn thumbnail(is_there: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(THUMBNAIL);
    packet.write_bool(is_there);
    // Whether the hotel has drawn as much as it wants to, which it never says.
    packet.write_bool(false);
    Packet::seal(packet)
}

/// What it costs to buy a photo and to publish it.
///
/// # Errors
///
/// Never.
pub fn prices(care: &CameraCare) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PRICES);
    for number in [
        care.credits,
        care.points,
        care.publish_points,
        care.currency.get(),
        care.publish_currency.get(),
    ] {
        packet.write_i32(number);
    }
    Packet::seal(packet)
}

/// Somebody has bought their photo, or has not.
///
/// # Errors
///
/// Never.
pub fn bought(is_theirs: bool) -> Result<Packet, WriteError> {
    let header = if is_theirs { BOUGHT } else { NOT_BOUGHT };
    Packet::seal(PacketWriter::new(header))
}

/// What came of publishing a photo.
///
/// # Errors
///
/// [`WriteError`] when its address is too long.
pub fn published(came_to: Published<'_>) -> Result<Packet, WriteError> {
    let (is_done, wait, address) = match came_to {
        Published::Done(address) => (true, 0, address),
        Published::Wait(wait, address) => (false, wait, address),
        Published::Failed => (false, 0, ""),
    };
    let mut packet = PacketWriter::new(PUBLISHED);
    packet.write_bool(is_done);
    packet.write_i32(i32::try_from(wait).unwrap_or(i32::MAX));
    if !address.is_empty() {
        packet.write_string(address)?;
    }
    Packet::seal(packet)
}

/// A photo is in the competition, or is not, for this reason.
///
/// # Errors
///
/// Never.
pub fn entered(refusal: Option<&str>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ENTERED);
    packet.write_bool(refusal.is_none());
    packet.write_string(refusal.unwrap_or_default())?;
    Packet::seal(packet)
}
