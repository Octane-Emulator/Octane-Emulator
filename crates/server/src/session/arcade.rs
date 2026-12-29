//! What a client asks of the games that are played elsewhere, and what it asks of things that only extensions of the
//! emulator have.

use polaris_protocol::{Header, PacketReader, ReadError};

const STANDING: Header = Header::new(11);
const ACHIEVEMENTS: Header = Header::new(741);
const LOAD: Header = Header::new(1054);
const NOBODY_IGNORED: Header = Header::new(1371);
const JOIN: Header = Header::new(1458);
const ASK_AFTER: Header = Header::new(2914);
const PLAYS_LEFT: Header = Header::new(3171);
const LEAVE: Header = Header::new(3207);
const HUB: Header = Header::new(3259);
const EXTENSION: Header = Header::new(10_201);
const TALK_TO_BOT: Header = Header::new(10_211);
const ANSWER_BOT: Header = Header::new(10_212);

/// Something a client asks of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArcadeRequest {
    /// Something there is never an answer to.
    Nothing,
    /// Which achievements there are.
    Achievements,
    /// How often somebody can still play this one.
    PlaysLeft(i32),
    /// How things are with this one.
    Standing(i32),
    /// Somebody wants to play one.
    Join,
    /// How things are with all of it.
    Hub,
    /// Whom somebody ignores, asked in a way that is always answered with nobody.
    NobodyIgnored,
}

impl ArcadeRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            ACHIEVEMENTS => Self::Achievements,
            PLAYS_LEFT => Self::PlaysLeft(body.read_i32()?),
            STANDING => Self::Standing(body.read_i32()?),
            JOIN => Self::Join,
            HUB => Self::Hub,
            NOBODY_IGNORED => Self::NobodyIgnored,
            LOAD | ASK_AFTER | LEAVE | EXTENSION | TALK_TO_BOT | ANSWER_BOT => Self::Nothing,
            _ => return Ok(None),
        }))
    }
}
