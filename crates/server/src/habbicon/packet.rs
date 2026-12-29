//! What a client is told of habbicons.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Album, Habbicon, Price, State};
use crate::furniture::packet::{HABBICON, things_are_new};

const ONE: Header = Header::new(9463);
const OWNED: Header = Header::new(9465);
const CHANGED: Header = Header::new(9466);
const SHOP: Header = Header::new(9467);

/// How many there are, as a client counts.
fn count(many: usize) -> i32 {
    i32::try_from(many).unwrap_or(i32::MAX)
}

/// The habbicons somebody has or can claim, and those they have used last.
///
/// # Errors
///
/// [`WriteError`] when there are too many to send.
pub fn owned(album: &Album) -> Result<Packet, WriteError> {
    let all = album.habbicons.iter();
    let theirs: Vec<&Habbicon> = all.filter(|one| one.state.is_collected()).collect();
    let mut packet = PacketWriter::new(OWNED);
    packet.write_i32(count(theirs.len()));
    for one in theirs {
        packet.write_i32(one.id);
        packet.write_i32(one.state.get());
    }
    packet.write_i32(count(album.recent.len()));
    for &id in &album.recent {
        packet.write_i32(id);
    }
    Packet::seal(packet)
}

/// Those somebody has not looked at yet, if there are any.
#[must_use]
pub fn unseen(album: &Album) -> Option<Result<Packet, WriteError>> {
    let has_any = !album.unseen.is_empty();
    has_any.then(|| things_are_new(&[(HABBICON, album.unseen.clone())]))
}

/// Somebody stands otherwise with a habbicon than before.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn changed(habbicon: i32, state: State) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CHANGED);
    packet.write_i32(habbicon);
    packet.write_i32(state.get());
    Packet::seal(packet)
}

/// Every collection there is, with what is in it.
///
/// # Errors
///
/// [`WriteError`] when there is too much of it to send.
pub fn shop(album: &Album) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SHOP);
    packet.write_i32(count(album.collections.len()));
    for set in &album.collections {
        packet.write_i32(set.id);
        packet.write_string(&set.name)?;
        packet.write_bool(set.is_complete);
        packet.write_i32(set.reward);
        packet.write_i32(set.reward_state.get());
        write_price(&mut packet, set.price);
        packet.write_i32(count(set.members.len()));
        for member in &set.members {
            write(&mut packet, member)?;
        }
    }
    Packet::seal(packet)
}

/// A single habbicon.
///
/// # Errors
///
/// [`WriteError`] when its name is too long to send.
pub fn one(habbicon: &Habbicon) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ONE);
    write(&mut packet, habbicon)?;
    Packet::seal(packet)
}

fn write(packet: &mut PacketWriter, habbicon: &Habbicon) -> Result<(), WriteError> {
    packet.write_i32(habbicon.id);
    packet.write_string(&habbicon.name)?;
    packet.write_i32(habbicon.collection);
    packet.write_i32(habbicon.state.get());
    write_price(packet, habbicon.price);
    Ok(())
}

fn write_price(packet: &mut PacketWriter, price: Price) {
    packet.write_i32(price.credits);
    packet.write_i32(price.points);
    packet.write_i32(price.currency);
}
