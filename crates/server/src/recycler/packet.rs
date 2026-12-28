//! What clients are told of the recycler.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Prizes, RecyclerCare};
use crate::furniture::Catalogue;

const OPENED: Header = Header::new(56);
const FINISHED: Header = Header::new(468);
const ITEMS_REMOVED: Header = Header::new(2813);
const PRIZES: Header = Header::new(3164);
const STATE: Header = Header::new(3433);

/// What a client knows a bubble to talk in by, among prizes.
const BUBBLE: &str = "chat_style";

fn count(packet: &mut PacketWriter, of: usize) {
    packet.write_i32(i32::try_from(of).unwrap_or(i32::MAX));
}

/// Everything there is to win, and how rare it is.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn prizes(
    prizes: &Prizes,
    care: &RecyclerCare,
    catalogue: &Catalogue,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PRIZES);
    let levels = prizes.levels();
    count(&mut packet, levels.len());
    for (level, prizes) in levels {
        packet.write_i32(level);
        packet.write_i32(care.chance(level));
        let furniture = prizes.furniture.iter();
        let furniture: Vec<_> = furniture
            .filter_map(|&article| catalogue.article(article))
            .collect();
        count(
            &mut packet,
            furniture.len().saturating_add(prizes.bubbles.len()),
        );
        for article in furniture {
            packet.write_string(&article.definition.name)?;
            packet.write_i32(1);
            packet.write_string(article.sort.letter())?;
            packet.write_i32(article.definition.sprite);
        }
        for &bubble in &prizes.bubbles {
            packet.write_string("")?;
            packet.write_i32(1);
            packet.write_string(BUBBLE)?;
            packet.write_i32(bubble);
        }
    }
    Packet::seal(packet)
}

/// Whether somebody can use the recycler, or how many seconds they still have to wait.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes.
pub fn state(is_open: bool, wait: i32) -> Result<Packet, WriteError> {
    let (state, wait) = match (is_open, wait) {
        (false, _) => (2, 0),
        (true, 1..) => (3, wait),
        (true, _) => (1, 0),
    };
    let mut packet = PacketWriter::new(STATE);
    packet.write_i32(state);
    packet.write_i32(wait);
    Packet::seal(packet)
}

/// The recycler has given somebody this box, or nothing.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes.
pub fn finished(gives: Option<i32>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(FINISHED);
    packet.write_i32(if gives.is_some() { 1 } else { 2 });
    packet.write_i32(gives.unwrap_or(0));
    Packet::seal(packet)
}

/// Somebody has all of these no longer.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn items_removed(shown_ids: &[i32]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ITEMS_REMOVED);
    count(&mut packet, shown_ids.len());
    for &id in shown_ids {
        packet.write_i32(id);
    }
    Packet::seal(packet)
}

/// Somebody has opened a box, and this bubble was in it.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes.
pub fn bubble_opened(bubble: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(OPENED);
    packet.write_string(BUBBLE)?;
    packet.write_i32(bubble);
    packet.write_string(&format!("chat_bubble_{bubble}"))?;
    // Nothing was put anywhere.
    packet.write_i32(0);
    packet.write_string("")?;
    packet.write_bool(false);
    packet.write_string("")?;
    Packet::seal(packet)
}
