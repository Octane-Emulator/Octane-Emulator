//! What clients are told of the tasks of the day.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Effort, Shown};
use crate::furniture::Catalogue;

const BONUS: Header = Header::new(670);
const LIST: Header = Header::new(2900);
const MOVED: Header = Header::new(9450);

/// All there are for somebody.
///
/// # Errors
///
/// [`WriteError`] when it is more than fits in a packet.
pub fn list(tasks: &[Shown<'_>], catalogue: &Catalogue) -> Result<Packet, WriteError> {
    write_all(LIST, tasks, catalogue)
}

/// Somebody can take the reward for the one that all others lead up to, which their client makes something of.
///
/// # Errors
///
/// [`WriteError`] when a name of it is too long to send.
pub fn bonus(task: Shown<'_>, catalogue: &Catalogue) -> Result<Packet, WriteError> {
    write_all(BONUS, &[task], catalogue)
}

fn write_all(
    header: Header,
    tasks: &[Shown<'_>],
    catalogue: &Catalogue,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(header, 4 + tasks.len() * 128);
    packet.write_i32(i32::try_from(tasks.len()).unwrap_or(i32::MAX));
    for &task in tasks {
        write(&mut packet, task, catalogue)?;
    }
    Packet::seal(packet)
}

/// Somebody is further with one, or has taken the reward for it. It is of today if there is any time left.
///
/// # Errors
///
/// [`WriteError`], which does not happen: it is short.
pub fn moved(number: i32, effort: Effort, left: Option<i64>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(MOVED, 17);
    write_number(&mut packet, number.into());
    packet.write_i32(effort.repeats);
    packet.write_u8(effort.status.get());
    packet.write_i32(whole(left.unwrap_or(super::NO_TIME)));
    Packet::seal(packet)
}

/// Clients read a number twice as long as any there is.
fn write_number(packet: &mut PacketWriter, number: i64) {
    packet.write_i32(0);
    packet.write_i32(whole(number));
}

fn whole(number: i64) -> i32 {
    i32::try_from(number).unwrap_or(i32::MAX)
}

fn write(
    packet: &mut PacketWriter,
    shown: Shown<'_>,
    catalogue: &Catalogue,
) -> Result<(), WriteError> {
    let task = shown.task;
    write_number(packet, shown.number);
    packet.write_string(&task.code)?;
    packet.write_string(task.goal.action())?;
    packet.write_bool(task.is_bonus);
    packet.write_string(&task.image)?;
    packet.write_string(&task.page)?;
    packet.write_i32(task.needed);
    packet.write_i32(shown.effort.repeats.min(task.needed));
    packet.write_u8(shown.effort.status.get());
    packet.write_i32(whole(shown.left));
    // There could be more than one thing for it.
    packet.write_i32(1);
    let drawn = task.reward.drawn(catalogue);
    packet.write_i16(drawn.product);
    packet.write_string(&drawn.which)?;
    packet.write_string(&drawn.extra)?;
    packet.write_i32(task.reward.amount);
    Ok(())
}
