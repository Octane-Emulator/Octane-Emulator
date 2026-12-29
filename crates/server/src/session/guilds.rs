//! What a client may ask about groups.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::guild::{Leaf, Openness};

const FOUND: Header = Header::new(230);
const MEMBERS: Header = Header::new(312);
const OWN: Header = Header::new(367);
const REMOVE: Header = Header::new(593);
const STOP_RUNNING: Header = Header::new(722);
const ROOMS: Header = Header::new(798);
const PARTS: Header = Header::new(813);
const LET_ALL_IN: Header = Header::new(882);
const JOIN: Header = Header::new(998);
const MANAGE: Header = Header::new(1004);
const DELETE: Header = Header::new(1134);
const RECOLOUR: Header = Header::new(1764);
const SHOW_NO_MORE: Header = Header::new(1820);
const DECLINE: Header = Header::new(1894);
const FOR_BOXES: Header = Header::new(1942);
const REBADGE: Header = Header::new(1991);
const FURNITURE: Header = Header::new(2651);
const UNBLOCK: Header = Header::new(2864);
const LET_RUN: Header = Header::new(2894);
const INFO: Header = Header::new(2991);
const RENAME: Header = Header::new(3137);
const LET_IN: Header = Header::new(3386);
const SET: Header = Header::new(3435);
const SHOW: Header = Header::new(3549);
const BEFORE_REMOVAL: Header = Header::new(3593);

/// The last page somebody may look at.
const LAST_PAGE: i32 = 1000;
/// How long what somebody looks for may be, as a client counts.
const LONGEST_QUERY: usize = 32;
/// How many numbers there are to the largest badge.
const LARGEST_BADGE: i32 = 15;

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        SET | LET_ALL_IN => Some(Duration::from_secs(2)),
        FOUND | MEMBERS | OWN | REMOVE | STOP_RUNNING | JOIN | MANAGE | DELETE | RECOLOUR
        | SHOW_NO_MORE | DECLINE | REBADGE | FURNITURE | UNBLOCK | LET_RUN | INFO | RENAME
        | LET_IN | SHOW | BEFORE_REMOVAL | FOR_BOXES => Some(Duration::from_millis(500)),
        _ => None,
    }
}

/// Something a client asks about groups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuildRequest {
    /// It wants to know what badges can be made of.
    Parts,
    /// Somebody is about to have a group made, for one of their rooms.
    Rooms,
    /// Somebody has one made.
    Found {
        /// What it is called.
        name: String,
        /// What it says of itself.
        description: String,
        /// Its room.
        room: i32,
        /// Its colours.
        colours: (i32, i32),
        /// Three numbers for each part of its badge.
        badge: Vec<i32>,
    },
    /// Somebody looks at a group.
    Info {
        /// Which.
        guild: i32,
        /// Whether it is to open in a window.
        in_window: bool,
    },
    /// Somebody wants to see which groups they are in.
    Own,
    /// The same, to choose one for a wired box.
    ForBoxes,
    /// Somebody wants to see who is in one.
    Members(i32, Leaf),
    /// Somebody is about to change one.
    Manage(i32),
    /// Somebody has it called something else.
    Rename(i32, String, String),
    /// Somebody gives it other colours.
    Recolour(i32, (i32, i32)),
    /// Somebody gives it another badge.
    Rebadge(i32, Vec<i32>),
    /// Somebody has it be set otherwise.
    Set {
        /// Which.
        guild: i32,
        /// Who may join it.
        openness: Openness,
        /// Whether its members may decorate its room.
        members_decorate: bool,
        /// Whether it has a forum.
        has_forum: bool,
        /// Whether its members may ask others to join while it is closed. Older clients do not say.
        members_invite: Option<bool>,
    },
    /// Somebody deletes one.
    Delete(i32),
    /// Somebody wants to be in one.
    Join(i32),
    /// Somebody lets this user in who has asked, or everybody who has.
    LetIn(i32, Option<i32>),
    /// Somebody does not let a user in.
    Decline(i32, i32),
    /// Somebody is about to put a user out.
    BeforeRemoval(i32, i32),
    /// Somebody puts a user out, or leaves, and it may be for good.
    Remove(i32, i32, bool),
    /// Somebody lets a user come back.
    Unblock(i32, i32),
    /// Somebody has a user run it with them, or no longer.
    Rank(i32, i32, bool),
    /// Somebody shows it with their name.
    Show(i32),
    /// Somebody shows none any more.
    ShowNoMore(i32),
    /// Somebody clicks furniture of a group.
    Furniture {
        /// What they click.
        item: i32,
        /// The group.
        guild: i32,
    },
}

impl GuildRequest {
    /// Reads a request. `None` is one for something else, or one that nothing comes of.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        match header {
            PARTS => return Ok(Some(Self::Parts)),
            ROOMS => return Ok(Some(Self::Rooms)),
            OWN => return Ok(Some(Self::Own)),
            FOR_BOXES => return Ok(Some(Self::ForBoxes)),
            FOUND => {
                return Ok(Some(Self::Found {
                    name: body.read_string()?.into_owned(),
                    description: body.read_string()?.into_owned(),
                    room: body.read_i32()?,
                    colours: (body.read_i32()?, body.read_i32()?),
                    badge: badge(body)?,
                }));
            }
            FURNITURE => {
                let (item, guild) = (body.read_i32()?, body.read_i32()?);
                return Ok((item > 0 && guild > 0).then_some(Self::Furniture { item, guild }));
            }
            INFO | MEMBERS | MANAGE | RENAME | RECOLOUR | REBADGE | SET | DELETE | JOIN
            | LET_ALL_IN | SHOW | SHOW_NO_MORE | LET_IN | DECLINE | BEFORE_REMOVAL | REMOVE
            | UNBLOCK | LET_RUN | STOP_RUNNING => {}
            _ => return Ok(None),
        }
        let guild = body.read_i32()?;
        if guild <= 0 {
            return Ok(None);
        }
        Ok(match header {
            INFO => Some(Self::Info {
                guild,
                in_window: body.read_bool()?,
            }),
            MEMBERS => leaf(body)?.map(|leaf| Self::Members(guild, leaf)),
            MANAGE => Some(Self::Manage(guild)),
            RENAME => Some(Self::Rename(
                guild,
                body.read_string()?.into_owned(),
                body.read_string()?.into_owned(),
            )),
            RECOLOUR => Some(Self::Recolour(guild, (body.read_i32()?, body.read_i32()?))),
            REBADGE => Some(Self::Rebadge(guild, badge(body)?)),
            SET => {
                let Some(openness) = Openness::numbered(body.read_i32()?) else {
                    return Ok(None);
                };
                Some(Self::Set {
                    guild,
                    openness,
                    members_decorate: body.read_i32()? == 0,
                    has_forum: body.read_bool()?,
                    members_invite: body.read_bool().ok(),
                })
            }
            DELETE => Some(Self::Delete(guild)),
            JOIN => Some(Self::Join(guild)),
            LET_ALL_IN => Some(Self::LetIn(guild, None)),
            SHOW => Some(Self::Show(guild)),
            SHOW_NO_MORE => Some(Self::ShowNoMore(guild)),
            _ => Self::about_somebody(header, guild, body)?,
        })
    }

    /// Reads something about a user and a group.
    fn about_somebody(
        header: Header,
        guild: i32,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        let user = body.read_i32()?;
        if user <= 0 {
            return Ok(None);
        }
        Ok(Some(match header {
            LET_IN => Self::LetIn(guild, Some(user)),
            DECLINE => Self::Decline(guild, user),
            BEFORE_REMOVAL => Self::BeforeRemoval(guild, user),
            // Older clients do not say whether it is for good.
            REMOVE => Self::Remove(guild, user, body.read_bool().unwrap_or(false)),
            UNBLOCK => Self::Unblock(guild, user),
            LET_RUN => Self::Rank(guild, user, true),
            STOP_RUNNING => Self::Rank(guild, user, false),
            _ => return Ok(None),
        }))
    }
}

/// The numbers of a badge, or none when there are too few or too many.
fn badge(body: &mut PacketReader<'_>) -> Result<Vec<i32>, ReadError> {
    let count = body.read_i32()?;
    if !(1..=LARGEST_BADGE).contains(&count) {
        return Ok(Vec::new());
    }
    let numbers: Result<Vec<i32>, _> = (0..count).map(|_| body.read_i32()).collect();
    Ok(numbers.unwrap_or_default())
}

fn leaf(body: &mut PacketReader<'_>) -> Result<Option<Leaf>, ReadError> {
    let page = body.read_i32()?;
    let query = body.read_string()?.into_owned();
    let level = body.read_i32()?;
    let is_one = (0..=LAST_PAGE).contains(&page)
        && (0..=4).contains(&level)
        && query.encode_utf16().count() <= LONGEST_QUERY;
    Ok(is_one.then_some(Leaf { page, level, query }))
}
