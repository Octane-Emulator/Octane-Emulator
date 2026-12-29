//! Groups of people, whom the emulator calls guilds: each has an owner, a badge and a room.

pub mod affairs;
pub mod badge;
pub mod forum;
pub mod invitation;
pub mod packet;
pub mod painter;
pub mod records;
pub(crate) mod table;

use forum::Rules;
use polaris_game::room::profile::Group;

use crate::account::Rank;
use crate::purse::{Booked, Currency};
use crate::room::{GroupRank, RoomGroup};

/// In how many groups somebody may be.
pub const MOST_JOINED: i32 = 100;
/// How many may be in a group.
pub const MOST_MEMBERS: i32 = 50_000;
/// How many may be waiting to be let into one.
pub const MOST_ASKING: i32 = 100;
/// How many are let in at once.
pub const MOST_LET_IN: i32 = 250;
/// How long the name of a group may be, in the units a client counts in.
const LONGEST_NAME: usize = 29;
/// How long its description may be, likewise.
const LONGEST_DESCRIPTION: usize = 254;

/// Whoever holds this runs every group.
const RUNS_ALL: &str = "acc_guild_admin";

/// Who may join a group. Large ones are what a hotel makes of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Openness {
    /// Everybody.
    #[default]
    Open,
    /// Whoever asks and is let in.
    Exclusive,
    /// Nobody.
    Closed,
    /// Everybody, and it is large.
    Large,
    /// Nobody, and it is large.
    LargeClosed,
}

impl Openness {
    /// The one that is known by this number.
    #[must_use]
    pub const fn numbered(number: i32) -> Option<Self> {
        Some(match number {
            0 => Self::Open,
            1 => Self::Exclusive,
            2 => Self::Closed,
            3 => Self::Large,
            4 => Self::LargeClosed,
            _ => return None,
        })
    }

    /// The number it is known by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Open => 0,
            Self::Exclusive => 1,
            Self::Closed => 2,
            Self::Large => 3,
            Self::LargeClosed => 4,
        }
    }

    /// Whether nobody gets in by asking.
    #[must_use]
    pub const fn is_closed(self) -> bool {
        matches!(self, Self::Closed | Self::LargeClosed)
    }
}

/// What somebody is to a group, if they are anything to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tie {
    /// It is theirs.
    Owner,
    /// They run it.
    Admin,
    /// They are in it.
    Member,
    /// They have asked to be let in.
    Asking,
    /// They may not come back.
    Blocked,
}

impl Tie {
    /// The one that is known by this number. The emulator takes those it does not know for members.
    #[must_use]
    pub const fn numbered(number: i32) -> Self {
        match number {
            0 => Self::Owner,
            1 => Self::Admin,
            3 => Self::Asking,
            4 => Self::Blocked,
            _ => Self::Member,
        }
    }

    /// The number it is known by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Owner => 0,
            Self::Admin => 1,
            Self::Member => 2,
            Self::Asking => 3,
            Self::Blocked => 4,
        }
    }

    /// Whether they run the group.
    #[must_use]
    pub const fn runs(self) -> bool {
        matches!(self, Self::Owner | Self::Admin)
    }

    /// Their place in the group, if they are in it.
    #[must_use]
    pub const fn rank(self) -> Option<GroupRank> {
        match self {
            Self::Owner => Some(GroupRank::Owner),
            Self::Admin => Some(GroupRank::Admin),
            Self::Member => Some(GroupRank::Member),
            Self::Asking | Self::Blocked => None,
        }
    }
}

/// Somebody who is something to a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// Who.
    pub user: i32,
    /// What they are called.
    pub name: String,
    /// What they look like.
    pub figure: String,
    /// Since when, in seconds since 1970.
    pub since: i64,
    /// What they are to it.
    pub tie: Tie,
}

/// A group.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Guild {
    /// Its number.
    pub id: i32,
    /// What it is called.
    pub name: String,
    /// What it says of itself.
    pub description: String,
    /// Who may join it.
    pub openness: Openness,
    /// Its room.
    pub room: i32,
    /// What that is called.
    pub room_name: String,
    /// Whose that is.
    pub room_owner: i32,
    /// Whose it is.
    pub owner: i32,
    /// What they are called.
    pub owner_name: String,
    /// Its two colours, by their numbers.
    pub colours: (i32, i32),
    /// The code of its badge.
    pub badge: String,
    /// When it was made, in seconds since 1970.
    pub made: i64,
    /// Whether its members may decorate its room.
    pub members_decorate: bool,
    /// Whether it has a forum.
    pub has_forum: bool,
    /// Who may do what there.
    pub rules: Rules,
    /// Whether its members may ask others to join while it is closed.
    pub members_invite: bool,
    /// How many are in it.
    pub members: i32,
    /// How many are waiting to be let in.
    pub asking: i32,
}

impl Guild {
    /// The group as it is shown with somebody.
    #[must_use]
    pub fn shown(&self) -> Group {
        Group {
            id: self.id,
            name: self.name.clone(),
            badge: self.badge.clone(),
            state: self.openness.number(),
        }
    }

    /// The group as its room knows it.
    #[must_use]
    pub fn of_room(&self) -> RoomGroup {
        RoomGroup {
            id: self.id,
            name: self.name.clone(),
            badge: self.badge.clone(),
            members_decorate: self.members_decorate,
        }
    }

    /// Whether somebody may do with it as its owner may.
    #[must_use]
    pub const fn is_ruled_by(&self, actor: Actor) -> bool {
        self.owner == actor.user || actor.runs_all
    }
}

/// Somebody who does something about a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Actor {
    /// Who.
    pub user: i32,
    /// Whether they run every group there is.
    pub runs_all: bool,
}

impl Actor {
    /// Somebody of this rank.
    #[must_use]
    pub fn new(user: i32, rank: &Rank) -> Self {
        Self {
            user,
            runs_all: rank.holds(RUNS_ALL),
        }
    }
}

/// A room that a group could have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// Its number.
    pub id: i32,
    /// What it is called.
    pub name: String,
    /// Whether others have rights in it, which they lose.
    pub has_right_holders: bool,
}

/// Which of those who are something to a group somebody wants to see.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leaf {
    /// The page, from 0.
    pub page: i32,
    /// Everybody in it (0), those who run it (1), those who ask to be let in (2), those who may not
    /// come back (3) or those who have been asked to join (4).
    pub level: i32,
    /// What their names have in them.
    pub query: String,
}

/// How many are on one page.
pub const PER_PAGE: i32 = 14;

/// Somebody wants a group of their own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Charter {
    /// Who.
    pub user: i32,
    /// What it is called.
    pub name: String,
    /// What it says of itself.
    pub description: String,
    /// Its room.
    pub room: i32,
    /// Its colours.
    pub colours: (i32, i32),
    /// The code of its badge.
    pub badge: String,
    /// What it costs in credits.
    pub price: i32,
    /// Whether they have locked their account against paying that.
    pub is_locked: bool,
}

/// What came of that.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Founded {
    /// There it is.
    Done {
        /// The group.
        guild: Box<Guild>,
        /// What was paid for it.
        paid: Vec<(Currency, i32, Booked)>,
        /// Who had rights in its room, and has none any more.
        dismissed: Vec<i32>,
    },
    /// There is no group, for this reason.
    Refused(Flaw),
    /// There is no group, for the room is somebody else's. It is called this.
    NotTheirs(String),
}

/// Why somebody has no group made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flaw {
    /// The room is not there.
    NoRoom,
    /// The room has a group.
    RoomIsTaken,
    /// There are no such colours.
    Colours,
    /// There is no such badge.
    Badge,
    /// They are in as many groups as somebody may be in.
    InTooMany,
    /// They have locked their account against being emptied.
    Locked,
    /// They cannot pay for it.
    TooPoor,
}

/// How the hotel goes about groups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuildCare {
    /// What one costs, in credits.
    pub price: i32,
    /// Whether only those in the club can have one made.
    pub is_for_the_club: bool,
    /// Whether every part of a badge has to be one there is.
    pub checks_badges: bool,
    /// For how many seconds a badge stays as it is once it has been changed.
    pub badge_rests: i64,
}

impl Default for GuildCare {
    fn default() -> Self {
        Self {
            price: 0,
            is_for_the_club: true,
            checks_badges: true,
            badge_rests: 3,
        }
    }
}

/// How long a text is as a client counts.
fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Whether a group may be called this.
#[must_use]
pub fn is_a_name(name: &str) -> bool {
    !name.trim().is_empty() && length(name) <= LONGEST_NAME
}

/// Whether a group may say this of itself.
#[must_use]
pub fn is_a_description(description: &str) -> bool {
    length(description) <= LONGEST_DESCRIPTION
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_something_and_not_too_long() {
        assert!(is_a_name("The Group"));
        assert!(!is_a_name("   "));
        assert!(is_a_name(&"x".repeat(29)));
        assert!(!is_a_name(&"x".repeat(30)));
        // What a client counts for two is two.
        assert!(!is_a_name(&"😀".repeat(15)));
        assert!(is_a_description(""));
        assert!(!is_a_description(&"x".repeat(255)));
    }

    #[test]
    fn everything_goes_by_its_number() {
        for number in 0..5 {
            let openness = Openness::numbered(number);
            assert_eq!(openness.map(Openness::number), Some(number));
            assert_eq!(Tie::numbered(number).number(), number);
        }
        assert_eq!(Openness::numbered(5), None);
        assert_eq!(Tie::numbered(9), Tie::Member);
    }
}
