//! What a client is told of badges.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Badge, Owners};
use crate::shop::NewBadge;

const ALL: Header = Header::new(717);
const WORN: Header = Header::new(1087);
const NEW: Header = Header::new(2493);

/// Somebody has a badge they did not have.
///
/// # Errors
///
/// [`WriteError`] when its code is too long to send.
pub fn new(badge: &NewBadge) -> Result<Packet, WriteError> {
    from(badge, "")
}

/// The same, from somebody.
///
/// # Errors
///
/// [`WriteError`] when its code or their name is too long to send.
pub fn from(badge: &NewBadge, giver: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(NEW);
    packet.write_i32(badge.id);
    packet.write_string(&badge.code)?;
    packet.write_string(giver)?;
    write_owners(&mut packet, badge.owners.max(1));
    Packet::seal(packet)
}

/// Everything somebody has, and then what of it they wear.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn all(badges: &[Badge], owners: &Owners) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ALL);
    packet.write_i32(count(badges.len()));
    for badge in badges {
        packet.write_i32(badge.id);
        packet.write_string(&badge.code)?;
        write_owners(&mut packet, of(badge, owners));
    }
    let worn = badges.iter().filter(|badge| badge.slot > 0);
    packet.write_i32(count(worn.clone().count()));
    for badge in worn {
        packet.write_i32(badge.slot);
        packet.write_string(&badge.code)?;
    }
    Packet::seal(packet)
}

/// What somebody wears.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn worn(user: i32, badges: &[Badge], owners: &Owners) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(WORN);
    packet.write_i32(user);
    packet.write_i32(count(badges.len()));
    for badge in badges {
        packet.write_i32(badge.slot);
        packet.write_string(&badge.code)?;
        write_owners(&mut packet, of(badge, owners));
    }
    Packet::seal(packet)
}

fn of(badge: &Badge, owners: &Owners) -> i32 {
    owners.get(&badge.code).copied().unwrap_or_default()
}

fn write_owners(packet: &mut PacketWriter, owners: i32) {
    packet.write_i32(owners);
    packet.write_i32(rarity(owners));
}

/// How rare a badge is that this many have, as the client counts it.
pub(crate) const fn rarity(owners: i32) -> i32 {
    match owners {
        1 => 6,
        2..=3 => 5,
        4..=6 => 4,
        7..=10 => 3,
        11..=50 => 2,
        _ => 0,
    }
}

fn count(length: usize) -> i32 {
    i32::try_from(length).unwrap_or(i32::MAX)
}

#[cfg(test)]
mod tests {
    use super::rarity;

    #[test]
    fn the_fewer_have_a_badge_the_rarer_it_is() {
        let tiers = [0, 1, 2, 3, 4, 6, 7, 10, 11, 50, 51].map(rarity);
        assert_eq!(tiers, [0, 6, 5, 5, 4, 4, 3, 3, 2, 2, 0]);
    }
}
