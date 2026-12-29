//! What a client may ask about the forums of groups.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::guild::forum::affairs::Read;

const POSTS: Header = Header::new(232);
const MODERATE_POST: Header = Header::new(286);
const THREADS: Header = Header::new(436);
const LIST: Header = Header::new(873);
const MODERATE_THREAD: Header = Header::new(1397);
const MARK_READ: Header = Header::new(1855);
const SET_RULES: Header = Header::new(2214);
const UNREAD: Header = Header::new(2908);
const ARRANGE: Header = Header::new(3045);
const OPEN: Header = Header::new(3149);
const WRITE: Header = Header::new(3529);
const THREAD: Header = Header::new(3900);

/// How many forums somebody may have read at once.
const MOST_READ: i32 = 50;

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        POSTS | THREADS | LIST | OPEN | THREAD => Some(Duration::from_millis(500)),
        MODERATE_POST | MODERATE_THREAD | MARK_READ | SET_RULES | ARRANGE | WRITE => {
            Some(Duration::from_secs(2))
        }
        UNREAD => Some(Duration::from_secs(5)),
        _ => None,
    }
}

/// Something a client asks about forums. A thread goes with the group in whose forum it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForumRequest {
    /// Somebody opens the forum of a group.
    Open(i32),
    /// Somebody looks through the forums of this kind, after this many.
    List(i32, i32),
    /// Somebody looks through the threads of a group, after this many.
    Threads(i32, i32),
    /// Somebody follows a link to a thread.
    Thread((i32, i32)),
    /// Somebody reads a thread.
    Posts {
        /// Which.
        thread: (i32, i32),
        /// After how many posts.
        from: i32,
        /// How many.
        most: i32,
    },
    /// Somebody writes something.
    Write {
        /// In which thread, or 0 for a new one.
        thread: (i32, i32),
        /// What a new one is about.
        subject: String,
        /// What.
        text: String,
    },
    /// Somebody hides something that was written, or shows it.
    ModeratePost {
        /// In which thread.
        thread: (i32, i32),
        /// What.
        post: i32,
        /// How it is to be, by its number.
        wanted: i32,
    },
    /// Somebody hides a thread, or shows it.
    ModerateThread((i32, i32), i32),
    /// Somebody pins or locks a thread, or neither.
    Arrange {
        /// Which.
        thread: (i32, i32),
        /// Whether it is to be pinned.
        is_pinned: bool,
        /// Whether it is to be locked.
        is_locked: bool,
    },
    /// Somebody says who may read, answer, start threads and moderate.
    SetRules(i32, [i32; 4]),
    /// Somebody has read forums this far.
    MarkRead(Vec<Read>),
    /// Somebody wants to know in how many forums something is unread.
    Unread,
}

fn thread(body: &mut PacketReader<'_>) -> Result<(i32, i32), ReadError> {
    Ok((body.read_i32()?, body.read_i32()?))
}

impl ForumRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            OPEN => Self::Open(body.read_i32()?),
            LIST => Self::List(body.read_i32()?, body.read_i32()?),
            THREADS => Self::Threads(body.read_i32()?, body.read_i32()?),
            THREAD => Self::Thread(thread(body)?),
            POSTS => Self::Posts {
                thread: thread(body)?,
                from: body.read_i32()?,
                most: body.read_i32()?,
            },
            WRITE => Self::Write {
                thread: thread(body)?,
                subject: body.read_string()?.into_owned(),
                text: body.read_string()?.into_owned(),
            },
            MODERATE_POST => Self::ModeratePost {
                thread: thread(body)?,
                post: body.read_i32()?,
                wanted: body.read_i32()?,
            },
            MODERATE_THREAD => Self::ModerateThread(thread(body)?, body.read_i32()?),
            ARRANGE => Self::Arrange {
                thread: thread(body)?,
                is_pinned: body.read_bool()?,
                is_locked: body.read_bool()?,
            },
            SET_RULES => Self::SetRules(
                body.read_i32()?,
                [
                    body.read_i32()?,
                    body.read_i32()?,
                    body.read_i32()?,
                    body.read_i32()?,
                ],
            ),
            MARK_READ => {
                let count = body.read_i32()?;
                let mut read = Vec::new();
                if count <= MOST_READ {
                    for _ in 0..count {
                        read.push(Read {
                            guild: body.read_i32()?,
                            last: body.read_i32()?,
                            is_all: body.read_bool()?,
                        });
                    }
                }
                Self::MarkRead(read)
            }
            UNREAD => Self::Unread,
            _ => return Ok(None),
        }))
    }
}
