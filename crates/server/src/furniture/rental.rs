//! Furniture that is rented, for longer than it was or for good.

use polaris_game::ItemId;
use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use crate::purse::{Booked, Booking};

const OFFER: Header = Header::new(35);

/// How many seconds a day has.
const A_DAY: i64 = 86_400;

/// The last moment something can be rented until: the database knows of no later one, and one before that is
/// kept free for what is its owner's for good.
const LAST: i64 = i32::MAX as i64 - 1;

/// How many seconds before its time something may be gone: whoever has it counts by a clock of their own.
pub const SLACK: i64 = 5;

/// Somebody rents something of theirs for longer, or gets it for good.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extension {
    /// What.
    pub item: ItemId,
    /// Who.
    pub user: i32,
    /// What they pay. It is nothing where it is free.
    pub bookings: Vec<Booking>,
    /// For how many days more, or `None` for good.
    pub days: Option<i32>,
    /// When that is, in seconds since 1970.
    pub now: i64,
}

impl Extension {
    /// Until when it is rented from now on that was until then, or `None` when it is theirs.
    #[must_use]
    pub fn until(&self, before: i64) -> Option<i64> {
        let days = i64::from(self.days?.max(0));
        let until = before.max(self.now).saturating_add(days * A_DAY);
        Some(until.min(LAST))
    }
}

/// What came of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extended {
    /// Until when it is rented, or `None` when it is theirs.
    pub until: Option<i64>,
    /// A line for each payment.
    pub lines: Vec<Booked>,
}

/// What it costs to rent something for longer, or to have it for good.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Price<'a> {
    /// Whether it hangs on a wall, as the client has it.
    pub hangs: bool,
    /// What it is called.
    pub name: &'a str,
    /// Whether it is for good.
    pub is_for_good: bool,
    /// In credits.
    pub credits: i32,
    /// In the other currency.
    pub points: i32,
    /// Which that is.
    pub currency: i32,
}

/// Tells somebody what it costs.
///
/// # Errors
///
/// [`WriteError`] when its name is too long to send.
pub fn price(price: &Price<'_>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(OFFER, 20 + price.name.len());
    packet.write_bool(price.hangs);
    packet.write_string(price.name)?;
    packet.write_bool(price.is_for_good);
    packet.write_i32(price.credits);
    packet.write_i32(price.points);
    packet.write_i32(price.currency);
    Packet::seal(packet)
}

#[cfg(test)]
mod tests {
    use polaris_game::ItemId;

    use super::Extension;

    #[test]
    fn more_days_come_on_top_of_what_is_left() {
        let mut extension = Extension {
            item: ItemId::new(1),
            user: 1,
            bookings: Vec::new(),
            days: Some(2),
            now: 1_000,
        };
        assert_eq!(extension.until(5_000), Some(177_800));
        assert_eq!(extension.until(500), Some(173_800));
        extension.days = Some(i32::MAX);
        assert_eq!(extension.until(5_000), Some(2_147_483_646));
        extension.days = None;
        assert_eq!(extension.until(5_000), None);
    }
}
