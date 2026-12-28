//! What a client asks about people, and how somebody would like their own client.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::account::Preferences;
use crate::friend::Whom;
use crate::profile::Choice;

const LOOK_UP: Header = Header::new(3265);
const LOOK_UP_NAME: Header = Header::new(2249);
const BONDS: Header = Header::new(2138);
const PICK: Header = Header::new(1031);
const BLOCKED: Header = Header::new(485);
const BLOCK: Header = Header::new(697);
const UNBLOCK: Header = Header::new(1886);
const PREFERENCES: Header = Header::new(2388);
const VOLUMES: Header = Header::new(1367);
const CAMERA: Header = Header::new(1461);
const INVITES: Header = Header::new(1086);
const OLD_CHAT: Header = Header::new(1262);
const CHAT: Header = Header::new(2506);
const PRIVACY: Header = Header::new(9415);
const NOTICES: Header = Header::new(818);
const WINDOWS: Header = Header::new(2313);
const WIRED_MENU: Header = Header::new(1226);

/// The longest name anybody is looked for by.
const LONGEST_NAME: usize = 64;
/// The longest name of a style of the wired menu.
const LONGEST_STYLE: usize = 24;

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        LOOK_UP | LOOK_UP_NAME | PICK => Some(Duration::from_millis(500)),
        _ => None,
    }
}

/// Something about people.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileRequest {
    /// Somebody looks at somebody.
    LookUp(Whom),
    /// Somebody wants to know whom somebody has a feeling for.
    Bonds(i32),
    /// Somebody picks what is behind them.
    Pick(Choice),
    /// Somebody wants to know whom they have blocked.
    Blocked,
    /// Somebody blocks somebody, or no longer does.
    Block(i32, bool),
    /// Somebody wants to know how they like their client.
    Preferences,
    /// Somebody would like it otherwise.
    Prefer(Preference),
}

/// How somebody would like their client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Preference {
    /// How loud the client, furniture and music are, and what wired furniture does if that is said.
    Volumes([i32; 3], Option<i32>),
    /// Whether the room stays put when they walk.
    StillCamera(bool),
    /// Whether nobody may ask them to a room.
    NoInvites(bool),
    /// Whether chat is drawn the old way.
    OldChat(bool),
    /// How chat moves, how wide its bubbles are and how fast it goes.
    Chat([i32; 3]),
    /// Whether others see that they are there, may follow them and may ask to be their friend, and
    /// whether they see their profile if that is said.
    Privacy([bool; 3], Option<bool>),
    /// How they hear of friends who come.
    Notices(i32),
    /// Which windows are open.
    Windows(i32),
    /// Whether whispers from wired furniture are off, and how its menu is.
    WiredMenu(bool, String),
}

impl Preference {
    /// Has it be so. What makes no sense is what is usual.
    pub fn settle(self, likes: &mut Preferences) {
        let volume = |volume: i32| volume.clamp(0, 100);
        let one_of_three = |choice: i32, usual: i32| {
            if (0..=2).contains(&choice) {
                choice
            } else {
                usual
            }
        };
        match self {
            Self::Volumes([system, furniture, music], wired) => {
                likes.volumes.system = volume(system);
                likes.volumes.furniture = volume(furniture);
                likes.volumes.music = volume(music);
                likes.volumes.wired = wired.map_or(likes.volumes.wired, volume);
            }
            Self::StillCamera(is_so) => likes.still_camera = is_so,
            Self::NoInvites(is_so) => likes.privacy.blocks_room_invites = is_so,
            Self::OldChat(is_so) => likes.old_chat = is_so,
            Self::Chat([mode, width, speed]) => {
                likes.chat_mode = i32::from(mode == 1);
                likes.chat_width = one_of_three(width, 1);
                likes.chat_speed = one_of_three(speed, 1);
            }
            Self::Privacy([is_seen, is_followed, is_asked], is_open) => {
                likes.privacy.hides_online = !is_seen;
                likes.privacy.blocks_following = !is_followed;
                likes.privacy.blocks_friend_requests = !is_asked;
                likes.privacy.hides_profile =
                    is_open.map_or(likes.privacy.hides_profile, |open| !open);
            }
            Self::Notices(choice) => likes.online_notices = one_of_three(choice, 0),
            Self::Windows(open) => likes.ui_flags = open.max(0) & 0xFFFF,
            Self::WiredMenu(no_whispers, menu) => {
                likes.no_wired_whispers = no_whispers;
                likes.wired_menu = menu;
            }
        }
    }
}

/// What comes next, if anything does.
fn next(body: &mut PacketReader<'_>) -> Result<Option<i32>, ReadError> {
    if body.remaining() < 4 {
        return Ok(None);
    }
    body.read_i32().map(Some)
}

fn choice(body: &mut PacketReader<'_>) -> Result<Choice, ReadError> {
    let [background, stand, overlay] = [body.read_i32()?, body.read_i32()?, body.read_i32()?];
    let (card, border) = (next(body)?.unwrap_or(0), next(body)?.unwrap_or(0));
    let (banner, accent) = (next(body)?, next(body)?);
    let pose = match next(body)? {
        Some(direction) => {
            let (right, down) = (next(body)?.unwrap_or(0), next(body)?.unwrap_or(0));
            Some([direction, right, down])
        }
        None => None,
    };
    Ok(Choice {
        backdrop: [background, stand, overlay, card, border],
        banner,
        accent,
        pose,
    })
}

fn wired_menu(body: &mut PacketReader<'_>) -> Result<Preference, ReadError> {
    let [button, inspects, plays] = [body.read_bool()?, body.read_bool()?, body.read_bool()?];
    body.read_i32()?;
    let (no_whispers, shows_all) = (body.read_bool()?, body.read_bool()?);
    let style = body.read_string()?;
    let style = style
        .chars()
        .filter(|sign| sign.is_ascii_alphanumeric() || *sign == '_');
    let style: String = style.take(LONGEST_STYLE).collect();
    let [button, inspects, plays, shows_all] = [button, inspects, plays, shows_all].map(i32::from);
    let menu = format!("{button},{inspects},{plays},{shows_all},{style}");
    Ok(Preference::WiredMenu(no_whispers, menu))
}

impl ProfileRequest {
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            LOOK_UP => {
                let user = body.read_i32()?;
                // Whether the client opens a window for it, which is its own affair.
                body.read_bool()?;
                Self::LookUp(Whom::User(user))
            }
            LOOK_UP_NAME => {
                let name = body.read_string()?;
                let is_name =
                    !name.trim().is_empty() && name.encode_utf16().count() <= LONGEST_NAME;
                // Nobody is called nothing.
                Self::LookUp(Whom::Called(if is_name {
                    name.into_owned()
                } else {
                    String::new()
                }))
            }
            BONDS => Self::Bonds(body.read_i32()?),
            PICK => Self::Pick(choice(body)?),
            BLOCKED => Self::Blocked,
            BLOCK => Self::Block(body.read_i32()?, true),
            UNBLOCK => Self::Block(body.read_i32()?, false),
            PREFERENCES => Self::Preferences,
            VOLUMES => {
                let volumes = [body.read_i32()?, body.read_i32()?, body.read_i32()?];
                Self::Prefer(Preference::Volumes(volumes, next(body)?))
            }
            CAMERA => Self::Prefer(Preference::StillCamera(body.read_bool()?)),
            INVITES => Self::Prefer(Preference::NoInvites(body.read_bool()?)),
            OLD_CHAT => Self::Prefer(Preference::OldChat(body.read_bool()?)),
            CHAT => {
                // Always false.
                body.read_bool()?;
                let chat = [body.read_i32()?, body.read_i32()?, body.read_i32()?];
                Self::Prefer(Preference::Chat(chat))
            }
            PRIVACY => {
                let open = [body.read_bool()?, body.read_bool()?, body.read_bool()?];
                let profile = if body.remaining() > 0 {
                    Some(body.read_bool()?)
                } else {
                    None
                };
                Self::Prefer(Preference::Privacy(open, profile))
            }
            NOTICES => Self::Prefer(Preference::Notices(body.read_i32()?)),
            WINDOWS => Self::Prefer(Preference::Windows(body.read_i32()?)),
            WIRED_MENU => Self::Prefer(wired_menu(body)?),
            _ => return Ok(None),
        }))
    }
}
