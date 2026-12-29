//! What clients are told about furniture that wired moves, whoever goes along with it, and what wired hears.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::environment::Environment;
use super::menu::Row;
use super::moves::Slide;
use super::news::Ride;
use crate::floor::{Direction, Position, height};
use crate::furniture::ItemId;
use crate::furniture::wired::{Bend, Label};

const ENVIRONMENT: Header = Header::new(347);
const LABELS_CHANGED: Header = Header::new(796);
const LABELS: Header = Header::new(2237);
const MOVEMENTS: Header = Header::new(3999);
const ROLLED: Header = Header::new(3207);
const BENT: Header = Header::new(5110);
const NOTICE: Header = Header::new(1992);
const OPEN_LINK: Header = Header::new(9493);
const HUSHED: Header = Header::new(826);
const ALERT_OF_OLD: Header = Header::new(2035);
const CLICKS: Header = Header::new(2288);
const FURNITURE_MENU: Header = Header::new(3571);
const ALERT: Header = Header::new(3801);
const MENU: Header = Header::new(9460);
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
    packet.write_i32(link.shown());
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

/// What a label is among what clients can be told of here. There is nothing else.
const LABEL: i32 = 0;

fn write_labels(packet: &mut PacketWriter, labels: &[(ItemId, &Label)]) -> Result<(), WriteError> {
    packet.write_i32(i32::try_from(labels.len()).unwrap_or(i32::MAX));
    for (id, label) in labels {
        packet.write_i32(LABEL);
        packet.write_i32(id.shown());
        packet.write_string(&label.text)?;
        packet.write_i32(label.colour);
        packet.write_i32(label.readers());
        packet.write_bool(label.stays_open);
    }
    Ok(())
}

/// All labels of a room that somebody may read.
///
/// # Errors
///
/// [`WriteError`] when there is too much on them for one packet.
pub(super) fn labels(labels: &[(ItemId, &Label)]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(LABELS, 4 + 32 * labels.len());
    write_labels(&mut packet, labels)?;
    Packet::seal(packet)
}

/// Some are there now or read otherwise, and some are gone.
///
/// # Errors
///
/// [`WriteError`] when there is too much on them for one packet.
pub(super) fn labels_changed(
    changed: &[(ItemId, &Label)],
    gone: &[ItemId],
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(LABELS_CHANGED, 40);
    write_labels(&mut packet, changed)?;
    packet.write_i32(i32::try_from(gone.len()).unwrap_or(i32::MAX));
    for id in gone {
        packet.write_i32(id.shown());
    }
    Packet::seal(packet)
}

/// Some words of what somebody has typed for wired are left out, as nobody may read them here. The texts are the client's.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub(super) fn words_left_out() -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(NOTICE, 64);
    packet.write_string("content_moderation.message_blocked")?;
    packet.write_i32(1);
    packet.write_string("context")?;
    packet.write_string("WIRED_CHAT")?;
    Packet::seal(packet)
}

/// Somebody reads something in a window of its own, which looks one way or as it did in the past.
///
/// # Errors
///
/// [`WriteError`] when the text is too long to send.
pub(super) fn alert(text: &str, is_old: bool) -> Result<Packet, WriteError> {
    let header = if is_old { ALERT_OF_OLD } else { ALERT };
    let mut packet = PacketWriter::with_capacity(header, text.len() + 6);
    if is_old {
        // There could be several.
        packet.write_i32(1);
    }
    packet.write_string(text)?;
    Packet::seal(packet)
}

/// Somebody may say nothing for so many seconds.
///
/// # Errors
///
/// None that can happen: it is one number.
pub(super) fn hushed(seconds: i64) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(HUSHED, 4);
    packet.write_i32(i32::try_from(seconds).unwrap_or(i32::MAX));
    Packet::seal(packet)
}

/// What becomes of the clicks of somebody: of those on people, and of those on furniture.
///
/// # Errors
///
/// None that can happen: it is two numbers.
pub(super) fn clicks(numbers: [i32; 2]) -> Result<Packet, WriteError> {
    crate::room::packet::numbers(CLICKS, &numbers)
}

/// What is in the menu about whoever goes by a number, and whether the client may open its own.
///
/// # Errors
///
/// [`WriteError`] when there is more in it than a packet holds.
pub(super) fn menu(unit: i32, opens: bool, rows: &[Row]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(MENU, 9 + rows.len() * 32);
    packet.write_i32(unit);
    packet.write_bool(opens);
    write_rows(&mut packet, rows)?;
    Packet::seal(packet)
}

/// What is in the menu about some furniture, by the number the client has for it.
///
/// # Errors
///
/// [`WriteError`] when there is more in it than a packet holds.
pub(super) fn furniture_menu(number: i32, rows: &[Row]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(FURNITURE_MENU, 8 + rows.len() * 32);
    packet.write_i32(number);
    write_rows(&mut packet, rows)?;
    Packet::seal(packet)
}

fn write_rows(packet: &mut PacketWriter, rows: &[Row]) -> Result<(), WriteError> {
    packet.write_i32(i32::try_from(rows.len()).unwrap_or(i32::MAX));
    for row in rows {
        packet.write_i32(row.id.shown());
        packet.write_string(&row.text)?;
        packet.write_bool(row.works);
    }
    Ok(())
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
                packet.write_i32(slide.id.shown());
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
    packet.write_i32(slide.id.shown());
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

#[cfg(test)]
mod told {
    use super::{
        Environment, Row, alert, clicks, environment, furniture_menu, hushed, menu, open,
        words_left_out,
    };
    use crate::furniture::ItemId;
    use crate::room::packet::{Balloon, line_in, wired_fails, wired_overdoes};
    use crate::room::profile::NameStyle;
    use crate::room::wired::chests::TOO_MANY_ASKED;
    use crate::room::{Emotion, Line, Voice};
    use polaris_protocol::Packet;

    /// What the emulator's own classes send, each line with what it is about and the bytes after the length.
    const TOLD: &str = include_str!("../../../tests/golden/wired_told.txt");

    /// The first so many rows of the menus in the file.
    fn rows(count: i32) -> Vec<Row> {
        let row = |id, text: &str, works| Row {
            id: ItemId::new(id),
            text: text.to_owned(),
            works,
        };
        let rows = [row(153, "Saluta", true), row(155, "è là", false)];
        let count = usize::try_from(count).unwrap_or_default();
        rows.into_iter().take(count).collect()
    }

    /// Somebody says "ciao" in a bubble with a mark of some colour.
    fn marked(unit: i32, colour: i32) -> Option<Packet> {
        let line = Line {
            voice: Voice::Talk,
            text: "ciao".to_owned(),
            emotion: Emotion::None,
            bubble: 34,
            colour: String::new(),
            stirs: None,
        };
        let style = NameStyle {
            icon: "crown".to_owned(),
            order: "icon-name-prefix".to_owned(),
            ..NameStyle::default()
        };
        let balloon = Balloon {
            mark: u8::try_from(colour).ok(),
            ..Balloon::default()
        };
        line_in(&line, unit, &style, balloon).ok()
    }

    fn told(what: &str, rest: &str) -> Option<Packet> {
        let numbers = rest.split(' ').filter_map(|part| part.parse().ok());
        let numbers: Vec<i32> = numbers.collect();
        match (what, numbers.as_slice()) {
            ("surroundings", &[clicks, menu]) => environment(&Environment {
                hears_clicks_on_people: clicks == 1,
                has_menus: menu == 1,
                ..Environment::default()
            }),
            ("windows" | "waits", _) => {
                let inputs = rest.split(';').filter(|input| !input.is_empty());
                environment(&Environment {
                    inputs: inputs.map(str::to_owned).collect(),
                    has_windows: true,
                    ..Environment::default()
                })
            }
            ("fails", _) if rest == TOO_MANY_ASKED => wired_overdoes(rest),
            ("fails", _) => wired_fails(rest),
            ("filtered", _) => words_left_out(),
            ("hushed", &[seconds]) => hushed(i64::from(seconds)),
            ("clicks", &[people, furniture]) => clicks([people, furniture]),
            ("follow", _) => open(rest),
            ("alert" | "old", _) => alert(rest, what == "old"),
            ("menu", &[unit, opens, count]) => menu(unit, opens == 1, &rows(count)),
            ("furniture", &[item, count]) => furniture_menu(item, &rows(count)),
            ("line", &[unit, colour]) => return marked(unit, colour),
            _ => return None,
        }
        .ok()
    }

    /// The bytes of a line of the file.
    fn bytes(written: &str) -> Vec<u8> {
        let (pairs, _) = written.as_bytes().as_chunks::<2>();
        let pairs = pairs
            .iter()
            .filter_map(|pair| std::str::from_utf8(pair).ok());
        let bytes = pairs.filter_map(|pair| u8::from_str_radix(pair, 16).ok());
        bytes.collect()
    }

    #[test]
    fn what_boxes_tell_clients_is_what_the_emulator_sends() {
        let lines = TOLD.lines().filter(|line| !line.starts_with('#'));
        let mut count = 0;
        for line in lines {
            let (about, theirs) = line.split_once('\t').unwrap_or_default();
            let (what, rest) = about.split_once(' ').unwrap_or((about, ""));
            let ours =
                told(what, rest).map(|packet| packet.frame().iter().skip(4).copied().collect());
            assert_eq!(ours, Some(bytes(theirs)), "{about}");
            count += 1;
        }
        assert_eq!(count, 36);
    }
}
