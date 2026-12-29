//! What there is to choose from on the form of a trigger that waits for something in a window.

use polaris_protocol::{PacketWriter, WriteError};

use super::length;
use crate::furniture::Arrangement;
use crate::furniture::wired::window::{Answers, offered};

/// The number of the part of a form that lists what can be done in the windows of the room.
const INPUTS: i32 = 10;

/// Everything that can be done in the windows of the room, and then what the trigger waits for and cannot be done any more.
pub(super) fn inputs(
    packet: &mut PacketWriter,
    answers: &Answers,
    arrangement: &Arrangement,
) -> Result<(), WriteError> {
    let mut all = offered(arrangement);
    for input in &answers.inputs {
        if !all.contains(input) {
            all.push(input.clone());
        }
    }
    packet.write_i32(1);
    packet.write_i32(INPUTS);
    packet.write_i32(length(all.len()));
    for input in &all {
        packet.write_string(input)?;
    }
    Ok(())
}
