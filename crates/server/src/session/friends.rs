//! What a client may ask about friends.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

const ACCEPT: Header = Header::new(137);
const MEET_PEOPLE: Header = Header::new(516);
const SEARCH: Header = Header::new(1210);
const REFRESH: Header = Header::new(1419);
const REMOVE: Header = Header::new(1689);
const ASKERS: Header = Header::new(2448);
const LIST: Header = Header::new(2781);
const DECLINE: Header = Header::new(2890);
const ASK: Header = Header::new(3157);
const RELATE: Header = Header::new(3768);
const FOLLOW: Header = Header::new(3997);
const ADD_HEADING: Header = Header::new(4081);
const RENAME_HEADING: Header = Header::new(4082);
const DROP_HEADING: Header = Header::new(4083);
const MOVE: Header = Header::new(4084);

/// How many people something can be about at once.
const MOST_AT_ONCE: i32 = 100;

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        SEARCH => Some(Duration::from_millis(250)),
        ACCEPT | ASK | REMOVE => Some(Duration::from_millis(500)),
        REFRESH => Some(Duration::from_secs(5)),
        _ => None,
    }
}

/// Something a client asks about friends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FriendRequest {
    /// Somebody's client opens their list for the first time.
    List,
    /// It wants to have all of it again.
    Refresh,
    /// Somebody wants to see who would like to be their friend.
    Askers,
    /// Somebody would like to be a friend of whoever is called this.
    Ask(String),
    /// Somebody says yes to these.
    Accept(Vec<i32>),
    /// Somebody says no to these.
    Decline(Vec<i32>),
    /// Somebody says no to everybody.
    DeclineAll,
    /// Somebody no longer wants these as friends.
    Remove(Vec<i32>),
    /// Somebody says what a friend is to them.
    Relate {
        /// Which friend.
        friend: i32,
        /// What.
        relation: i32,
    },
    /// Somebody wants to go where a friend is.
    Follow(i32),
    /// Somebody looks for people whose names begin like this.
    Search(String),
    /// Somebody wants to go where they can meet people.
    MeetPeople,
    /// Somebody wants a new heading for their friends.
    AddHeading(String),
    /// Somebody has a heading say something else.
    RenameHeading(i32, String),
    /// Somebody does away with a heading.
    DropHeading(i32),
    /// Somebody puts a friend under a heading.
    Move {
        /// Which friend.
        friend: i32,
        /// Which heading, or 0 for none.
        heading: i32,
    },
}

impl FriendRequest {
    /// Reads a request. `None` is one for something else, or one that nothing comes of.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        let several = |users: Option<Vec<i32>>, request: fn(Vec<i32>) -> Self| users.map(request);
        Ok(Some(match header {
            LIST => Self::List,
            REFRESH => Self::Refresh,
            ASKERS => Self::Askers,
            ASK => Self::Ask(body.read_string()?.into_owned()),
            ACCEPT => return Ok(several(users(body)?, Self::Accept)),
            DECLINE => {
                if body.read_bool()? {
                    Self::DeclineAll
                } else {
                    return Ok(several(users(body)?, Self::Decline));
                }
            }
            REMOVE => return Ok(several(users(body)?, Self::Remove)),
            RELATE => Self::Relate {
                friend: body.read_i32()?,
                relation: body.read_i32()?,
            },
            FOLLOW => Self::Follow(body.read_i32()?),
            SEARCH => Self::Search(body.read_string()?.into_owned()),
            MEET_PEOPLE => Self::MeetPeople,
            ADD_HEADING => Self::AddHeading(body.read_string()?.into_owned()),
            RENAME_HEADING => {
                Self::RenameHeading(body.read_i32()?, body.read_string()?.into_owned())
            }
            DROP_HEADING => Self::DropHeading(body.read_i32()?),
            MOVE => Self::Move {
                friend: body.read_i32()?,
                heading: body.read_i32()?,
            },
            _ => return Ok(None),
        }))
    }
}

/// Some users, of which there are neither none nor too many.
fn users(body: &mut PacketReader<'_>) -> Result<Option<Vec<i32>>, ReadError> {
    let count = body.read_i32()?;
    if !(1..=MOST_AT_ONCE).contains(&count) {
        return Ok(None);
    }
    (0..count)
        .map(|_| body.read_i32())
        .collect::<Result<_, _>>()
        .map(Some)
}
