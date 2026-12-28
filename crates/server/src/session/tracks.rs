//! What a client asks about reward tracks.

use std::collections::BTreeMap;
use std::time::Duration;

use polaris_game::Goal;
use polaris_protocol::{Header, PacketReader, ReadError};

use crate::prize::Reward;
use crate::track::edit::{Edit, Form, LEVELS_READ, MOST_TEXTS};
use crate::track::{Level, Prize, Task};

const CLAIM: Header = Header::new(1111);
const UPGRADE: Header = Header::new(3022);
const LIST: Header = Header::new(9450);
const RECORDS: Header = Header::new(10100);
const SAVE_TRACK: Header = Header::new(10101);
const SAVE_TASK: Header = Header::new(10102);
const SAVE_PRIZE: Header = Header::new(10103);
const DELETE: Header = Header::new(10104);
const FIND: Header = Header::new(10106);
const SAVE_TEXTS: Header = Header::new(10108);

/// How much of what somebody looks for is kept.
const LONGEST_SEARCH: usize = 64;

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        RECORDS | SAVE_TRACK | SAVE_TASK | SAVE_PRIZE | DELETE | FIND | SAVE_TEXTS => {
            Some(Duration::from_millis(500))
        }
        _ => None,
    }
}

/// Something a client asks about reward tracks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackRequest {
    /// It wants to show them.
    List,
    /// Somebody wants a prize: the track, and which.
    Claim(String, String),
    /// Somebody wants to pay for more of this track.
    Upgrade(String),
    /// It wants to show all there is to change.
    Records,
    /// Somebody changes something.
    Edit(Edit),
    /// It wants to show furniture that is called something like this.
    Find(String),
}

fn word(body: &mut PacketReader<'_>) -> Result<String, ReadError> {
    Ok(body.read_string()?.trim().to_owned())
}

impl TrackRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            LIST => Self::List,
            CLAIM => Self::Claim(
                body.read_string()?.into_owned(),
                body.read_string()?.into_owned(),
            ),
            UPGRADE => Self::Upgrade(body.read_string()?.into_owned()),
            RECORDS => Self::Records,
            SAVE_TRACK => Self::Edit(Edit::Track(form(body)?)),
            SAVE_TASK => Self::Edit(Edit::Task(word(body)?, task(body)?)),
            SAVE_PRIZE => Self::Edit(Edit::Prize(word(body)?, prize(body)?)),
            SAVE_TEXTS => {
                let track = word(body)?;
                let mut texts = BTreeMap::new();
                for _ in 0..body.read_i32()?.min(MOST_TEXTS) {
                    let name = body.read_string()?.into_owned();
                    texts.insert(name, body.read_string()?.into_owned());
                }
                Self::Edit(Edit::Texts(track, texts))
            }
            DELETE => Self::Edit(Edit::Delete {
                what: word(body)?,
                track: word(body)?,
                id: word(body)?,
            }),
            FIND => {
                let asked = body.read_string()?;
                Self::Find(crate::chat::shorten(asked.trim(), LONGEST_SEARCH).to_owned())
            }
            _ => return Ok(None),
        }))
    }
}

fn form(body: &mut PacketReader<'_>) -> Result<Form, ReadError> {
    Ok(Form {
        id: word(body)?,
        theme: word(body)?,
        order: body.read_i32()?,
        starts_at: body.read_i32()?,
        ends_at: body.read_i32()?,
        has_premium: body.read_bool()?,
        boost: body.read_i32()?,
        at_once: body.read_i32()?,
        diamonds: body.read_i32()?,
        credits: body.read_i32()?,
        is_on: body.read_bool()?,
    })
}

fn task(body: &mut PacketReader<'_>) -> Result<Task, ReadError> {
    let id = word(body)?;
    let action = word(body)?;
    let mut task = Task {
        id,
        goal: Goal::named(&action),
        action,
        detail: body.read_string()?.into_owned(),
        is_premium: body.read_bool()?,
        order: body.read_i32()?,
        levels: Vec::new(),
    };
    for _ in 0..body.read_i32()?.min(LEVELS_READ) {
        task.levels.push(Level {
            needed: body.read_i32()?,
            points: body.read_i32()?,
            is_premium: body.read_bool()?,
        });
    }
    Ok(task)
}

fn prize(body: &mut PacketReader<'_>) -> Result<Prize, ReadError> {
    Ok(Prize {
        id: word(body)?,
        needed: body.read_i32()?,
        picture: body.read_i32()?,
        reward: Reward {
            kind: word(body)?,
            extra: word(body)?,
            amount: body.read_i32()?,
        },
        is_premium: body.read_bool()?,
        order: body.read_i32()?,
    })
}
