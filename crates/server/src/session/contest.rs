//! What a client asks about competitions between rooms.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::contest::Question;

const VOTE: Header = Header::new(143);
const GO_TO: Header = Header::new(172);
const LIST: Header = Header::new(433);
const GO_TO_ANY: Header = Header::new(865);
const LOOK: Header = Header::new(1334);
const GO_TO_OWN: Header = Header::new(1450);
const IS_IN: Header = Header::new(2077);
const ENTER: Header = Header::new(2595);

/// How long a client has to wait before it asks the same again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        LIST | ENTER => Some(Duration::from_millis(500)),
        VOTE | GO_TO | GO_TO_ANY | LOOK | GO_TO_OWN | IS_IN => Some(Duration::from_secs(1)),
        _ => None,
    }
}

/// Reads a question. `None` is something else.
pub(super) fn read(
    header: Header,
    body: &mut PacketReader<'_>,
) -> Result<Option<Question>, ReadError> {
    Ok(Some(match header {
        LIST => Question::List {
            contest: body.read_i32()?,
            page: body.read_i32()?,
        },
        GO_TO => Question::GoTo(body.read_string()?.into_owned(), body.read_i32()?),
        GO_TO_OWN => Question::GoToOwn,
        GO_TO_ANY => Question::GoToAny(body.read_string()?.into_owned()),
        IS_IN => Question::IsIn(body.read_string()?.into_owned()),
        LOOK => Question::Look,
        ENTER => Question::Enter(body.read_string()?.into_owned(), body.read_i32()?),
        VOTE => Question::Vote(body.read_string()?.into_owned()),
        _ => return Ok(None),
    }))
}
