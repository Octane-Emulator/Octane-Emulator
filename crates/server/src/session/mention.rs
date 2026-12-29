//! What clients ask of who has named them.

use polaris_protocol::{Header, PacketReader, ReadError};

const LIST: Header = Header::new(4803);
const READ: Header = Header::new(4804);
const DROP: Header = Header::new(4805);
const FURTHER: Header = Header::new(4806);

/// Something about who has named somebody.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MentionRequest {
    /// Somebody wants to see who has named them, last.
    List,
    /// The same, before this one.
    Further(i32),
    /// They have read this one, or all of them.
    Read(Option<i32>),
    /// They want this one gone.
    Drop(i32),
    /// Something that means nothing.
    Nothing,
}

impl MentionRequest {
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            LIST => Self::List,
            FURTHER => match body.read_i32()? {
                before if before > 0 => Self::Further(before),
                _ => Self::Nothing,
            },
            READ => match (body.read_i32()?, body.read_i32()?) {
                (0, _) => Self::Read(None),
                (1, which) if which > 0 => Self::Read(Some(which)),
                _ => Self::Nothing,
            },
            DROP => match body.read_i32()? {
                which if which > 0 => Self::Drop(which),
                _ => Self::Nothing,
            },
            _ => return Ok(None),
        }))
    }
}
