//! What clients are told of the variables in a room.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::Listed;

const DIGEST: Header = Header::new(1646);
const CHANGED: Header = Header::new(2498);

fn length(length: usize) -> i32 {
    i32::try_from(length).unwrap_or(i32::MAX)
}

/// The number that goes with the whole list of a room.
///
/// # Errors
///
/// Never, in practice: it is one number.
pub(crate) fn variables_digest(digest: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(DIGEST);
    packet.write_i32(digest);
    Packet::seal(packet)
}

/// Which variables are gone from a client's list, and which are new or not what they were. There may be more
/// to come, unless this is the last. The first number is for the list as it is then.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send at once.
pub(crate) fn variables_changed(
    digest: i32,
    is_last: bool,
    gone: &[&str],
    changed: &[Listed<'_>],
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CHANGED);
    packet.write_i32(digest);
    packet.write_bool(is_last);
    packet.write_i32(length(gone.len()));
    for name in gone {
        packet.write_string(name)?;
    }
    packet.write_i32(length(changed.len()));
    for listed in changed {
        packet.write_i32(listed.digest());
        listed.write(&mut packet)?;
    }
    Packet::seal(packet)
}
