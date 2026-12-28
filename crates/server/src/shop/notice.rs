//! What a client is told of what somebody buys, or cannot.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::packet::{Counter, write_offer};
use super::{NewBadge, Offer};

const SOLD_OUT: Header = Header::new(377);
const BOUGHT: Header = Header::new(869);
const DRAWN_LATER: Header = Header::new(933);
const FAILED: Header = Header::new(1404);
const NOBODY_THERE: Header = Header::new(1517);
const NOTICE: Header = Header::new(1992);
const DRAWN: Header = Header::new(2316);
const BADGE: Header = Header::new(2493);
const BUBBLE: Header = Header::new(2580);
const EFFECT: Header = Header::new(2867);
const UNAVAILABLE: Header = Header::new(3770);
const TOO_POOR: Header = Header::new(3914);

/// Why somebody cannot buy something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setback {
    /// Something went wrong.
    Failure,
    /// They have the badge that is in it.
    HasBadge,
    /// They may not.
    Forbidden,
    /// It is for the club.
    ForTheClub,
    /// They have been told why already.
    Told,
}

/// How a draw went for somebody.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Draw {
    /// They have it.
    Won,
    /// They do not.
    Lost,
}

/// Somebody does not get what they wanted, for the reason with this number.
///
/// # Errors
///
/// Never.
pub fn not_bought(number: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(FAILED);
    packet.write_i32(number);
    Packet::seal(packet)
}

/// Somebody does not get what they wanted to buy.
///
/// # Errors
///
/// Never.
pub fn setback(why: Setback) -> Result<Packet, WriteError> {
    let (header, number) = match why {
        Setback::Failure => (FAILED, 0),
        Setback::HasBadge => (FAILED, 1),
        Setback::Forbidden => (UNAVAILABLE, 0),
        Setback::ForTheClub => (UNAVAILABLE, 1),
        Setback::Told => (UNAVAILABLE, 2),
    };
    let mut packet = PacketWriter::new(header);
    packet.write_i32(number);
    Packet::seal(packet)
}

/// Somebody does not have the credits, or not enough of the other currency, or neither.
///
/// # Errors
///
/// Never.
pub fn too_poor(of_credits: bool, of_points: bool, currency: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(TOO_POOR);
    packet.write_bool(of_credits);
    packet.write_bool(of_points);
    packet.write_i32(currency);
    Packet::seal(packet)
}

/// There is none left.
///
/// # Errors
///
/// Never.
pub fn sold_out() -> Result<Packet, WriteError> {
    Packet::seal(PacketWriter::new(SOLD_OUT))
}

/// Somebody has bought this.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn bought(counter: Counter<'_>, offer: &Offer) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(BOUGHT);
    write_offer(&mut packet, counter, offer)?;
    Packet::seal(packet)
}

/// Somebody has bought something there is nothing to say of.
///
/// # Errors
///
/// Never.
pub fn done() -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(BOUGHT);
    packet.write_i32(0);
    packet.write_string("")?;
    packet.write_bool(false);
    for _ in 0..3 {
        packet.write_i32(0);
    }
    packet.write_bool(true);
    // One thing, which is none.
    packet.write_i32(1);
    packet.write_string("s")?;
    packet.write_i32(0);
    packet.write_string("")?;
    packet.write_i32(1);
    packet.write_bool(false);
    packet.write_i32(0);
    packet.write_bool(false);
    Packet::seal(packet)
}

/// Somebody has a badge they did not have.
///
/// # Errors
///
/// [`WriteError`] when its code is too long to send.
pub fn badge(badge: &NewBadge) -> Result<Packet, WriteError> {
    badge_from(badge, "")
}

/// The same, from somebody.
///
/// # Errors
///
/// [`WriteError`] when its code or their name is too long to send.
pub fn badge_from(badge: &NewBadge, giver: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(BADGE);
    packet.write_i32(badge.id);
    packet.write_string(&badge.code)?;
    packet.write_string(giver)?;
    let owners = badge.owners.max(1);
    packet.write_i32(owners);
    packet.write_i32(rarity(owners));
    Packet::seal(packet)
}

/// How rare a badge is that this many have, as the client counts it.
pub(crate) const fn rarity(owners: i32) -> i32 {
    match owners {
        1 => 6,
        // The client calls these legendary, and those after them mythical.
        2..=3 => 5,
        4..=6 => 4,
        7..=10 => 3,
        11..=50 => 2,
        _ => 0,
    }
}

/// The same in a bubble at the side, with the picture of it.
///
/// # Errors
///
/// [`WriteError`] when that is too long to send.
pub fn badge_notice(code: &str, text: &str) -> Result<Packet, WriteError> {
    let picture = format!("${{image.library.url}}album1584/{code}.gif");
    notice(
        "received.badge",
        &[
            ("image", &picture),
            ("display", "BUBBLE"),
            ("message", text),
        ],
    )
}

/// Somebody has got a gift from somebody, or time in the club if it says so.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn gift_notice(is_club: bool, text: &str) -> Result<Packet, WriteError> {
    notice(
        if is_club {
            "received.gift"
        } else {
            "received.badge"
        },
        &[
            ("image", "${image.library.url}notifications/gift.gif"),
            ("display", "BUBBLE"),
            ("message", text),
        ],
    )
}

/// Nobody is called by the name somebody wants to give something to, or they want nothing of them.
///
/// # Errors
///
/// Never.
pub fn nobody_there() -> Result<Packet, WriteError> {
    Packet::seal(PacketWriter::with_capacity(NOBODY_THERE, 0))
}

/// Something in a bubble at the side.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn remark(text: &str) -> Result<Packet, WriteError> {
    notice(
        "admin.transient",
        &[("display", "BUBBLE"), ("message", text)],
    )
}

pub(crate) fn notice(name: &str, details: &[(&str, &str)]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(NOTICE);
    packet.write_string(name)?;
    packet.write_i32(i32::try_from(details.len()).unwrap_or(i32::MAX));
    for (name, detail) in details {
        packet.write_string(name)?;
        packet.write_string(detail)?;
    }
    Packet::seal(packet)
}

/// Somebody has an effect that lasts for this many seconds, or for good if that is 0.
///
/// # Errors
///
/// Never.
pub fn effect(number: i32, lasts: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(EFFECT);
    packet.write_i32(number);
    packet.write_i32(0);
    packet.write_i32(if lasts > 0 { lasts } else { i32::MAX });
    packet.write_bool(lasts <= 0);
    Packet::seal(packet)
}

/// Somebody may talk in this bubble from now on.
///
/// # Errors
///
/// Never.
pub fn bubble(number: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(BUBBLE);
    packet.write_bool(true);
    packet.write_i32(number);
    Packet::seal(packet)
}

/// Lots are drawn for what somebody wants, in a while.
///
/// # Errors
///
/// [`WriteError`] when its name is too long to send.
pub fn drawn_later(what: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(DRAWN_LATER);
    packet.write_string(what)?;
    Packet::seal(packet)
}

/// Lots have been drawn for it.
///
/// # Errors
///
/// [`WriteError`] when its name is too long to send.
pub fn drawn(what: &str, draw: Draw) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(DRAWN);
    packet.write_string(what)?;
    packet.write_u8(match draw {
        Draw::Won => 0,
        Draw::Lost => 1,
    });
    Packet::seal(packet)
}

#[cfg(test)]
mod tests {
    use super::rarity;

    #[test]
    fn a_badge_is_as_rare_as_the_emulator_says() {
        let owners = [0, 1, 2, 3, 4, 6, 7, 10, 11, 50, 51];
        assert_eq!(owners.map(rarity), [0, 6, 5, 5, 4, 4, 3, 3, 2, 2, 0]);
    }
}
