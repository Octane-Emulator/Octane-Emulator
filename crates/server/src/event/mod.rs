//! Events in rooms, which somebody pays for: everybody finds the room in the navigator while there is one, and whoever is in
//! it sees what is on.
//!
//! The emulator calls them promotions, and its shop room ads.

pub mod packet;
pub mod records;
pub(crate) mod table;

use crate::purse::{Booked, Currency};
use crate::room::{RoomRecord, Standing};
use crate::shop::NewBadge;
use polaris_game::Rights;

/// How long an event is on for what it costs, in seconds.
pub const LASTS: i64 = 7200;
/// How long what somebody calls one is at most.
pub const LONGEST_TITLE: usize = 25;
/// How long what they say of it is.
pub const LONGEST_TEXT: usize = 100;
/// The same for a website.
pub const LONGEST_FROM_SITE: usize = 64;
/// How many times that a website can have one last.
pub const MOST_TIMES: i32 = 12;
/// How the page of the shop is laid out that they are sold on.
pub const LAYOUT: &str = "roomads";

/// How events are gone about in a hotel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventCare {
    /// The badge that whoever has one gets.
    pub badge: String,
    /// Whether friends hear of it.
    pub tells_friends: bool,
}

/// What is on in a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomEvent {
    /// What it is called.
    pub title: String,
    /// What is said of it.
    pub text: String,
    /// When it began, in seconds since 1970.
    pub since: i64,
    /// When it ends.
    pub until: i64,
    /// Which kind of event it is.
    pub category: i32,
}

impl RoomEvent {
    /// Whether it is on.
    #[must_use]
    pub const fn is_on(&self, now: i64) -> bool {
        self.until > now
    }
}

/// Somebody wants there to be an event in a room, or for the one that is on to go on for longer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hosting {
    /// Who.
    pub user: i32,
    /// Where.
    pub room: i32,
    /// What it is to be called.
    pub title: String,
    /// What is to be said of it.
    pub text: String,
    /// Which kind it is.
    pub category: i32,
    /// For how long, in seconds.
    pub lasts: i64,
    /// What it costs in credits.
    pub credits: i32,
    /// What it costs besides.
    pub points: i32,
    /// What the points are of.
    pub currency: Currency,
    /// The badge that they get, unless they have it.
    pub badge: Option<String>,
}

/// What came of that.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hosted {
    /// It is on.
    Done {
        /// What is on now.
        event: RoomEvent,
        /// Whether there was none before.
        is_new: bool,
        /// What they paid.
        paid: Vec<(Currency, i32, Booked)>,
        /// The badge, if they did not have it.
        badge: Option<NewBadge>,
    },
    /// They cannot pay for it.
    TooPoor,
}

/// Something about events that somebody asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wish {
    /// The page of the shop.
    pub page: i32,
    /// What is bought on it.
    pub offer: i32,
    /// Where it is to be.
    pub room: i32,
    /// What it is to be called.
    pub title: String,
    /// What is to be said of it.
    pub text: String,
    /// Which kind it is.
    pub category: i32,
}

/// Whether somebody may have an event in a room. In one that they are in, whoever may build in it may.
#[must_use]
pub fn may_host(room: &RoomRecord, standing: Standing, rights: Rights, is_inside: bool) -> bool {
    match rights {
        Rights::None => false,
        Rights::GroupMember => is_inside || standing.has_rights,
        Rights::Given | Rights::GroupAdmin | Rights::Owner => room.id > 0,
    }
}

/// Whether somebody may change or end the event in a room.
#[must_use]
pub const fn may_change(standing: Standing, rights: Rights, is_inside: bool) -> bool {
    match rights {
        Rights::Owner => true,
        Rights::GroupAdmin => is_inside || standing.has_rights,
        Rights::None | Rights::Given | Rights::GroupMember => standing.has_rights,
    }
}

/// What a text is changed to, as somebody has sent it: the client sends back what it was shown, which may be longer than
/// what somebody may write.
#[must_use]
pub fn changed(sent: &str, was: &str, most: usize) -> String {
    let sent = crate::navigator::trim(sent);
    if sent == crate::navigator::trim(was) {
        was.to_owned()
    } else {
        crate::navigator::cut(sent, most).to_owned()
    }
}

/// What an event is called from now on. What somebody leaves empty stays as it was.
#[must_use]
pub fn renamed(sent: &str, was: &str) -> String {
    let title = changed(sent, was, LONGEST_TITLE);
    if crate::soundboard::folder::is_blank(&title) {
        was.to_owned()
    } else {
        title
    }
}

#[cfg(test)]
mod tests {
    use super::{changed, may_change, may_host};
    use crate::room::Standing;
    use crate::sample;
    use polaris_game::Rights;

    #[test]
    fn what_was_there_before_may_be_longer_than_what_is_written() {
        assert_eq!(changed(" a long one ", "a long one", 3), "a long one");
        assert_eq!(changed(" another one", "a long one", 3), "ano");
        assert_eq!(changed("  ", "a long one", 3), "");
    }

    #[test]
    fn whoever_only_builds_neither_ends_an_event_nor_has_one_from_outside() {
        let room = sample::room(1);
        let stranger = Standing::default();
        let builder = Rights::GroupMember;
        assert!(may_host(&room, stranger, builder, true));
        assert!(!may_host(&room, stranger, builder, false));
        assert!(!may_change(stranger, builder, true));
        assert!(may_host(&room, stranger, Rights::GroupAdmin, false));
        assert!(!may_change(stranger, Rights::GroupAdmin, false));
        assert!(may_change(stranger, Rights::GroupAdmin, true));
    }
}
