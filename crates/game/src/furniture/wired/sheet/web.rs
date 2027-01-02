//! The form of the box that lets programs at the variables of a room, and what is told of a new key.
//!
//! Neither packet may ever be written down anywhere: there are keys in them.

use octane_protocol::{Header, Packet, PacketWriter, WriteError};

use super::Sheet;
use crate::furniture::ItemId;
use crate::furniture::wired::web::{WebKey, WebKeys};

pub(super) const NEW_KEY: Header = Header::new(59);

impl Sheet {
    /// `is_theirs` is whether whoever is shown it has the box.
    pub(super) fn of_web_keys(keys: &WebKeys, is_theirs: bool) -> Self {
        Self::written(&keys.on_a_form(is_theirs)).and(&[keys.clears.into()])
    }
}

/// Tells whoever has a box its new key.
///
/// # Errors
///
/// None that can happen: a key is short.
pub(crate) fn new_key(
    id: ItemId,
    is_for_reading: bool,
    key: &WebKey,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(NEW_KEY);
    packet.write_i32(id.shown());
    packet.write_bool(is_for_reading);
    packet.write_string(key.text())?;
    Packet::seal(packet)
}
