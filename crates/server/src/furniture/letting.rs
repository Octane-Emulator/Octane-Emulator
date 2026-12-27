//! Spaces in rooms that people rent to build in, as the hotel lets them and as clients are told.

use polaris_game::{Lease, Space};
use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use crate::purse::{Booked, Booking};

const SPACE: Header = Header::new(3559);
const LET: Header = Header::new(2046);
const NOT_LET: Header = Header::new(1868);

/// What clients are told that somebody who rents a space is called when nobody does.
pub const NOBODY: &str = "Unknown";

/// Why somebody may not rent a space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hindrance {
    /// Somebody rents it.
    Taken,
    /// They rent another.
    HasAnother,
    /// They cannot pay for it.
    TooDear,
    /// They are not in the club.
    NoMember,
}

impl Hindrance {
    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Taken => 100,
            Self::HasAnother => 103,
            Self::TooDear => 200,
            Self::NoMember => 203,
        }
    }
}

/// Somebody rents a space.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tenancy {
    /// Which.
    pub item: i32,
    /// Who, and until when.
    pub lease: Lease,
    /// What they pay, unless they need not.
    pub booking: Option<Booking>,
    /// When that is, in seconds since 1970.
    pub now: i64,
}

/// What came of it: a line for the payment, if there was one, or why nothing did.
pub type Let = Result<Option<Booked>, Hindrance>;

/// Who rents a space, who that is, and what it costs somebody or why they may not have it.
///
/// # Errors
///
/// [`WriteError`] when the name is too long to send.
pub fn space(
    space: &Space,
    tenant: &str,
    hindrance: Option<Hindrance>,
    now: i64,
) -> Result<Packet, WriteError> {
    let left = i64::from(space.lease.until).saturating_sub(now);
    let mut packet = PacketWriter::with_capacity(SPACE, 24 + tenant.len());
    packet.write_bool(space.lease.holds(now));
    packet.write_i32(hindrance.map_or(0, Hindrance::number));
    packet.write_i32(space.lease.tenant);
    packet.write_string(tenant)?;
    packet.write_i32(i32::try_from(left).unwrap_or(i32::MIN));
    packet.write_i32(space.price);
    Packet::seal(packet)
}

fn number(header: Header, number: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(header);
    packet.write_i32(number);
    Packet::seal(packet)
}

/// Somebody rents the space they asked for, for so many seconds.
///
/// # Errors
///
/// None that can happen: the packet is of one number.
pub fn is_let(seconds: i32) -> Result<Packet, WriteError> {
    number(LET, seconds)
}

/// Somebody does not get the space they asked for.
///
/// # Errors
///
/// None that can happen: the packet is of one number.
pub fn not_let(why: Hindrance) -> Result<Packet, WriteError> {
    number(NOT_LET, why.number())
}
