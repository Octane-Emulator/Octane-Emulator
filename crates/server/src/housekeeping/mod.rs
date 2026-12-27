//! The staff's own window in the client: who somebody is, and what can be done about them, about a
//! room and about the hotel.
//!
//! What may be asked is in [`HousekeepingRequest`](crate::session::HousekeepingRequest). Everybody who
//! uses the window has to [hold](WINDOW) it, and one permission more for each [area](AREA_USERS) of it.
//! What they do with it is [written down](LogLine).

pub mod maintenance;
pub mod packet;
pub mod records;
mod sheet;
mod table;

pub use maintenance::Maintenance;
pub use sheet::Sheet;

use crate::account::{Grant, Rank};
use crate::moderation::records::Deed;
use crate::navigator::trim;
use crate::room::RoomRecord;

/// Whoever holds this has the window.
pub const WINDOW: &str = "acc_housekeeping";
/// And whoever holds this may look people up, and deal with them.
pub const AREA_USERS: &str = "acc_hk_users";
/// Or ban them.
pub const AREA_BANS: &str = "acc_hk_bans";
/// Or give them something.
pub const AREA_ECONOMY: &str = "acc_hk_economy";
/// Or see to rooms.
pub const AREA_ROOMS: &str = "acc_hk_rooms";
/// Or say who may do what.
pub const AREA_PERMISSIONS: &str = "acc_hk_permissions";
/// Or see to the hotel.
pub const AREA_HOTEL: &str = "acc_hk_hotel";
/// Or to the pictures on people's profiles.
pub const AREA_PICTURES: &str = "acc_hk_profile_images";
/// Whoever holds this may see where people are and what their mail is.
pub const SEES_PRIVATE: &str = "acc_hk_view_private";
/// The mail of whoever holds this is nobody's business.
pub const HIDES_MAIL: &str = "acc_hide_mail";

/// What somebody has to hold for the hotel not to be left without anybody who can say who may do what.
pub const KEYS: [&str; 2] = [WINDOW, "cmd_update_permissions"];

/// The longest name that is looked for.
pub const LONGEST_NAME: usize = 64;
/// The longest reason there may be.
pub const LONGEST_REASON: usize = 500;
/// The longest text people are told.
pub const LONGEST_ALERT: usize = 1000;
/// The most that is given at once.
pub const MOST_GIVEN: i32 = 1_000_000_000;

/// How much of what is noted fits in the log.
const DETAIL: usize = 500;
/// And how much of what it is about.
const LABEL: usize = 128;

/// A text without the blanks around it.
#[must_use]
pub fn normal(text: &str) -> &str {
    trim(text)
}

/// Whether a text is no longer than that, in the client's way of counting.
#[must_use]
pub fn fits(text: &str, most: usize) -> bool {
    text.encode_utf16().count() <= most
}

/// A text as it is put in the log: on one line, and no longer than a reason.
#[must_use]
pub fn on_one_line(text: &str) -> String {
    cut(
        &normal(text).replace(['\r', '\n', '\t'], " "),
        LONGEST_REASON,
    )
}

fn cut(text: &str, most: usize) -> String {
    crate::navigator::cut(text, most).to_owned()
}

/// So many of something, each so many seconds long, as far as a number the client can take goes.
#[must_use]
pub fn seconds(count: i32, each: i32) -> i32 {
    count.max(0).saturating_mul(each)
}

/// As much of an address as anybody may see.
#[must_use]
pub fn masked_address(address: &str) -> String {
    let address = normal(address);
    if address.is_empty() {
        return String::new();
    }
    // What is empty at the end does not count.
    let parts = address.trim_end_matches('.').split('.');
    if let [one, two, _, _] = parts.collect::<Vec<_>>().as_slice() {
        return format!("{one}.{two}.x.x");
    }
    let mut groups = address.trim_end_matches(':').split(':');
    match (address.contains(':'), groups.next(), groups.next()) {
        (true, Some(one), Some(two)) => format!("{one}:{two}:x"),
        _ => "x".to_owned(),
    }
}

/// As much of a mail address as anybody may see.
#[must_use]
pub fn masked_mail(mail: &str) -> String {
    let mail = normal(mail);
    if mail.is_empty() {
        return String::new();
    }
    match (mail.chars().next(), mail.find('@')) {
        (Some(first), Some(at)) if at > 0 => {
            format!("{first}***{}", mail.get(at..).unwrap_or_default())
        }
        _ => "x".to_owned(),
    }
}

/// Whether the mail of somebody of this rank is nobody's business.
#[must_use]
pub fn hides_mail(rank: &Rank) -> bool {
    rank.permissions
        .get(HIDES_MAIL)
        .is_some_and(|grant| *grant != Grant::Denied)
}

/// Whether somebody who has this much of a permission may have a rank hold that much of it.
#[must_use]
pub const fn may_pass_on(own: Grant, value: i32) -> bool {
    value == 0 || matches!(own, Grant::Held) || matches!((own, value), (Grant::InOwnRooms, 2))
}

/// The tags of a room, each of them once, or `None` when one of them cannot be one.
#[must_use]
pub fn tags(tags: &[String]) -> Option<Vec<String>> {
    /// How long one may be.
    const LONGEST: usize = 15;
    let mut each: Vec<String> = Vec::new();
    for tag in tags.iter().map(|tag| normal(tag)) {
        if !fits(tag, LONGEST) || tag.contains(';') {
            return None;
        }
        if !tag.is_empty() && !each.iter().any(|other| other == tag) {
            each.push(tag.to_owned());
        }
    }
    Some(each)
}

/// Everything the window shows of somebody.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Citizen {
    /// Which user.
    pub id: i32,
    /// What they are called.
    pub name: String,
    /// Their motto.
    pub motto: String,
    /// What they look like.
    pub figure: String,
    /// Their rank.
    pub rank: i32,
    /// Whether they are in the hotel.
    pub is_here: bool,
    /// When they were last seen, in seconds since 1970.
    pub last_here: i64,
    /// Their credits, duckets and diamonds.
    pub money: [i32; 3],
    /// Their mail address.
    pub mail: String,
    /// The address they were at last.
    pub address: String,
    /// Whether they are banned.
    pub is_banned: bool,
    /// Until when they are muted, in seconds since 1970.
    pub muted_until: i64,
    /// Whether they may trade.
    pub may_trade: bool,
    /// Until when they may not at the longest, in seconds since 1970.
    pub trade_locked_until: i64,
    /// When they first came, in seconds since 1970.
    pub joined: i64,
    /// Their achievement points.
    pub achievement_score: i32,
    /// How many friends they have.
    pub friends: i32,
    /// How many groups they are in.
    pub guilds: i32,
    /// The badges they wear, and where.
    pub badges: Vec<(i32, String)>,
}

/// A room, and what the window shows of it besides.
#[derive(Debug, Clone)]
pub struct Premises {
    /// The room.
    pub room: RoomRecord,
    /// When it was made, in seconds since 1970.
    pub made: i64,
}

/// How a room is right now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Bustle {
    /// How many people are in it.
    pub people: i32,
    /// Whether nobody may say anything in it.
    pub is_muted: bool,
}

/// How much there is of everything in the hotel.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tallies {
    /// How many users.
    pub users: i32,
    /// How many rooms.
    pub rooms: i32,
    /// How many calls for help nobody is done with.
    pub tickets: i32,
    /// How many bans in the last day.
    pub bans: i32,
}

/// What something was done to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// To somebody.
    User(i32),
    /// To a room.
    Room(i32),
    /// To the hotel, or to one of its ranks.
    Hotel(i32),
}

impl Target {
    /// What the log calls it, and its number.
    #[must_use]
    pub const fn name(self) -> (&'static str, i32) {
        match self {
            Self::User(user) => ("user", user),
            Self::Room(room) => ("room", room),
            Self::Hotel(number) => ("hotel", number),
        }
    }
}

/// Something staff have done, as it is in the log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LogLine {
    /// Its number.
    pub id: i32,
    /// What.
    pub deed: Deed,
    /// Whether it worked.
    pub is_done: bool,
}

/// What somebody at an address has just done from the window, for the log.
#[must_use]
pub fn deed(
    staff: (i32, String),
    address: &str,
    (action, target, label): (&str, Target, &str),
    detail: &str,
    at: i64,
) -> Deed {
    let (target, id) = target.name();
    let detail = match (detail.is_empty(), address.is_empty()) {
        (_, true) => detail.to_owned(),
        (true, false) => format!("ip={address}"),
        (false, false) => format!("{detail} ip={address}"),
    };
    Deed {
        staff,
        action: action.to_owned(),
        target: target.to_owned(),
        id,
        label: cut(label, LABEL),
        detail: cut(&detail, DETAIL),
        at,
    }
}

#[cfg(test)]
mod tests {
    use super::{Target, deed, masked_address, masked_mail, may_pass_on, on_one_line};
    use super::{seconds, tags};
    use crate::account::Grant;

    #[test]
    fn half_of_an_address_is_shown() {
        for (address, shown) in [
            ("10.1.2.3", "10.1.x.x"),
            ("2001:db8::1", "2001:db8:x"),
            ("::1", "::x"),
            ("::", "x"),
            ("localhost", "x"),
            ("10.1.2", "x"),
            (" ", ""),
        ] {
            assert_eq!(masked_address(address), shown, "{address}");
        }
    }

    #[test]
    fn a_letter_of_a_mail_address_is_shown() {
        for (mail, shown) in [
            ("ada@hotel.nl", "a***@hotel.nl"),
            ("@hotel.nl", "x"),
            ("nobody", "x"),
            ("", ""),
        ] {
            assert_eq!(masked_mail(mail), shown, "{mail}");
        }
    }

    #[test]
    fn the_log_says_from_where_something_was_done() {
        let line = |detail: &str| {
            let what = ("user.kick", Target::User(7), "");
            deed((1, "Ada".to_owned()), "10.0.0.1", what, detail, 5).detail
        };
        assert_eq!(line(""), "ip=10.0.0.1");
        assert_eq!(line("reason=x"), "reason=x ip=10.0.0.1");
        assert_eq!(line(&"a".repeat(600)).len(), 500);
        assert_eq!(on_one_line(" a\r\nb\tc "), "a  b c");
    }

    #[test]
    fn nobody_passes_on_more_than_they_have() {
        assert!(may_pass_on(Grant::Denied, 0));
        assert!(!may_pass_on(Grant::Denied, 1));
        assert!(may_pass_on(Grant::Held, 2));
        assert!(may_pass_on(Grant::InOwnRooms, 2));
        assert!(!may_pass_on(Grant::InOwnRooms, 1));
    }

    #[test]
    fn a_tag_counts_once_and_has_to_be_one() {
        let of = |each: &[&str]| tags(&each.iter().map(ToString::to_string).collect::<Vec<_>>());
        assert_eq!(of(&["a", " a ", ""]), Some(vec!["a".to_owned()]));
        assert_eq!(of(&["a;b"]), None);
        assert_eq!(of(&["sixteen-letters!"]), None);
    }

    #[test]
    fn what_is_too_long_to_count_is_as_long_as_can_be() {
        assert_eq!(seconds(2, 3600), 7200);
        assert_eq!(seconds(i32::MAX, 3600), i32::MAX);
        assert_eq!(seconds(-1, 60), 0);
    }
}
