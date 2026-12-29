//! What clients are told about furniture that wired moves, whoever goes along with it, and what wired hears.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::environment::Environment;
use super::moves::Slide;
use super::news::Ride;
use crate::floor::{Direction, Position, height};
use crate::furniture::ItemId;
use crate::furniture::wired::Bend;

const ENVIRONMENT: Header = Header::new(347);
const MOVEMENTS: Header = Header::new(3999);
const ROLLED: Header = Header::new(3207);
const BENT: Header = Header::new(5110);
const NOTICE: Header = Header::new(1992);
const OPEN_LINK: Header = Header::new(9493);
const OPEN: Header = Header::new(2023);

/// How many pieces or people a packet can say of that they do not go the usual way.
pub(super) const MOST_BENT: usize = 1_000;

/// Somebody goes somewhere.
const SOMEBODY: i32 = 0;

/// Furniture slides somewhere. What hangs on the walls has another number.
const FURNITURE: i32 = 1;

/// Somebody turns.
const TURNED: i32 = 3;

/// Somebody goes on walking while they are taken along.
const WALKING: i32 = 0;

/// Somebody is taken along the way they are.
const SLIDING: i32 = 1;

/// Furniture slides by itself, and not along with something else.
const BY_ITSELF: i32 = 0;

/// It keeps up with somebody.
const WITH_SOMEBODY: i32 = 1;

/// One of the things clients see move.
#[derive(Debug, Clone, Copy)]
pub(super) enum Motion {
    /// Furniture slides somewhere.
    Slides(Slide),
    /// Somebody goes along with it, or by themselves.
    Goes(Ride),
    /// Somebody turns where they are, by their number in the room.
    Turns(i32, Direction),
}

/// Somebody's client opens a window of its own.
///
/// # Errors
///
/// [`WriteError`] when what says which is too long to send.
pub(super) fn open(link: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(OPEN, link.len() + 2);
    packet.write_string(link)?;
    Packet::seal(packet)
}

/// Whoever comes in is told that messages repeat what people say here. The texts are the client's.
///
/// # Errors
///
/// None that can happen: the packet is of a few dozen bytes.
pub(super) fn repeats_words() -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(NOTICE, 128);
    packet.write_string("wired.error")?;
    let texts = [
        ("image", "${image.library.url}album1584/WIRD1.png"),
        ("message", "${room.error.wired.trigger_text_capture}"),
    ];
    packet.write_i32(i32::try_from(texts.len()).unwrap_or(i32::MAX));
    for (name, text) in texts {
        packet.write_string(name)?;
        packet.write_string(text)?;
    }
    Packet::seal(packet)
}

/// Somebody's client opens the window for a Link of theirs.
///
/// # Errors
///
/// Never, in practice: it is one number.
pub(super) fn open_link(link: ItemId) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(OPEN_LINK, 4);
    packet.write_i32(link.get());
    Packet::seal(packet)
}

/// Somebody has touched a Link that belongs to somebody else. The text is the client's.
///
/// # Errors
///
/// None that can happen: the packet is of a few dozen bytes.
pub(super) fn not_their_link() -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(NOTICE, 80);
    packet.write_string("wired.error")?;
    packet.write_i32(1);
    packet.write_string("message")?;
    packet.write_string("${wiredfurni.error.link.not_owner}")?;
    Packet::seal(packet)
}

/// Things move, in this order.
///
/// # Errors
///
/// [`WriteError`] when there is more of it than a packet holds.
pub(super) fn motions(motions: &[Motion]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(MOVEMENTS, 4 + motions.len() * 56);
    packet.write_i32(i32::try_from(motions.len()).unwrap_or(i32::MAX));
    for motion in motions {
        match motion {
            Motion::Slides(slide) => {
                packet.write_i32(FURNITURE);
                write_way(&mut packet, slide.from, slide.to)?;
                packet.write_i32(slide.id.get());
                packet.write_i32(slide.rotation.rotation().into());
                packet.write_i32(slide.pace.into());
                packet.write_i32(slide.elapsed.into());
                packet.write_i32(slide.with.map_or(BY_ITSELF, |_| WITH_SOMEBODY));
                packet.write_i32(slide.with.unwrap_or(0));
            }
            Motion::Goes(ride) => {
                packet.write_i32(SOMEBODY);
                write_way(&mut packet, ride.from, ride.to)?;
                packet.write_i32(ride.unit);
                packet.write_i32(if ride.walks { WALKING } else { SLIDING });
                packet.write_i32(ride.body.rotation().into());
                packet.write_i32(ride.head.rotation().into());
                packet.write_i32(ride.pace.into());
            }
            Motion::Turns(unit, way) => {
                // Head and body turn together.
                let way = i32::from(way.rotation());
                for number in [TURNED, *unit, way, way] {
                    packet.write_i32(number);
                }
            }
        }
    }
    Packet::seal(packet)
}

/// First all furniture that slides, then whoever goes along with it or by themselves, and then those who turn
/// where they are.
///
/// # Errors
///
/// [`WriteError`] when there is more of it than a packet holds.
pub(super) fn movements(
    slides: &[Slide],
    rides: &[Ride],
    turns: &[(i32, Direction)],
) -> Result<Packet, WriteError> {
    let slides = slides.iter().copied().map(Motion::Slides);
    let rides = rides.iter().copied().map(Motion::Goes);
    let turns = turns.iter().map(|&(unit, way)| Motion::Turns(unit, way));
    let all: Vec<Motion> = slides.chain(rides).chain(turns).collect();
    motions(&all)
}

/// One piece slides by itself, told the way furniture on a roller is.
///
/// # Errors
///
/// None that can come of a few numbers.
pub(super) fn rolled(slide: &Slide) -> Result<Packet, WriteError> {
    crate::room::packet::rolled(slide.id, slide.from, slide.to, None)
}

/// Somebody turns, wherever they are.
///
/// # Errors
///
/// None that can come of a few numbers.
pub(super) fn turned(unit: i32, way: Direction) -> Result<Packet, WriteError> {
    movements(&[], &[], &[(unit, way)])
}

/// Furniture or people are about to move otherwise than usual.
///
/// # Errors
///
/// [`WriteError`] when there are more of them than a packet holds. There is room for [`MOST_BENT`].
pub(super) fn bent(ids: &[i32], bend: Bend, is_furniture: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(BENT, (ids.len() + 5) * 4);
    packet.write_i32(i32::try_from(ids.len()).unwrap_or(i32::MAX));
    for &id in ids {
        packet.write_i32(id);
    }
    packet.write_i32(bend.shape.number());
    packet.write_i32(bend.amount.into());
    packet.write_i32(bend.beyond.into());
    packet.write_i32((!is_furniture).into());
    Packet::seal(packet)
}

/// A piece slides somewhere the way it would from a roller, though there is none.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes.
pub(super) fn slid(slide: &Slide) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(ROLLED, 48);
    let ((from, from_z), (to, to_z)) = (slide.from, slide.to);
    for coordinate in [from.x, from.y, to.x, to.y] {
        packet.write_i32(coordinate.into());
    }
    packet.write_i32(1);
    packet.write_i32(slide.id.get());
    packet.write_string(&height::text(from_z))?;
    packet.write_string(&height::text(to_z))?;
    packet.write_i32(-1);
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

/// What clients have to know of the wired of a room.
///
/// # Errors
///
/// [`WriteError`] when an achievement has a name that is too long to send.
pub(super) fn environment(environment: &Environment) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(ENVIRONMENT, 64);
    packet.write_bool(environment.hears_clicks_on_people);
    for names in [&environment.achievements, &environment.inputs] {
        packet.write_i32(i32::try_from(names.len()).unwrap_or(i32::MAX));
        for name in names {
            packet.write_string(name)?;
        }
    }
    packet.write_bool(environment.has_windows);
    packet.write_bool(environment.has_menus);
    Packet::seal(packet)
}

#[cfg(test)]
mod tests {
    use super::{Slide, rolled};
    use crate::{Direction, ItemId, Position};

    #[test]
    fn a_piece_that_slides_alone_is_told_as_the_emulator_tells_it() {
        let slide = Slide {
            id: ItemId::new(77),
            from: (Position::new(1, 2), 0.5),
            to: (Position::new(3, 4), 1.25),
            rotation: Direction::North,
            pace: 500,
            elapsed: 0,
            with: None,
        };
        // Written by the emulator's own class.
        let right = b"\x00\x00\x00\x29\x0c\x87\0\0\0\x01\0\0\0\x02\0\0\0\x03\0\0\0\x04\
            \0\0\0\x01\0\0\0\x4d\0\x030.5\0\x041.25\xff\xff\xff\xff";
        assert!(rolled(&slide).is_ok_and(|packet| packet.frame() == right));
    }
}
