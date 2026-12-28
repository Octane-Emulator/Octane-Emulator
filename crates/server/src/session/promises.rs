//! What a client asks about what somebody promises to achieve.

use std::time::Duration;

use polaris_game::{ItemId, PromiseWish};
use polaris_protocol::{Header, PacketReader, ReadError};

const SEE: Header = Header::new(359);
const TAKE_BACK: Header = Header::new(3144);

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        SEE => Some(Duration::from_millis(500)),
        TAKE_BACK => Some(Duration::from_secs(1)),
        _ => None,
    }
}

/// Reads what somebody wants with the promise on a statue. `None` is a request for something else.
///
/// # Errors
///
/// Returns [`ReadError`] if the body ends too early.
pub(super) fn read(
    header: Header,
    body: &mut PacketReader<'_>,
) -> Result<Option<(ItemId, PromiseWish)>, ReadError> {
    if !matches!(header, SEE | TAKE_BACK) {
        return Ok(None);
    }
    let item = ItemId::new(body.read_i32()?);
    let wish = if header == SEE {
        PromiseWish::See(body.read_i32()?)
    } else {
        PromiseWish::TakeBack
    };
    Ok(Some((item, wish)))
}
