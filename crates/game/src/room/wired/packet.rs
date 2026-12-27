//! What clients are told about furniture that wired moves, and whoever goes along with it.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::moves::Slide;
use super::news::Ride;
use crate::floor::{Position, height};

const MOVEMENTS: Header = Header::new(3999);

/// Somebody goes somewhere.
const SOMEBODY: i32 = 0;

/// Furniture slides somewhere. What hangs on the walls has another number.
const FURNITURE: i32 = 1;

/// Somebody goes on walking while they are taken along.
const WALKING: i32 = 0;

/// Somebody is taken along the way they are.
const SLIDING: i32 = 1;

/// Furniture slides by itself, and not along with something else.
const BY_ITSELF: i32 = 0;

/// Furniture slides somewhere, and people go along with it.
///
/// # Errors
///
/// [`WriteError`] when there is more of it than a packet holds.
pub(super) fn movements(slides: &[Slide], rides: &[Ride]) -> Result<Packet, WriteError> {
    let count = slides.len() + rides.len();
    let mut packet = PacketWriter::with_capacity(MOVEMENTS, 4 + count * 56);
    packet.write_i32(i32::try_from(count).unwrap_or(i32::MAX));
    for slide in slides {
        packet.write_i32(FURNITURE);
        write_way(&mut packet, slide.from, slide.to)?;
        packet.write_i32(slide.id.get());
        packet.write_i32(slide.rotation.rotation().into());
        packet.write_i32(slide.pace.into());
        // It has not been on its way for any time yet.
        packet.write_i32(0);
        packet.write_i32(BY_ITSELF);
        packet.write_i32(0);
    }
    for ride in rides {
        packet.write_i32(SOMEBODY);
        write_way(&mut packet, ride.from, ride.to)?;
        packet.write_i32(ride.unit);
        packet.write_i32(if ride.walks { WALKING } else { SLIDING });
        packet.write_i32(ride.body.rotation().into());
        packet.write_i32(ride.head.rotation().into());
        packet.write_i32(ride.pace.into());
    }
    Packet::seal(packet)
}

fn write_way(
    packet: &mut PacketWriter,
    (from, from_z): (Position, f64),
    (to, to_z): (Position, f64),
) -> Result<(), WriteError> {
    for coordinate in [from.x, from.y, to.x, to.y] {
        packet.write_i32(coordinate.into());
    }
    packet.write_string(&height::text(from_z))?;
    packet.write_string(&height::text(to_z))
}
