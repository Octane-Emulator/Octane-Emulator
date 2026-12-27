//! What clients are told about furniture that wired moves.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::moves::Slide;
use crate::floor::{Position, height};

const MOVEMENTS: Header = Header::new(3999);

/// Furniture slides somewhere. People and what hangs on the walls have other numbers.
const FURNITURE: i32 = 1;

/// Furniture slides by itself, and not along with something else.
const BY_ITSELF: i32 = 0;

/// Furniture slides somewhere.
///
/// # Errors
///
/// [`WriteError`] when there is more of it than a packet holds.
pub(super) fn movements(slides: &[Slide]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(MOVEMENTS, 4 + slides.len() * 56);
    packet.write_i32(i32::try_from(slides.len()).unwrap_or(i32::MAX));
    for slide in slides {
        let (Position { x, y }, from) = slide.from;
        let (to, z) = slide.to;
        packet.write_i32(FURNITURE);
        for coordinate in [x, y, to.x, to.y] {
            packet.write_i32(coordinate.into());
        }
        packet.write_string(&height::text(from))?;
        packet.write_string(&height::text(z))?;
        packet.write_i32(slide.id.get());
        packet.write_i32(slide.rotation.rotation().into());
        packet.write_i32(slide.pace.into());
        // It has not been on its way for any time yet.
        packet.write_i32(0);
        packet.write_i32(BY_ITSELF);
        packet.write_i32(0);
    }
    Packet::seal(packet)
}
