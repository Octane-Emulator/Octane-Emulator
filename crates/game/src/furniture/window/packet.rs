//! What clients are told of windows.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Body, Flaw, Window};
use crate::furniture::ItemId;

const SHOWN: Header = Header::new(1271);
const CLOSED: Header = Header::new(1873);
const OPEN_FORM: Header = Header::new(2991);
const ANSWERED: Header = Header::new(3271);
const KEPT: Header = Header::new(3596);
const FORM: Header = Header::new(9486);

fn number(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}

/// The window of a piece, for whoever sets it if `is_form` is so, and otherwise for somebody to do something in it.
///
/// # Errors
///
/// [`WriteError`] when something in it is too long to send.
pub(crate) fn shown(id: ItemId, window: &Window, is_form: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(if is_form { FORM } else { SHOWN });
    packet.write_i32(id.shown());
    packet.write_i16(window.kind().number());
    packet.write_string(&window.group)?;
    packet.write_string(&window.title)?;
    match &window.body {
        Body::Dialog(dialog) => {
            packet.write_string(&dialog.text)?;
            packet.write_string(&dialog.first)?;
            if dialog.kind == super::WindowKind::Warning {
                packet.write_bool(dialog.second.is_some());
            }
            if let Some(second) = &dialog.second {
                packet.write_string(second)?;
            }
        }
        Body::Keyboard(keyboard) => {
            packet.write_i32(number(keyboard.keys.len()));
            for &key in &keyboard.keys {
                packet.write_i32(key);
            }
            packet.write_bool(keyboard.steers);
            packet.write_bool(keyboard.repeats);
        }
        Body::Question(question) => {
            packet.write_string(&question.name)?;
            packet.write_i32(number(question.options.len()));
            for option in &question.options {
                packet.write_string(&option.id)?;
                packet.write_string(&option.text)?;
            }
        }
    }
    Packet::seal(packet)
}

/// A window goes away.
///
/// # Errors
///
/// Never, in practice: it is one number.
pub(crate) fn closed(id: ItemId) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(CLOSED, 4);
    packet.write_i32(id.shown());
    Packet::seal(packet)
}

/// Whoever may set a window opens the form for it.
///
/// # Errors
///
/// Never, in practice: it is one number.
pub(crate) fn open_form(id: ItemId) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(OPEN_FORM, 4);
    packet.write_i32(id.shown());
    Packet::seal(packet)
}

/// A window has been set, or why it has not.
///
/// # Errors
///
/// Never, in practice: it is two numbers.
pub(crate) fn kept(id: ItemId, flaw: Option<Flaw>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(KEPT, 8);
    packet.write_i32(id.shown());
    packet.write_i32(flaw.map_or(0, Flaw::number));
    Packet::seal(packet)
}

/// Whether something counts that somebody has done in a window, as they have said it: with a number of theirs, its name and
/// something that goes with it.
///
/// # Errors
///
/// [`WriteError`] when what they have said is too long to send, which it is not, as it has come from them.
pub(crate) fn answered(
    id: ItemId,
    (request, name, value): (i32, &str, &str),
    counts: bool,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(ANSWERED, 16 + name.len() + value.len());
    packet.write_i32(id.shown());
    packet.write_i32(request);
    packet.write_string(name)?;
    packet.write_i32((!counts).into());
    packet.write_string(value)?;
    Packet::seal(packet)
}
