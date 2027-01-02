//! What a client may ask about rooms as things to have.

use std::time::Duration;

use octane_game::ItemId;
use octane_protocol::{Header, PacketReader, ReadError};

use crate::room::estate::Wish;
use crate::room::settings::{Extras, MOST_TAGS, Options, SettingsForm};
use crate::room::{Chat, Idling, Moderation, Surface};

const HANG_PAPER: Header = Header::new(711);
const STRIP_LANDSCAPE: Header = Header::new(7020);
const STRIP_PAPER: Header = Header::new(7021);
const FORGET_FAVOURITE: Header = Header::new(309);
const DELETE_ROOM: Header = Header::new(532);
const CLASSIFY_ROOM: Header = Header::new(1265);
const SET_HOME: Header = Header::new(1740);
/// An owner says how their room is set, its password too.
pub(crate) const SET_ROOM: Header = Header::new(1969);
const PICK: Header = Header::new(1918);
const COUNT_ROOMS: Header = Header::new(2128);
const CREATE_ROOM: Header = Header::new(2752);
const SHOW_SETTINGS: Header = Header::new(3129);
const LIKE_ROOM: Header = Header::new(3582);
const TOGGLE_FAVOURITE: Header = Header::new(3817);

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        STRIP_LANDSCAPE | STRIP_PAPER => Some(Duration::from_millis(250)),
        DELETE_ROOM => Some(Duration::from_millis(500)),
        CREATE_ROOM => Some(Duration::from_secs(3)),
        _ => None,
    }
}

/// Something a client asks about rooms as things to have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EstateRequest {
    /// It wants to know whether somebody may have another room.
    MayCreate,
    /// Somebody wants a new room.
    Create(Wish),
    /// Somebody wants to be rid of a room.
    Delete(i32),
    /// Somebody says what a room is to be listed under, having been asked to.
    Classify {
        /// Which room.
        room: i32,
        /// Which category.
        category: i32,
        /// Who may trade in it.
        trade_mode: i32,
    },
    /// Somebody wants to see how a room is set.
    ShowSettings(i32),
    /// Somebody sets a room like this.
    Set(Box<SettingsForm>),
    /// Somebody wants to call a room home.
    SetHome(i32),
    /// Somebody of the staff picks a room to be seen, or no longer.
    Pick(i32),
    /// Somebody makes a room one of their favourites, or no longer.
    ToggleFavourite(i32),
    /// Somebody no longer wants a room among their favourites.
    ForgetFavourite(i32),
    /// Somebody puts up a paper of theirs in the room they are in.
    HangPaper(ItemId),
    /// Somebody takes the paper off this in the room they are in. `None` is something that has none.
    StripPaper(Option<Surface>),
    /// Somebody likes the room they are in this much, which can only be once.
    Like(i32),
}

impl EstateRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            COUNT_ROOMS => Self::MayCreate,
            PICK => Self::Pick(body.read_i32()?),
            HANG_PAPER => Self::HangPaper(ItemId::new(body.read_i32()?)),
            STRIP_LANDSCAPE => Self::StripPaper(Some(Surface::Landscape)),
            // What is outside the window is asked about in the other way.
            STRIP_PAPER => Self::StripPaper(
                Surface::of(&body.read_string()?).filter(|&on| on != Surface::Landscape),
            ),
            CREATE_ROOM => Self::Create(Wish {
                name: body.read_string()?.into_owned(),
                description: body.read_string()?.into_owned(),
                plan: body.read_string()?.into_owned(),
                category: body.read_i32()?,
                max_users: body.read_i32()?,
                trade_mode: body.read_i32()?,
            }),
            DELETE_ROOM => Self::Delete(body.read_i32()?),
            CLASSIFY_ROOM => Self::Classify {
                room: body.read_i32()?,
                category: body.read_i32()?,
                trade_mode: body.read_i32()?,
            },
            SHOW_SETTINGS => Self::ShowSettings(body.read_i32()?),
            SET_ROOM => Self::Set(Box::new(form(body)?)),
            SET_HOME => Self::SetHome(body.read_i32()?),
            TOGGLE_FAVOURITE => Self::ToggleFavourite(body.read_i32()?),
            FORGET_FAVOURITE => Self::ForgetFavourite(body.read_i32()?),
            LIKE_ROOM => Self::Like(body.read_i32()?),
            _ => return Ok(None),
        }))
    }
}

fn form(body: &mut PacketReader<'_>) -> Result<SettingsForm, ReadError> {
    let mut form = SettingsForm {
        room: body.read_i32()?,
        name: body.read_string()?.into_owned(),
        description: body.read_string()?.into_owned(),
        access: body.read_i32()?,
        password: body.read_string()?.into_owned(),
        max_users: body.read_i32()?,
        category: body.read_i32()?,
        tags: None,
        options: Options::default(),
        allows_underpass: None,
        extras: None,
    };
    let count = body.read_i32()?;
    if !(0..=MOST_TAGS).contains(&count) {
        return Ok(form);
    }
    let tags = (0..count).map(|_| Ok(body.read_string()?.into_owned()));
    form.tags = Some(tags.collect::<Result<_, ReadError>>()?);
    form.options = options(body)?;
    if !body.is_empty() {
        form.allows_underpass = Some(body.read_bool()?);
    }
    if !body.is_empty() {
        form.extras = Some(Extras {
            silences_pets: body.read_bool()?,
            leaves_by_door: body.read_bool()?,
            idling: Idling {
                sleeps: body.read_bool()?,
                sleeps_after: body.read_i32()?,
                leaves: body.read_bool()?,
                leaves_after: body.read_i32()?,
            },
        });
    }
    Ok(form)
}

fn options(body: &mut PacketReader<'_>) -> Result<Options, ReadError> {
    Ok(Options {
        trade_mode: body.read_i32()?,
        allows_pets: body.read_bool()?,
        feeds_pets: body.read_bool()?,
        allows_walkthrough: body.read_bool()?,
        hides_walls: body.read_bool()?,
        wall_thickness: body.read_i32()?,
        floor_thickness: body.read_i32()?,
        moderation: Moderation {
            mute: body.read_i32()?,
            kick: body.read_i32()?,
            ban: body.read_i32()?,
        },
        chat: Chat {
            mode: body.read_i32()?,
            weight: body.read_i32()?,
            speed: body.read_i32()?,
            distance: body.read_i32()?,
            protection: body.read_i32()?,
        },
    })
}
