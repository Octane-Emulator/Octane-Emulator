//! What a client may ask about who may do what in a room, and who has to go.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::room::regime::Sentence;

const GIVE_RIGHTS: Header = Header::new(808);
const PARDON: Header = Header::new(992);
const KICK: Header = Header::new(1320);
const BAN: Header = Header::new(1477);
const TAKE_RIGHTS: Header = Header::new(2064);
const LIST_BANNED: Header = Header::new(2267);
const TAKE_ALL_RIGHTS: Header = Header::new(2683);
const GIVE_UP_RIGHTS: Header = Header::new(3182);
const UNMUTE: Header = Header::new(3302);
const LIST_RIGHTS: Header = Header::new(3385);
const MUTE: Header = Header::new(3485);
const MUTE_ROOM: Header = Header::new(3637);

/// From how many people somebody can take their rights at once.
const MOST_TAKEN: i32 = 100;

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        GIVE_UP_RIGHTS => Some(Duration::from_millis(250)),
        _ => None,
    }
}

/// Something a client asks about who may do what in a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegimeRequest {
    /// Somebody wants to see who has rights in a room.
    ListRights(i32),
    /// Somebody gives a user rights in the room they are in.
    Give(i32),
    /// Somebody takes the rights of these users.
    Take(Vec<i32>),
    /// Somebody takes the rights of everybody, in this room.
    TakeAll(i32),
    /// Somebody no longer wants the rights they have in this room.
    GiveUp(i32),
    /// Somebody shows a user out.
    Kick(i32),
    /// Somebody keeps a user out of a room.
    Ban {
        /// Whom.
        user: i32,
        /// Of which room.
        room: i32,
        /// For how long.
        sentence: Sentence,
    },
    /// Somebody wants to see who is banned from a room.
    ListBanned(i32),
    /// Somebody lets a user in again.
    Pardon {
        /// Whom.
        user: i32,
        /// Into which room.
        room: i32,
    },
    /// Somebody has a user say nothing in a room.
    Mute {
        /// Whom.
        user: i32,
        /// In which room.
        room: i32,
        /// For how many minutes.
        minutes: i32,
    },
    /// Somebody lets a user speak again.
    Unmute {
        /// Whom.
        user: i32,
        /// In which room, or nothing above zero for wherever they are.
        room: i32,
    },
    /// Somebody has nobody but those with rights speak in the room they are in, or everybody again.
    MuteRoom,
}

impl RegimeRequest {
    /// Reads a request. `None` is one for something else, or one that nothing comes of.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            LIST_RIGHTS => Self::ListRights(body.read_i32()?),
            GIVE_RIGHTS => Self::Give(body.read_i32()?),
            TAKE_RIGHTS => {
                let count = body.read_i32()?;
                if !(1..=MOST_TAKEN).contains(&count) {
                    return Ok(None);
                }
                let users = (0..count).map(|_| body.read_i32());
                Self::Take(users.collect::<Result<_, _>>()?)
            }
            TAKE_ALL_RIGHTS => Self::TakeAll(body.read_i32()?),
            GIVE_UP_RIGHTS => Self::GiveUp(body.read_i32()?),
            KICK => Self::Kick(body.read_i32()?),
            BAN => {
                let (user, room) = (body.read_i32()?, body.read_i32()?);
                match Sentence::parse(&body.read_string()?) {
                    Some(sentence) => Self::Ban {
                        user,
                        room,
                        sentence,
                    },
                    None => return Ok(None),
                }
            }
            LIST_BANNED => Self::ListBanned(body.read_i32()?),
            PARDON => Self::Pardon {
                user: body.read_i32()?,
                room: body.read_i32()?,
            },
            MUTE => Self::Mute {
                user: body.read_i32()?,
                room: body.read_i32()?,
                minutes: body.read_i32()?,
            },
            UNMUTE => Self::Unmute {
                user: body.read_i32()?,
                room: body.read_i32()?,
            },
            MUTE_ROOM => Self::MuteRoom,
            _ => return Ok(None),
        }))
    }
}
