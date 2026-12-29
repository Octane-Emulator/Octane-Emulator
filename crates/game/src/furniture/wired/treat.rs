//! What boxes are set to that do something for people: hand them something, dress them, open windows of theirs and
//! send them to other rooms.

use super::letters::cut;
use super::setup::Message;
use super::source::{FurniSource, Picks, UserSource};

/// What such a box does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TreatKind {
    /// It puts something in their hands.
    Hold,
    /// It has them look otherwise for as long as they are in the room.
    Dress,
    /// It opens something in their client.
    Open,
    /// It sends them to another room.
    SendOff,
}

/// What one does, with all it is set to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Treat {
    /// People hold something. Its number is written where others have what they say, and there is the same to set.
    Hold(Message),
    /// People look like this.
    Dress {
        /// What they look like, as somebody has typed it.
        figure: String,
        /// The people.
        users: UserSource,
    },
    /// Something opens in their client.
    Open {
        /// What, as the client has it: its name, and what goes with that after a slash.
        link: String,
        /// The people.
        users: UserSource,
    },
    /// People go to another room.
    SendOff(SendOff),
}

/// Where people are sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendOff {
    /// The number of a room, as somebody has typed it, for when no furniture leads anywhere. It may be empty.
    pub room: String,
    /// The furniture that leads there: teleporters, and what names a room.
    pub picks: Picks,
    /// The people.
    pub users: UserSource,
}

/// Why such a box could not be set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreatFault {
    /// Something was picked that leads to no other room.
    NoWay,
}

impl TreatFault {
    pub(super) const fn text(self) -> &'static str {
        match self {
            Self::NoWay => "wiredfurni.error.require_room_linker",
        }
    }
}

impl Treat {
    /// How long what people are to look like can be, in the client's units.
    const LONGEST_FIGURE: usize = 256;

    /// What anybody may have open in the clients of others, by the first word of its link. Everything else is for
    /// those who may have boxes do anything.
    const HARMLESS: [&str; 29] = [
        "achievements",
        "avatar-editor",
        "avatar-effects",
        "badge-creator",
        "badge-leaderboard",
        "camera",
        "catalog",
        "chat-history",
        "customize",
        "fortune-wheel",
        "friends",
        "friends-messenger",
        "games",
        "group-members",
        "groupforum",
        "groups",
        "habbo",
        "habbopages",
        "help",
        "inventory",
        "mentions",
        "navigator",
        "soundboard",
        "stories",
        "translation-settings",
        "trax-editor",
        "user-account-settings",
        "user-settings",
        "wired-tools",
    ];

    /// What somebody has typed for what people are to look like.
    #[must_use]
    pub fn figure(text: &str) -> String {
        cut(trimmed(text), Self::LONGEST_FIGURE)
    }

    /// What somebody has typed for something to open.
    #[must_use]
    pub fn link(text: &str) -> &str {
        trimmed(text).trim_start_matches('/')
    }

    /// Whether anybody may have this open in the clients of others.
    #[must_use]
    pub fn is_harmless(link: &str) -> bool {
        let first = link.split('/').next().unwrap_or_default().to_lowercase();
        Self::HARMLESS.contains(&first.as_str())
    }

    pub(super) fn fresh(kind: TreatKind) -> Self {
        let users = UserSource::Trigger;
        match kind {
            TreatKind::Hold => Self::Hold(Message::default()),
            TreatKind::Dress => Self::Dress {
                figure: String::new(),
                users,
            },
            TreatKind::Open => Self::Open {
                link: String::new(),
                users,
            },
            TreatKind::SendOff => Self::SendOff(SendOff::default()),
        }
    }

    pub(super) const fn kind(&self) -> TreatKind {
        match self {
            Self::Hold(_) => TreatKind::Hold,
            Self::Dress { .. } => TreatKind::Dress,
            Self::Open { .. } => TreatKind::Open,
            Self::SendOff(_) => TreatKind::SendOff,
        }
    }

    /// Whom it is about.
    pub(super) const fn users(&self) -> UserSource {
        match self {
            Self::Hold(message) => message.users,
            Self::Dress { users, .. } | Self::Open { users, .. } => *users,
            Self::SendOff(send_off) => send_off.users,
        }
    }

    /// The furniture that was picked for it, if it is about any.
    pub(super) const fn picks(&self) -> Option<&Picks> {
        match self {
            Self::SendOff(send_off) => Some(&send_off.picks),
            _ => None,
        }
    }

    pub(super) const fn picks_mut(&mut self) -> Option<&mut Picks> {
        match self {
            Self::SendOff(send_off) => Some(&mut send_off.picks),
            _ => None,
        }
    }
}

impl SendOff {
    /// The longest number of a room, in digits.
    const LONGEST_ROOM: usize = 10;

    /// The room that a text is the number of, if it is that and nothing else.
    #[must_use]
    pub fn room(text: &str) -> Option<i32> {
        let text = trimmed(text);
        let is_number =
            text.len() <= Self::LONGEST_ROOM && text.bytes().all(|b| b.is_ascii_digit());
        let room: i32 = text.parse().ok().filter(|_| is_number)?;
        (room > 0).then_some(room)
    }

    /// The number of a room as somebody has typed it, or nothing if it is none.
    #[must_use]
    pub fn typed(text: &str) -> Option<&str> {
        let text = trimmed(text);
        (text.is_empty() || Self::room(text).is_some()).then_some(text)
    }
}

impl Default for SendOff {
    fn default() -> Self {
        Self {
            room: String::new(),
            picks: Picks {
                source: FurniSource::Picked,
                items: Vec::new(),
            },
            users: UserSource::Trigger,
        }
    }
}

/// A text without what is empty around it, as the emulator goes by it.
fn trimmed(text: &str) -> &str {
    text.trim_matches(|letter| letter <= ' ')
}

#[cfg(test)]
mod tests {
    use super::{SendOff, Treat};

    #[test]
    fn anybody_may_open_what_harms_nobody() {
        let harmless = |typed| Treat::is_harmless(Treat::link(typed));
        for typed in ["catalog/open", " //Catalog/open/x ", "habbopages", "HELP"] {
            assert!(harmless(typed), "{typed}");
        }
        for typed in [
            "",
            "housekeeping/x",
            "mod-tools",
            "catalog?x",
            "furni-chooser/",
        ] {
            assert!(!harmless(typed), "{typed}");
        }
        assert_eq!(Treat::link(" /a/b/ "), "a/b/");
    }

    #[test]
    fn a_room_goes_by_a_number_and_nothing_else() {
        assert_eq!(SendOff::room(" 0012 "), Some(12));
        assert_eq!(SendOff::room("2147483647"), Some(i32::MAX));
        for text in ["", "0", "-1", "+1", "1 2", "2147483648", "00000000012", "x"] {
            assert_eq!(SendOff::room(text), None, "{text}");
        }
        assert_eq!(SendOff::typed("  "), Some(""));
        assert_eq!(SendOff::typed("0"), None);
    }
}
