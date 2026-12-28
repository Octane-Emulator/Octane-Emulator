//! What a client asks of small things that have little to do with each other.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::sundry::Discord;
use crate::sundry::quiz::Quiz;

const GUILD_BADGES: Header = Header::new(21);
const HAS_CLAIMED: Header = Header::new(395);
const SHOW_DISCORD: Header = Header::new(1055);
const QUESTIONS: Header = Header::new(1296);
const FRIENDS: Header = Header::new(1523);
const DONATE: Header = Header::new(2499);
const SET_DISCORD: Header = Header::new(2774);
const WARN: Header = Header::new(2996);
const NOTICES: Header = Header::new(3235);
const ANSWERS: Header = Header::new(3720);
const CLAIM: Header = Header::new(3935);
const VALUES: Header = Header::new(9300);
const LOOKS: Header = Header::new(9360);
const VISIT: Header = Header::new(9400);
const ROOMS: Header = Header::new(10_312);
const TAKE_BACK: Header = Header::new(10_314);

/// The most answers there can be.
const MOST_ANSWERS: i32 = 64;

/// How long a client has to wait before it asks the same again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        HAS_CLAIMED => Some(Duration::from_millis(250)),
        LOOKS | CLAIM | DONATE | ROOMS => Some(Duration::from_secs(1)),
        TAKE_BACK => Some(Duration::from_secs(3)),
        VALUES => Some(Duration::from_secs(5)),
        _ => None,
    }
}

/// Something a client asks of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SundryRequest {
    /// Something that is asked and never answered.
    Nothing,
    /// So many looks to begin with.
    Looks(i32),
    /// What rarities are worth.
    Values,
    /// Whether notices are shown.
    Notices,
    /// The questions of a quiz.
    Questions(Quiz),
    /// The answers to them.
    Answers(Quiz, Vec<i32>),
    /// What Discord is told.
    Discord,
    /// What it is told from now on.
    SetDiscord(Discord),
    /// An ambassador warns somebody.
    Warn(i32),
    /// An ambassador goes to somebody.
    Visit(String),
    /// Whether somebody has had something that is had for nothing.
    HasClaimed(String),
    /// Somebody asks for it, and which of them they would like if there is a choice.
    Claim(String, Option<i32>),
    /// Somebody who tries the hotel out gives themselves something.
    Donate {
        /// Whether it goes on a wall.
        is_for_walls: bool,
        /// How it is drawn.
        sprite: i32,
        /// Which picture, on a poster.
        poster: String,
        /// How many.
        count: i32,
    },
    /// The rooms somebody's furniture is in.
    Rooms,
    /// They take everything back from one.
    TakeBack(i32),
}

impl SundryRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            GUILD_BADGES | FRIENDS => Self::Nothing,
            LOOKS => Self::Looks(body.read_i32()?),
            VALUES => Self::Values,
            NOTICES => Self::Notices,
            QUESTIONS => Quiz::called(&body.read_string()?).map_or(Self::Nothing, Self::Questions),
            ANSWERS => {
                let quiz = Quiz::called(&body.read_string()?);
                let count = body.read_i32()?;
                let Some(quiz) = quiz.filter(|_| (0..=MOST_ANSWERS).contains(&count)) else {
                    return Ok(Some(Self::Nothing));
                };
                let answers = (0..count).map(|_| body.read_i32());
                Self::Answers(quiz, answers.collect::<Result<_, _>>()?)
            }
            SHOW_DISCORD => Self::Discord,
            SET_DISCORD => Self::SetDiscord(Discord {
                version: body.read_i32()?.max(0),
                shows_user: body.read_bool()?,
                shares_activity: body.read_bool()?,
                hides_in_hidden_rooms: body.read_bool()?,
                lets_join: body.read_bool()?,
            }),
            WARN => Self::Warn(body.read_i32()?),
            VISIT => Self::Visit(body.read_string()?.into_owned()),
            HAS_CLAIMED => Self::HasClaimed(body.read_string()?.into_owned()),
            CLAIM => {
                let claim = body.read_string()?.into_owned();
                let has_choice = body.remaining() >= 4;
                let choice = has_choice.then(|| body.read_i32()).transpose()?;
                // Less than nothing is no choice.
                Self::Claim(claim, choice.filter(|&choice| choice != -1))
            }
            DONATE => Self::Donate {
                is_for_walls: body.read_bool()?,
                sprite: body.read_i32()?,
                poster: body.read_string()?.into_owned(),
                count: body.read_i32()?,
            },
            ROOMS => Self::Rooms,
            TAKE_BACK => Self::TakeBack(body.read_i32()?),
            _ => return Ok(None),
        }))
    }
}
