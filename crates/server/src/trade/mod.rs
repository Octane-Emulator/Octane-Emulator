//! Two people in a room who swap furniture.
//!
//! What either offers stays theirs, and is written down nowhere, until both have accepted what is on
//! the table and have both said so once more. Then it all changes hands in one step, or none of it.

pub mod packet;
pub(crate) mod table;

use std::net::IpAddr;
use std::time::{Duration, Instant};

use octane_game::{Item, ItemId, VisitId};
use octane_protocol::Packet;

use crate::furniture::Article;
use crate::purse::Booking;

/// How many things somebody can offer at once.
pub const MOST_OFFERED: usize = 1500;

/// How the hotel has people trade.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a setting of its own"
)]
pub struct TradeCare {
    /// Whether anybody may, but for those who always do.
    pub is_open: bool,
    /// Whether it is written down who has traded what.
    pub is_logged: bool,
    /// Whether furniture that stands for credits becomes credits when it is traded.
    pub pays_out_credits: bool,
    /// Whether somebody cannot be asked to trade by those they have blocked.
    pub minds_blocks: bool,
    /// How long after they last did, or came in, somebody has to wait before they begin a trade.
    pub pause: Duration,
}

impl Default for TradeCare {
    fn default() -> Self {
        Self {
            is_open: false,
            is_logged: false,
            pays_out_credits: false,
            minds_blocks: false,
            pause: Duration::from_secs(10),
        }
    }
}

/// Why somebody cannot begin a trade, as the client numbers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Obstacle {
    /// Nobody in the hotel can.
    HotelForbids = 1,
    /// They may not.
    NotAllowed = 2,
    /// The other may not, or does not want it with them.
    OtherNotAllowed = 4,
    /// Nobody can in this room.
    RoomForbids = 6,
    /// They are trading already.
    Busy = 7,
    /// The other is.
    OtherBusy = 8,
}

/// Something that is offered.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    /// What.
    pub item: Item,
    /// How the shop has it.
    pub article: Article,
    /// How many credits it becomes when it changes hands. Zero is none: it stays what it is.
    pub credits: i32,
}

/// One of the two.
#[derive(Debug, Clone, PartialEq)]
pub struct Side {
    /// Which user they are.
    pub user: i32,
    /// As what the room knows them.
    pub visit: VisitId,
    /// The number they go by in the room.
    pub unit: i32,
    /// What they offer, in the order they put it down.
    pub offers: Vec<Offer>,
    /// Whether they accept what is on the table.
    pub has_accepted: bool,
    /// Whether they have said so once more.
    pub has_confirmed: bool,
}

impl Side {
    /// Somebody who has just begun.
    #[must_use]
    pub const fn new(user: i32, visit: VisitId, unit: i32) -> Self {
        Self {
            user,
            visit,
            unit,
            offers: Vec::new(),
            has_accepted: false,
            has_confirmed: false,
        }
    }

    /// Whether they offer this.
    #[must_use]
    pub fn offers(&self, item: ItemId) -> bool {
        self.offers.iter().any(|offer| offer.item.id == item)
    }

    /// How many credits the other gets for what they offer, or `None` when it is too many to have.
    #[must_use]
    pub fn credits(&self) -> Option<i32> {
        let mut credits = self.offers.iter().map(|offer| offer.credits);
        credits.try_fold(0_i32, i32::checked_add)
    }
}

/// Two people who trade.
#[derive(Debug, Clone, PartialEq)]
pub struct Trade {
    /// The room they are in.
    pub room: i32,
    /// Whoever began it, and the other.
    pub sides: [Side; 2],
    /// Whether it is settled between them, and the database is at it. Nothing about it changes then.
    pub is_settled: bool,
}

impl Trade {
    /// Whichever of the two is this user.
    #[must_use]
    pub fn side(&self, user: i32) -> Option<&Side> {
        self.sides.iter().find(|side| side.user == user)
    }

    /// The same, to change something about them.
    pub fn side_mut(&mut self, user: i32) -> Option<&mut Side> {
        self.sides.iter_mut().find(|side| side.user == user)
    }

    /// What is on the table has changed, so nobody has said yes to it.
    pub fn reconsider(&mut self) {
        self.ask_again();
        for side in &mut self.sides {
            side.has_accepted = false;
        }
    }

    /// Whoever has said yes for good has to do so once more.
    pub fn ask_again(&mut self) {
        for side in &mut self.sides {
            side.has_confirmed = false;
        }
    }
}

/// How long what is told to somebody may wait before it is on its line.
const ON_ITS_WAY: Duration = Duration::from_secs(1);

/// How a trade has ended, for somebody who may not have heard it: a line can be dead for a while before anybody knows.
#[derive(Debug, Clone)]
pub(crate) struct Ending {
    /// What they were told.
    pub(crate) said: Packet,
    /// When that was, the last time.
    told_at: Instant,
}

impl Ending {
    /// They are told this now.
    pub(crate) const fn told(said: Packet, now: Instant) -> Self {
        Self { said, told_at: now }
    }

    /// Whether they have heard it, now that their client has answered something it was asked this long ago. What is told
    /// to a client comes in the order it was told in.
    pub(crate) fn is_heard(&self, now: Instant, round_trip: Duration) -> bool {
        let since = now.saturating_duration_since(self.told_at);
        since >= round_trip.saturating_add(ON_ITS_WAY)
    }
}

/// One of the two, as the database has to know them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Party {
    /// Which user they are.
    pub user: i32,
    /// Where they are connected from.
    pub address: IpAddr,
    /// What they give, and how many credits each is that is to become credits.
    pub gives: Vec<(i32, i32)>,
    /// How many credits they get.
    pub credits: i32,
}

/// What changes hands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deal {
    /// The two.
    pub parties: [Party; 2],
    /// When it was, if it is to be written down, in seconds since 1970.
    pub logged_at: Option<i64>,
}

impl Deal {
    /// What each gets in credits, if they do.
    #[must_use]
    pub fn bookings(&self, log: u64) -> Vec<Booking> {
        let [one, two] = &self.parties;
        [(one, two), (two, one)]
            .into_iter()
            .filter(|(to, _)| to.credits > 0)
            .map(|(to, from)| Booking::for_trade(to.user, from.user, to.credits, log))
            .collect()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::{Duration, Ending, Instant, packet};

    #[test]
    fn an_ending_is_heard_once_something_asked_after_it_is_answered() {
        let secs = Duration::from_secs;
        let told_at = Instant::now();
        let ending = Ending::told(packet::window_closed().unwrap(), told_at);
        let answered_at = told_at + secs(20);
        // It was asked before they were told, or so soon after that the two may have crossed.
        assert!(!ending.is_heard(answered_at, secs(25)));
        assert!(!ending.is_heard(answered_at, secs(20)));
        assert!(ending.is_heard(answered_at, secs(5)));
    }
}
