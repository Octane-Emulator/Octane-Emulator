//! What clients are told of what names are dressed up with.

use std::collections::HashMap;

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::rules::is_reserved;
use super::{Finery, NickIcon, Offers, Prefix};

const PREFIXES: Header = Header::new(7001);
const RECEIVED: Header = Header::new(7002);
const WORN: Header = Header::new(7003);
const ALL: Header = Header::new(7004);
const NOT_BOUGHT: Header = Header::new(7005);

fn count(packet: &mut PacketWriter, of: usize) {
    packet.write_i32(i32::try_from(of).unwrap_or(i32::MAX));
}

fn look(packet: &mut PacketWriter, prefix: &Prefix) -> Result<(), WriteError> {
    for text in [
        &prefix.text,
        &prefix.colour,
        &prefix.icon,
        &prefix.effect,
        &prefix.font,
    ] {
        packet.write_string(text)?;
    }
    Ok(())
}

fn whole(header: Header, prefix: &Prefix) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(header);
    packet.write_i32(prefix.id);
    look(&mut packet, prefix)?;
    Packet::seal(packet)
}

/// The texts somebody has.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn prefixes(prefixes: &[Prefix]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PREFIXES);
    count(&mut packet, prefixes.len());
    for prefix in prefixes {
        packet.write_i32(prefix.id);
        look(&mut packet, prefix)?;
        packet.write_i32(prefix.is_worn.into());
    }
    Packet::seal(packet)
}

/// Somebody has this text from now on.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn received(prefix: &Prefix) -> Result<Packet, WriteError> {
    whole(RECEIVED, prefix)
}

/// Somebody has this text on, or none.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn worn(prefix: Option<&Prefix>) -> Result<Packet, WriteError> {
    prefix.map_or_else(
        || whole(WORN, &Prefix::default()),
        |prefix| whole(WORN, prefix),
    )
}

/// Somebody has not bought a text, for this reason.
///
/// # Errors
///
/// [`WriteError`] when that is too long to send.
pub fn not_bought(why: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(NOT_BOUGHT);
    packet.write_string(why)?;
    Packet::seal(packet)
}

fn theirs(packet: &mut PacketWriter, own: Option<(i32, bool)>) {
    packet.write_i32(own.is_some().into());
    packet.write_i32(own.is_some_and(|(_, is_worn)| is_worn).into());
    packet.write_i32(own.map_or(0, |(id, _)| id));
}

/// All there is for names, what somebody has of it, and what it costs to make up a text.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn everything(finery: &Finery, offers: &Offers) -> Result<Packet, WriteError> {
    let icons: HashMap<String, &NickIcon> = finery
        .icons
        .iter()
        .map(|icon| (icon.key.to_lowercase(), icon))
        .collect();
    let own: HashMap<i32, &Prefix> = finery
        .prefixes
        .iter()
        .filter(|prefix| prefix.offer > 0)
        .map(|prefix| (prefix.offer, prefix))
        .collect();
    let mut packet = PacketWriter::new(ALL);
    count(&mut packet, offers.icons.len());
    for offer in &offers.icons {
        packet.write_string(&offer.key)?;
        packet.write_string(&offer.name)?;
        packet.write_i32(offer.points);
        packet.write_i32(offer.currency);
        let icon = icons.get(&offer.key.to_lowercase());
        theirs(&mut packet, icon.map(|icon| (icon.id, icon.is_worn)));
    }
    packet.write_string(&finery.order)?;
    for (name, otherwise) in [
        ("max_length", 15),
        ("price_credits", 5),
        ("price_points", 0),
        ("points_type", 0),
        ("font_price_credits", 10),
        ("font_price_points", 0),
        ("font_points_type", 0),
    ] {
        packet.write_i32(offers.setting(name, otherwise));
    }
    // One with a word in it that is reserved is seen by those who have it.
    let is_shown = |offer: &&Prefix| {
        own.contains_key(&offer.offer) || !is_reserved(&offer.text, &offers.reserved)
    };
    let shown: Vec<&Prefix> = offers.prefixes.iter().filter(is_shown).collect();
    count(&mut packet, shown.len());
    for offer in shown {
        packet.write_i32(offer.offer);
        packet.write_string(&offer.name)?;
        look(&mut packet, offer)?;
        packet.write_i32(offer.points);
        packet.write_i32(offer.currency);
        let prefix = own.get(&offer.offer);
        theirs(
            &mut packet,
            prefix.map(|prefix| (prefix.id, prefix.is_worn)),
        );
    }
    count(&mut packet, finery.prefixes.len());
    for prefix in &finery.prefixes {
        packet.write_i32(prefix.id);
        packet.write_string(&prefix.name)?;
        look(&mut packet, prefix)?;
        packet.write_i32(prefix.is_worn.into());
        packet.write_i32(prefix.is_own.into());
        packet.write_i32(prefix.points);
        packet.write_i32(prefix.currency);
        packet.write_i32(prefix.offer);
    }
    Packet::seal(packet)
}
