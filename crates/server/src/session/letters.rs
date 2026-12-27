//! What a client may ask about what friends write to each other.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

const INVITE: Header = Header::new(1276);
const WRITE: Header = Header::new(3567);
const READ_ALL_WITH: Header = Header::new(4085);
const TYPE: Header = Header::new(4087);
const CONVERSATIONS: Header = Header::new(4900);
const PAGE: Header = Header::new(4901);
const SEND: Header = Header::new(4902);
const READ: Header = Header::new(4903);
const HAND_OVER: Header = Header::new(9416);

/// How many friends can be invited at once.
const MOST_INVITED: i32 = 100;

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        TYPE | PAGE => Some(Duration::from_millis(250)),
        INVITE | READ_ALL_WITH => Some(Duration::from_millis(500)),
        CONVERSATIONS => Some(Duration::from_secs(1)),
        _ => None,
    }
}

/// Something a client asks about what friends write to each other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LetterRequest {
    /// Somebody writes a line to a friend.
    Write {
        /// To whom, or -1 for all the staff.
        to: i32,
        /// What.
        text: String,
    },
    /// Somebody wants to have what was kept for them.
    HandOver,
    /// Somebody wants friends to come to where they are.
    Invite {
        /// Whom.
        friends: Vec<i32>,
        /// What it says.
        text: String,
    },
    /// Somebody is writing, or no longer is.
    Type {
        /// To whom.
        to: i32,
        /// Whether they are.
        does: bool,
    },
    /// Somebody has read all of what this friend and they have written to each other.
    ReadAllWith(i32),
    /// Somebody has read a conversation up to here.
    Read {
        /// Which.
        conversation: i32,
        /// Up to what.
        letter: i32,
    },
    /// Somebody wants to know in which conversations they are.
    Conversations,
    /// Somebody wants to read some of a conversation.
    Page {
        /// Which.
        conversation: i32,
        /// Only what was written before this, or 0 for the last of it.
        before: i32,
        /// How much of it.
        most: i32,
    },
    /// Somebody sends something in a conversation, or to a friend.
    Send {
        /// In which conversation, or 0.
        conversation: i32,
        /// To whom, if it is in no conversation.
        user: i32,
        /// The number their client knows it by.
        number: i32,
        /// What it is.
        kind: i32,
        /// What it says.
        text: String,
        /// What their client adds.
        extra: String,
    },
}

impl LetterRequest {
    /// Reads a request. `None` is one for something else, or one that nothing comes of.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        let request = match header {
            WRITE => Self::Write {
                to: body.read_i32()?,
                text: body.read_string()?.into_owned(),
            },
            HAND_OVER => Self::HandOver,
            INVITE => {
                let count = body.read_i32()?;
                if !(1..=MOST_INVITED).contains(&count) {
                    return Ok(None);
                }
                Self::Invite {
                    friends: (0..count)
                        .map(|_| body.read_i32())
                        .collect::<Result<_, _>>()?,
                    text: body.read_string()?.into_owned(),
                }
            }
            TYPE => Self::Type {
                to: body.read_i32()?,
                does: body.read_bool()?,
            },
            READ_ALL_WITH => Self::ReadAllWith(body.read_i32()?),
            READ => Self::Read {
                conversation: body.read_i32()?,
                letter: body.read_i32()?,
            },
            CONVERSATIONS => Self::Conversations,
            PAGE => Self::Page {
                conversation: body.read_i32()?,
                before: body.read_i32()?,
                most: body.read_i32()?,
            },
            SEND => Self::Send {
                conversation: body.read_i32()?,
                user: body.read_i32()?,
                number: body.read_i32()?,
                kind: body.read_i32()?,
                text: body.read_string()?.into_owned(),
                extra: body.read_string()?.into_owned(),
            },
            _ => return Ok(None),
        };
        // Nobody and nothing has such a number.
        let is_of_something = match request {
            Self::ReadAllWith(user) | Self::Type { to: user, .. } => user > 0,
            Self::Read {
                conversation,
                letter,
            } => conversation > 0 && letter > 0,
            Self::Page {
                conversation,
                before,
                ..
            } => conversation > 0 && before >= 0,
            _ => true,
        };
        Ok(is_of_something.then_some(request))
    }
}
