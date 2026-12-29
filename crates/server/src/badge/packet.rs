//! What a client is told of badges.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use crate::shop::NewBadge;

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

#[cfg(test)]
mod tests {
    use super::rarity;

    #[test]
    fn the_fewer_have_a_badge_the_rarer_it_is() {
        let tiers = [0, 1, 2, 3, 4, 6, 7, 10, 11, 50, 51].map(rarity);
        assert_eq!(tiers, [0, 6, 5, 5, 4, 4, 3, 3, 2, 2, 0]);
    }
}
