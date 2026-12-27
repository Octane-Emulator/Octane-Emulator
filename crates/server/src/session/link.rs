//! What a client may ask about a Link.

use polaris_game::{ItemId, LinkWish};
use polaris_protocol::{Header, PacketReader, ReadError};

const CONNECT: Header = Header::new(385);
const FOUND: Header = Header::new(2192);
const DISSOLVE: Header = Header::new(2731);
const RENAME: Header = Header::new(2794);
const SHOW: Header = Header::new(3208);
const LIST: Header = Header::new(9494);

/// What counts as the same thing for how soon a client may ask it again: everything it wants with a Link but to see how
/// it is set.
pub(super) const fn counted_as(header: Header) -> Header {
    match header {
        CONNECT | FOUND | DISSOLVE | RENAME | LIST => CONNECT,
        _ => header,
    }
}

/// How many thousandths of a second it is to wait before it does.
pub(super) const PAUSE: u64 = 200;

/// Whether that holds for a request.
pub(super) const fn has_pause(header: Header) -> bool {
    matches!(header, CONNECT | FOUND | DISSOLVE | RENAME | LIST)
}

/// Reads what somebody wants with a Link, and with which. `None` is something else.
pub(super) fn read(
    header: Header,
    body: &mut PacketReader<'_>,
) -> Result<Option<(ItemId, LinkWish)>, ReadError> {
    if header != SHOW && !has_pause(header) {
        return Ok(None);
    }
    let link = ItemId::new(body.read_i32()?);
    let mut text = || body.read_string().map(std::borrow::Cow::into_owned);
    let wish = match header {
        CONNECT => {
            let network = text()?;
            LinkWish::Connect(network, body.read_bool()?)
        }
        FOUND => LinkWish::Found(text()?),
        RENAME => LinkWish::Rename(text()?, text()?),
        DISSOLVE => LinkWish::Dissolve(text()?),
        LIST => LinkWish::List(text()?),
        _ => LinkWish::Show,
    };
    Ok(Some((link, wish)))
}
