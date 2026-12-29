//! What the staff's own window asks: who somebody is, and that something is done about them, about a
//! room, or about the hotel.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::housekeeping::{AREA_BANS, AREA_ECONOMY, AREA_HOTEL, AREA_PERMISSIONS};
use crate::housekeeping::{AREA_PICTURES, AREA_ROOMS, AREA_USERS, normal};

const FIND_BY_NAME: Header = Header::new(9100);
const FIND_BY_NUMBER: Header = Header::new(9101);
const BAN: Header = Header::new(9102);
const UNBAN: Header = Header::new(9103);
const MUTE: Header = Header::new(9104);
const KICK: Header = Header::new(9105);
const DISCONNECT: Header = Header::new(9106);
const SET_RANK: Header = Header::new(9107);
const LOCK_TRADING: Header = Header::new(9108);
const RESET_PASSWORD: Header = Header::new(9109);
const FIND_ROOM: Header = Header::new(9110);
const SEARCH_ROOMS: Header = Header::new(9111);
const SET_OPEN: Header = Header::new(9112);
const MUTE_ROOM: Header = Header::new(9113);
const EMPTY_ROOM: Header = Header::new(9114);
const HAND_OVER: Header = Header::new(9115);
const DELETE_ROOM: Header = Header::new(9116);
const GIVE_CREDITS: Header = Header::new(9117);
const GIVE_CURRENCY: Header = Header::new(9118);
const GIVE_ITEMS: Header = Header::new(9119);
const SET_CLUB: Header = Header::new(9120);
const ALERT: Header = Header::new(9121);
const OVERVIEW: Header = Header::new(9122);
const LOG: Header = Header::new(9123);
const SET_ROOM: Header = Header::new(9124);
const SHEET: Header = Header::new(9125);
const RELOAD: Header = Header::new(9126);
const LIFT_BAN: Header = Header::new(9127);
const MAINTAIN: Header = Header::new(9128);
const EDIT_WORDS: Header = Header::new(9129);
const SET_PERMISSION: Header = Header::new(9130);
const EDIT_NOTES: Header = Header::new(9131);
const LOCK_DOWN: Header = Header::new(9132);
const REMOVE_PICTURE: Header = Header::new(9133);

/// How many tags a room may have.
const MOST_TAGS: i32 = 2;

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    let millis = match header {
        SET_PERMISSION => 300,
        FIND_BY_NAME | FIND_BY_NUMBER | FIND_ROOM | SEARCH_ROOMS | SHEET | EDIT_WORDS
        | EDIT_NOTES | REMOVE_PICTURE => 500,
        BAN | UNBAN | MUTE | KICK | DISCONNECT | SET_RANK | LOCK_TRADING | SET_OPEN | MUTE_ROOM
        | EMPTY_ROOM | GIVE_CREDITS | GIVE_CURRENCY | SET_CLUB | LOG | SET_ROOM | LIFT_BAN
        | MAINTAIN | LOCK_DOWN => 1000,
        RESET_PASSWORD | HAND_OVER | DELETE_ROOM | GIVE_ITEMS | ALERT | OVERVIEW | RELOAD => 2000,
        _ => return None,
    };
    Some(Duration::from_millis(millis))
}

/// The tags a room is to have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tags {
    /// Those it has.
    Same,
    /// These.
    These(Vec<String>),
    /// More than there can be.
    TooMany,
}

impl Tags {
    /// How many there can be.
    pub const MOST: usize = 2;
}

/// How a room is to be from now on. What is `None` stays as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomWish {
    /// Which room.
    pub room: i32,
    /// What it is called.
    pub name: Option<String>,
    /// What is said of it.
    pub description: Option<String>,
    /// How many people fit in.
    pub max_users: Option<i32>,
    /// Which category it is listed under.
    pub category: Option<i32>,
    /// Who may trade in it.
    pub trade_mode: Option<i32>,
    /// What it can be found by.
    pub tags: Tags,
}

/// Something staff ask from their own window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HousekeepingRequest {
    /// Who somebody with this name is.
    FindByName(String),
    /// Who this user is.
    FindUser(i32),
    /// Somebody is to be banned, for this reason and so many hours.
    Ban(i32, String, i32),
    /// Their bans are to be lifted.
    Unban(i32),
    /// Somebody is to be muted, for this reason and so many minutes.
    Mute(i32, String, i32),
    /// Somebody is to leave the room they are in, for this reason.
    Kick(i32, String),
    /// Somebody is to leave the hotel, for this reason.
    Disconnect(i32, String),
    /// Somebody is to have a rank, for so many seconds or, with 0, for good.
    SetRank {
        /// Who.
        user: i32,
        /// Which rank.
        rank: i32,
        /// For how long.
        seconds: i32,
    },
    /// Somebody may not trade for so many hours, for this reason.
    LockTrading(i32, i32, String),
    /// Somebody is to have another password.
    ResetPassword(i32),
    /// What this room is.
    FindRoom(i32),
    /// Which rooms are called like this.
    SearchRooms {
        /// What they are called, or how that begins.
        name: String,
        /// Whether it is all of the name.
        is_whole: bool,
        /// How many of them.
        most: i32,
    },
    /// A room is to be open to everybody, or to those who ring.
    SetOpen(i32, bool),
    /// Nobody is to say anything in a room for so many minutes, or with 0 they may again.
    MuteRoom(i32, i32),
    /// Everything in a room goes back to its owners.
    EmptyRoom(i32),
    /// A room is to be somebody else's.
    HandOver(i32, i32),
    /// A room is to be no more.
    DeleteRoom(i32),
    /// Somebody gets credits.
    GiveCredits(i32, i32),
    /// Somebody gets so much of another currency.
    GiveCurrency {
        /// Who.
        user: i32,
        /// Of which.
        currency: i32,
        /// How much.
        amount: i32,
    },
    /// Somebody gets so many pieces of furniture of a kind.
    GiveItems {
        /// Who.
        user: i32,
        /// Of which.
        article: i32,
        /// How many.
        count: i32,
    },
    /// Somebody is in the club for so many days more, or with 0 no longer.
    SetClub(i32, i32),
    /// Some of those in the hotel are to be told something.
    Alert(String, String),
    /// How the hotel is doing.
    Overview,
    /// The last things that were done from this window, so many of them.
    Log(i32),
    /// A room is to be set like this.
    SetRoom(RoomWish),
    /// A sheet of what there is to know.
    Sheet {
        /// Which.
        name: String,
        /// Of whom or what, or 0.
        target: i32,
        /// Whether addresses are to be shown in full.
        reveals: bool,
    },
    /// Something the hotel goes by is to be read again.
    Reload(String),
    /// A ban is to be lifted.
    LiftBan(i32),
    /// The hotel is to close for maintenance, not to, or to open again.
    Maintain {
        /// Which of these.
        action: String,
        /// What is said of it.
        message: String,
        /// In how many minutes.
        minutes: i32,
    },
    /// The hotel does not want to read a word, or does not mind it any more.
    EditWords {
        /// Which of these.
        action: String,
        /// The word.
        word: String,
        /// What is read in its place.
        replacement: String,
    },
    /// A rank has something of a permission from now on.
    SetPermission {
        /// The permission.
        permission: String,
        /// The rank.
        rank: i32,
        /// What.
        value: i32,
    },
    /// Something is noted about somebody, or a note thrown away.
    EditNotes {
        /// Which of these.
        action: String,
        /// About whom.
        user: i32,
        /// Which note.
        note: i32,
        /// What it says.
        text: String,
    },
    /// Nobody but those of the highest rank may use this window from now on, or everybody may again.
    LockDown(bool),
    /// A picture of somebody's is to be taken away, and perhaps they are to put up no more.
    RemovePicture(i32, bool),
}

impl HousekeepingRequest {
    /// What somebody has to hold to ask it, besides the window itself.
    #[must_use]
    pub const fn area(&self) -> Option<&'static str> {
        Some(match self {
            Self::Overview | Self::Sheet { .. } => return None,
            Self::FindByName(_)
            | Self::FindUser(_)
            | Self::Mute(..)
            | Self::Kick(..)
            | Self::Disconnect(..)
            | Self::LockTrading(..)
            | Self::ResetPassword(_)
            | Self::Log(_)
            | Self::EditNotes { .. } => AREA_USERS,
            Self::Ban(..) | Self::Unban(_) | Self::LiftBan(_) => AREA_BANS,
            Self::SetRank { .. } | Self::SetPermission { .. } => AREA_PERMISSIONS,
            Self::FindRoom(_)
            | Self::SearchRooms { .. }
            | Self::SetOpen(..)
            | Self::MuteRoom(..)
            | Self::EmptyRoom(_)
            | Self::HandOver(..)
            | Self::DeleteRoom(_)
            | Self::SetRoom(_) => AREA_ROOMS,
            Self::GiveCredits(..)
            | Self::GiveCurrency { .. }
            | Self::GiveItems { .. }
            | Self::SetClub(..) => AREA_ECONOMY,
            Self::Alert(..)
            | Self::Reload(_)
            | Self::Maintain { .. }
            | Self::EditWords { .. }
            | Self::LockDown(_) => AREA_HOTEL,
            Self::RemovePicture(..) => AREA_PICTURES,
        })
    }

    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            FIND_BY_NAME => Self::FindByName(text(body)?),
            FIND_BY_NUMBER => Self::FindUser(body.read_i32()?),
            BAN => Self::Ban(body.read_i32()?, text(body)?, body.read_i32()?),
            UNBAN => Self::Unban(body.read_i32()?),
            MUTE => Self::Mute(body.read_i32()?, text(body)?, body.read_i32()?),
            KICK => Self::Kick(body.read_i32()?, text(body)?),
            DISCONNECT => Self::Disconnect(body.read_i32()?, text(body)?),
            SET_RANK => Self::SetRank {
                user: body.read_i32()?,
                rank: body.read_i32()?,
                seconds: if body.is_empty() { 0 } else { body.read_i32()? },
            },
            LOCK_TRADING => Self::LockTrading(body.read_i32()?, body.read_i32()?, text(body)?),
            RESET_PASSWORD => Self::ResetPassword(body.read_i32()?),
            GIVE_CREDITS => Self::GiveCredits(body.read_i32()?, body.read_i32()?),
            GIVE_CURRENCY => Self::GiveCurrency {
                user: body.read_i32()?,
                currency: body.read_i32()?,
                amount: body.read_i32()?,
            },
            GIVE_ITEMS => Self::GiveItems {
                user: body.read_i32()?,
                article: body.read_i32()?,
                count: body.read_i32()?,
            },
            SET_CLUB => Self::SetClub(body.read_i32()?, body.read_i32()?),
            EDIT_NOTES => Self::EditNotes {
                action: text(body)?,
                user: body.read_i32()?,
                note: body.read_i32()?,
                text: text(body)?,
            },
            LIFT_BAN => Self::LiftBan(body.read_i32()?),
            REMOVE_PICTURE => {
                let picture = body.read_i32()?;
                Self::RemovePicture(picture, body.read_bool()?)
            }
            _ => return Self::read_of_hotel(header, body),
        }))
    }

    /// Reads what is asked about rooms and the hotel.
    fn read_of_hotel(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            FIND_ROOM => Self::FindRoom(body.read_i32()?),
            SEARCH_ROOMS => Self::SearchRooms {
                name: text(body)?,
                is_whole: body.read_bool()?,
                most: body.read_i32()?,
            },
            SET_OPEN => Self::SetOpen(body.read_i32()?, body.read_bool()?),
            MUTE_ROOM => Self::MuteRoom(body.read_i32()?, body.read_i32()?),
            EMPTY_ROOM => Self::EmptyRoom(body.read_i32()?),
            HAND_OVER => Self::HandOver(body.read_i32()?, body.read_i32()?),
            DELETE_ROOM => Self::DeleteRoom(body.read_i32()?),
            SET_ROOM => Self::SetRoom(RoomWish {
                room: body.read_i32()?,
                name: Some(text(body)?),
                description: Some(text(body)?),
                max_users: Some(body.read_i32()?),
                category: Some(body.read_i32()?),
                trade_mode: Some(body.read_i32()?),
                tags: tags(body)?,
            }),
            ALERT => {
                let what = text(body)?;
                let whom = if body.is_empty() {
                    "hotel".to_owned()
                } else {
                    text(body)?
                };
                Self::Alert(what, whom)
            }
            OVERVIEW => Self::Overview,
            LOG => Self::Log(body.read_i32()?),
            SHEET => Self::Sheet {
                name: text(body)?,
                target: body.read_i32()?,
                reveals: !body.is_empty() && body.read_i32()? == 1,
            },
            // The one text that is taken as it comes.
            RELOAD => Self::Reload(body.read_string()?.into_owned()),
            MAINTAIN => Self::Maintain {
                action: text(body)?,
                message: text(body)?,
                minutes: body.read_i32()?,
            },
            EDIT_WORDS => Self::EditWords {
                action: text(body)?,
                word: text(body)?,
                replacement: text(body)?,
            },
            SET_PERMISSION => Self::SetPermission {
                permission: text(body)?,
                rank: body.read_i32()?,
                value: body.read_i32()?,
            },
            LOCK_DOWN => Self::LockDown(body.read_bool()?),
            _ => return Ok(None),
        }))
    }
}

fn text(body: &mut PacketReader<'_>) -> Result<String, ReadError> {
    Ok(normal(&body.read_string()?).to_owned())
}

fn tags(body: &mut PacketReader<'_>) -> Result<Tags, ReadError> {
    let count = body.read_i32()?;
    if !(0..=MOST_TAGS).contains(&count) {
        return Ok(Tags::TooMany);
    }
    let tags: Result<_, _> = (0..count).map(|_| text(body)).collect();
    tags.map(Tags::These)
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "these are tests")]
mod tests {
    use polaris_protocol::{Header, PacketReader, PacketWriter};

    use super::{HousekeepingRequest, RoomWish, Tags};
    use crate::housekeeping::{AREA_BANS, AREA_ROOMS};

    fn read(header: u16, write: impl FnOnce(&mut PacketWriter)) -> HousekeepingRequest {
        let header = Header::new(header);
        let mut packet = PacketWriter::new(header);
        write(&mut packet);
        let bytes = packet.finish().unwrap();
        // The length and the header come first.
        let mut body = PacketReader::new(bytes.get(6..).unwrap());
        HousekeepingRequest::read(header, &mut body)
            .unwrap()
            .unwrap()
    }

    #[test]
    fn texts_are_read_without_what_is_around_them() {
        let request = read(9102, |body| {
            body.write_i32(7);
            body.write_string("  rude \n").unwrap();
            body.write_i32(2);
        });
        assert_eq!(request, HousekeepingRequest::Ban(7, "rude".to_owned(), 2));
        assert_eq!(request.area(), Some(AREA_BANS));
    }

    #[test]
    fn what_may_be_left_out_at_the_end_is() {
        let rank = |seconds: Option<i32>| {
            read(9107, |body| {
                body.write_i32(7);
                body.write_i32(3);
                if let Some(seconds) = seconds {
                    body.write_i32(seconds);
                }
            })
        };
        let expected = |seconds| HousekeepingRequest::SetRank {
            user: 7,
            rank: 3,
            seconds,
        };
        assert_eq!(rank(None), expected(0));
        assert_eq!(rank(Some(60)), expected(60));
        let alert = read(9121, |body| body.write_string("Hi").unwrap());
        assert_eq!(
            alert,
            HousekeepingRequest::Alert("Hi".to_owned(), "hotel".to_owned())
        );
    }

    #[test]
    fn more_tags_than_fit_are_none_at_all() {
        let request = read(9124, |body| {
            body.write_i32(5);
            body.write_string("Name").unwrap();
            body.write_string("").unwrap();
            for number in [25, 1, 0, 3] {
                body.write_i32(number);
            }
        });
        assert_eq!(request.area(), Some(AREA_ROOMS));
        assert_eq!(
            request,
            HousekeepingRequest::SetRoom(RoomWish {
                room: 5,
                name: Some("Name".to_owned()),
                description: Some(String::new()),
                max_users: Some(25),
                category: Some(1),
                trade_mode: Some(0),
                tags: Tags::TooMany,
            })
        );
    }
}
