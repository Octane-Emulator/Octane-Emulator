//! What people are told of habbicons.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Album, CATEGORY, Icon, Standing};
use crate::furniture::packet::things_are_new;

const OWN: Header = Header::new(9465);
const CHANGED: Header = Header::new(9466);
const SHOP: Header = Header::new(9467);
const ONE: Header = Header::new(9463);

/// Which ones somebody has, and which they used last.
///
/// # Errors
///
/// [`WriteError`] when they are too many for one packet.
pub fn own(album: &Album) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(OWN);
    let theirs = || {
        let icons = album.icons.iter();
        icons.filter(|icon| icon.standing.is_collected())
    };
    packet.write_i32(length(theirs().count()));
    for icon in theirs() {
        packet.write_i32(icon.id);
        packet.write_i32(icon.standing as i32);
    }
    packet.write_i32(length(album.recent.len()));
    for &id in &album.recent {
        packet.write_i32(id);
    }
    Packet::seal(packet)
}

/// Those somebody has and has not seen yet, if there are any.
#[must_use]
pub fn unseen(album: &Album) -> Option<Result<Packet, WriteError>> {
    (!album.unseen.is_empty()).then(|| things_are_new(&[(CATEGORY, album.unseen.clone())]))
}

/// How somebody stands with one from now on.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn changed(id: i32, standing: Standing) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CHANGED);
    packet.write_i32(id);
    packet.write_i32(standing as i32);
    Packet::seal(packet)
}

/// All there is to be had, by collection.
///
/// # Errors
///
/// [`WriteError`] when it is too much for one packet.
pub fn shop(album: &Album) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SHOP);
    packet.write_i32(length(album.collections.len()));
    for collection in &album.collections {
        packet.write_i32(collection.id);
        packet.write_string(&collection.name)?;
        packet.write_bool(collection.is_complete);
        packet.write_i32(collection.reward);
        packet.write_i32(collection.reward_standing as i32);
        packet.write_i32(collection.price.credits);
        packet.write_i32(collection.price.points);
        packet.write_i32(collection.price.currency);
        packet.write_i32(length(collection.icons.len()));
        for icon in &collection.icons {
            write_icon(&mut packet, icon)?;
        }
    }
    Packet::seal(packet)
}

/// What there is to know about one.
///
/// # Errors
///
/// [`WriteError`] when its name is too long.
pub fn one(icon: &Icon) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ONE);
    write_icon(&mut packet, icon)?;
    Packet::seal(packet)
}

fn write_icon(packet: &mut PacketWriter, icon: &Icon) -> Result<(), WriteError> {
    packet.write_i32(icon.id);
    packet.write_string(&icon.name)?;
    packet.write_i32(icon.collection);
    packet.write_i32(icon.standing as i32);
    packet.write_i32(icon.price.credits);
    packet.write_i32(icon.price.points);
    packet.write_i32(icon.price.currency);
    Ok(())
}

/// How many there are, as it is written.
fn length(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}
