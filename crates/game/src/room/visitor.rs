//! Somebody's visit to a room, from coming in to going out.

use std::sync::Arc;

use polaris_protocol::Packet;

use super::bearing::Bearing;
use super::building::Tools;
use super::chat::{Ears, Glance, Presence};
use super::gestures::Doings;
use super::ground::Ground;
use super::group::Keys;
use super::guise::Guise;
use super::idle::Idleness;
use super::intent::Intent;
use super::pet::Words;
use super::pocket::Pocket;
use super::profile::Profile;
use super::rights::Rights;
use super::syllabus::Headway;
use super::wired::{Ration, Taps, Understanding, View, WiredPass};
use crate::floor::Position;
use crate::furniture::ItemId;
use crate::walking::{Status, Unit};

/// One visit to one room.
///
/// Whoever sends somebody in makes one up, never the same twice. Everything asked of the room for
/// them afterwards names the visit and not the user: a request still on its way from a connection
/// that has been replaced would otherwise act on the user's new visit, and the old connection saying
/// goodbye would end it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VisitId(u64);

impl VisitId {
    /// The visit with this number.
    #[must_use]
    pub const fn new(id: u64) -> Self {
        Self(id)
    }
}

/// How a room reaches the client of somebody in it.
///
/// The room owns its client for as long as the visit lasts. It ends in one of two ways: the room says
/// why, with [`left`](Self::left), or the client is dropped without a word, because the room itself
/// is gone or was never there to come into. An implementation that has to know of every ending should
/// therefore listen for the drop as well.
pub trait Client: Send + 'static {
    /// Sends a packet, or queues it. Must not wait: the whole room does, for as long as this takes.
    fn send(&self, packet: &Packet);

    /// The visit goes on with somebody else to tell, whom this one takes the place of.
    fn give_way(&mut self, to: Self)
    where
        Self: Sized,
    {
        *self = to;
    }

    /// The visit is over.
    fn left(self, why: Departure);
}

/// Why a visit ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Departure {
    /// They were asked out by [`Command::Leave`](super::Command::Leave).
    Asked,
    /// They walked out of the door.
    Door,
    /// They did nothing for too long.
    Idle,
    /// They were told to leave.
    Kicked,
    /// A cannon went off in front of them.
    Blown,
    /// The same user came in again.
    Replaced,
    /// They could not be shown to the others, and so did not come in.
    Unpresentable,
}

impl Departure {
    /// Whether the room ended the visit of somebody who had not gone anywhere else, whose client
    /// then has to be shown the hotel view.
    #[must_use]
    pub const fn shows_hotel_view(self) -> bool {
        matches!(self, Self::Door | Self::Idle | Self::Kicked | Self::Blown)
    }
}

/// How somebody has come into a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Entrance {
    /// By the door.
    #[default]
    Door,
    /// By furniture that links rooms.
    Link,
    /// By this teleporter.
    Teleporter(ItemId),
}

/// Somebody in the room.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is true of somebody whatever the others are"
)]
#[derive(Debug)]
pub(super) struct Visitor<C> {
    pub(super) visit: VisitId,
    pub(super) profile: Profile,
    pub(super) rights: Rights,
    pub(super) presence: Presence,
    pub(super) ears: Ears,
    pub(super) client: C,
    pub(super) unit: Unit,
    pub(super) bearing: Bearing,
    pub(super) idleness: Idleness,
    pub(super) clicks: Clicks,
    /// Their own words for what pets can do.
    pub(super) words: Words,
    /// What they are on their way to do.
    pub(super) intent: Option<Intent>,
    /// Whom they are looking at for having said something.
    pub(super) glance: Option<Glance>,
    /// What opens for them that does not for everybody.
    pub(super) keys: Keys,
    /// What they may do with wired, and it with them.
    pub(super) wired: WiredPass,
    /// What they have done that wired remembers for a while.
    pub(super) doings: Doings,
    /// What has come of their last click on somebody.
    pub(super) taps: Taps,
    /// The pulse from which they may give things another colour again.
    pub(super) colours_at: u64,
    /// What their client understands of it.
    pub(super) understands: Understanding,
    /// What they have in their pocket.
    pub(super) pocket: Arc<Pocket>,
    /// When they last heard that a box could not put something down.
    pub(super) warned_at: Option<u64>,
    /// Whether they are trading with somebody.
    pub(super) is_trading: bool,
    /// What wired does with their view of the room.
    pub(super) view: View,
    /// How far they are with quests and the tasks of the day.
    pub(super) headway: Headway,
    /// How much the hotel is still to do of what boxes have had become of that.
    pub(super) expects: u32,
    /// How many of its messages they have been shown.
    pub(super) ration: Ration,
    /// How they came in.
    pub(super) by: Entrance,
    /// The last two squares they walked off, the latest last.
    pub(super) trail: [Option<Position>; 2],
    /// They are on their way through a teleporter, and walk nowhere.
    pub(super) is_travelling: bool,
    /// What they build with.
    pub(super) tools: Tools,
    /// They leap to where they click, and do not walk there.
    pub(super) leaps: bool,
    /// Until when they may say nothing in the room, in seconds since 1970.
    pub(super) muted_until: i64,
    /// The same for the whole hotel.
    pub(super) silenced_until: i64,
    /// How many cycles they have left to walk out of the door, having been told to leave.
    pub(super) cycles_to_go: Option<u32>,
    /// They have stepped onto the door, and are gone at the next cycle.
    pub(super) is_leaving: bool,
    /// How they are seen, and whom they lead.
    pub(super) guise: Guise,
}

impl<C> Visitor<C> {
    /// Has them hold these rights, which everybody sees by what they carry.
    pub(super) fn entitle(&mut self, rights: Rights) {
        self.rights = rights;
        let level = rights.level().to_string();
        self.unit.set_status(Status::FlatControl, level);
    }

    /// Whether they can be sent anywhere: they are free to walk, and not on their way out.
    pub(super) const fn may_be_sent(&self) -> bool {
        self.unit.may_walk() && self.cycles_to_go.is_none() && !self.is_travelling
    }

    /// Sends them to a square they clicked.
    pub(super) fn walk(&mut self, ground: &mut Ground, to: Position) -> Walked {
        let is_free = self.unit.may_walk() && self.cycles_to_go.is_none() && !self.is_travelling;
        if !is_free {
            return Walked::default();
        }
        if self.leaps {
            let from = (self.unit.position(), self.unit.height());
            let landed = ground.leap(&mut self.unit, to);
            return Walked {
                leapt: landed.map(|height| Leap {
                    from,
                    to: (to, height),
                }),
                ..Walked::default()
            };
        }
        if to == self.unit.position() {
            return Walked::default();
        }
        Walked {
            woke: self.idleness.stir(),
            set_off: ground.send(&mut self.unit, to),
            leapt: None,
        }
    }

    /// Whether they sit, be it on a chair or on the floor.
    pub(super) fn is_seated(&self) -> bool {
        self.unit.status(Status::Sit).is_some()
    }

    /// Whether they lie.
    pub(super) fn is_lying(&self) -> bool {
        self.unit.status(Status::Lay).is_some()
    }

    /// Lets some cycles go by for somebody who was told to leave.
    pub(super) fn hurry(&mut self, cycles: u32) {
        if let Some(left) = &mut self.cycles_to_go {
            *left = left.saturating_sub(cycles);
        }
    }

    /// Whether they can turn anywhere, for they are neither asleep nor on their way somewhere.
    pub(super) fn may_look(&self) -> bool {
        let is_moving = self.unit.is_walking() || self.unit.status(Status::Move).is_some();
        !is_moving && !self.is_lying() && !self.idleness.is_asleep() && self.unit.may_turn()
    }

    /// Turns them towards a square, if they can. Says whether they could.
    pub(super) fn look(&mut self, at: Position) -> bool {
        let can = self.may_look() && self.unit.position() != at;
        if can {
            self.unit.look_at(at);
        }
        can
    }
}

/// What came of sending somebody to a square.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Walked {
    /// They were asleep, and are not any more.
    pub(super) woke: bool,
    /// The square was a place to go to.
    pub(super) set_off: bool,
    /// They are there already, and did not walk.
    pub(super) leapt: Option<Leap>,
}

/// From where to where somebody has leapt: the squares, and how high they stand on them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Leap {
    pub(super) from: (Position, f64),
    pub(super) to: (Position, f64),
}

/// How many times somebody may send their unit somewhere in one cycle.
///
/// Every click is a search across the floor. The reference implementation allows fifteen a second,
/// which this is, a cycle being half of one.
const CLICKS_PER_CYCLE: u32 = 7;

/// Keeps somebody from having the room search for paths all day.
///
/// The last click over the limit is kept and answered at the next cycle, so a unit always ends up
/// going where it was last sent. The reference implementation keeps it too, but puts it in the place
/// of the next click, whenever that comes, and so sends the unit to the older of the two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Clicks {
    answered: u32,
    kept: Option<Position>,
}

impl Clicks {
    /// Whether to answer a click now. One that is not answered is kept.
    pub(super) const fn admit(&mut self, to: Position) -> bool {
        if self.answered >= CLICKS_PER_CYCLE {
            self.kept = Some(to);
            return false;
        }
        self.answered += 1;
        true
    }

    /// A new cycle. Gives back the click that was kept, to be answered now.
    pub(super) const fn renew(&mut self) -> Option<Position> {
        self.answered = 0;
        self.kept.take()
    }
}

#[cfg(test)]
mod tests {
    use super::{CLICKS_PER_CYCLE, Clicks};
    use crate::floor::Position;

    #[test]
    fn clicks_over_the_limit_wait_and_the_last_of_them_wins() {
        let mut clicks = Clicks::default();
        for _ in 0..CLICKS_PER_CYCLE {
            assert!(clicks.admit(Position::new(1, 1)));
        }
        assert!(!clicks.admit(Position::new(2, 2)));
        assert!(!clicks.admit(Position::new(3, 3)));

        assert_eq!(clicks.renew(), Some(Position::new(3, 3)));
        assert_eq!(clicks.renew(), None, "it is answered once");
        assert!(clicks.admit(Position::new(4, 4)));
    }
}
