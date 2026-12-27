//! What a client may ask about joining groups, and about the groups there are.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::guild::invitation::Search;

const ANSWER: Header = Header::new(187);
const REJECT_ALL: Header = Header::new(757);
const INVITE_HERE: Header = Header::new(1451);
const CANCEL: Header = Header::new(2411);
const SEARCH: Header = Header::new(2562);
const INVITE: Header = Header::new(2711);
const SET: Header = Header::new(9499);
const SETTINGS: Header = Header::new(9500);

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        ANSWER | INVITE_HERE | CANCEL | SEARCH | INVITE => Some(Duration::from_millis(250)),
        SET | SETTINGS => Some(Duration::from_millis(500)),
        REJECT_ALL => Some(Duration::from_secs(1)),
        _ => None,
    }
}

/// Something a client asks about joining groups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvitationRequest {
    /// Somebody asks a friend to join this group.
    Invite {
        /// The group.
        guild: i32,
        /// Who.
        user: i32,
    },
    /// Somebody asks a user who is in the same room to join its group.
    InviteHere(i32),
    /// Somebody wants to join by this invitation with 0, and does not with 1.
    Answer(i32, i32),
    /// Somebody wants none of those they have.
    RejectAll,
    /// Somebody does not ask somebody any more.
    Cancel {
        /// The group.
        guild: i32,
        /// The invitation.
        invitation: i32,
    },
    /// Somebody wants to know who may ask them.
    Settings,
    /// Somebody says who may.
    Set(i32),
    /// Somebody looks through the groups.
    Search(Search),
}

impl InvitationRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            INVITE => Self::Invite {
                guild: body.read_i32()?,
                user: body.read_i32()?,
            },
            INVITE_HERE => Self::InviteHere(body.read_i32()?),
            ANSWER => Self::Answer(body.read_i32()?, body.read_i32()?),
            REJECT_ALL => Self::RejectAll,
            CANCEL => Self::Cancel {
                guild: body.read_i32()?,
                invitation: body.read_i32()?,
            },
            SETTINGS => Self::Settings,
            SET => Self::Set(body.read_i32()?),
            SEARCH => {
                let (request, shelf, chunk) =
                    (body.read_i32()?, body.read_i32()?, body.read_i32()?);
                // How many it wants. It gets a hundred whatever it says.
                body.read_i32()?;
                Self::Search(Search {
                    request,
                    shelf,
                    chunk,
                    query: body.read_string()?.into_owned(),
                    // Older clients do not say in which order.
                    order: body.read_i32().unwrap_or(-1),
                })
            }
            _ => return Ok(None),
        }))
    }
}
