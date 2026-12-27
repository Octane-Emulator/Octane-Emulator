//! What somebody is told who has bought a room.

use polaris_protocol::{Packet, WriteError};

use crate::shop::notice::notice;

/// Somebody has a room out of the shop: which, what it is called and whose it is.
///
/// # Errors
///
/// [`WriteError`] when it is called more than fits in a packet.
pub fn bought(page: i32, room: i32, name: &str, owner: &str) -> Result<Packet, WriteError> {
    let picture = format!("${{image.library.url}}/notifications/room_bundle_{page}.png");
    notice(
        "purchasing.room",
        &[
            ("image", &picture),
            ("OWNER", owner),
            ("ROOMNAME", name),
            ("ROOMID", &room.to_string()),
        ],
    )
}
