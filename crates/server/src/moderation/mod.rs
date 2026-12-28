//! What those who look after the hotel do: they see to calls for help, look into what people have
//! done, and warn, mute, ban or keep from trading whoever has it coming.
//!
//! - [`Handbook`] is what they go by: what may be reported, what is usually done about it, and the
//!   steps by which it gets worse for somebody who does not learn.
//! - [`Ticket`] is a call for help. The hotel has every open one at hand.
//! - [`Measure`] is what is done to somebody.
//! - [`Dossier`] and the rest is what they look up.

pub mod packet;
pub(crate) mod permits;
pub mod records;
pub(crate) mod table;

mod evidence;
mod handbook;
mod measure;
mod ticket;

pub use evidence::highlight;
pub use handbook::{Handbook, Handling, Heading, Manual, Preset, Step, Topic};
pub use measure::{Measure, Origin, Penalty, until};
pub use ticket::{Appeal, Condition, Kind, Ticket};

/// The longest message a moderator may send somebody, in the client's way of counting.
pub const LONGEST_MESSAGE: usize = 1000;

/// How the hotel is looked after.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a setting of its own, and any goes with any"
)]
pub struct WatchCare {
    /// Whether it gets worse, step by step, for whoever does not learn.
    pub has_steps: bool,
    /// Whether moderators are told when somebody asks for what their client has no button for.
    pub reports_forgery: bool,
    /// The page with the hotel's rules, or nothing.
    pub rules: String,
    /// Whether the client shows them its own page with the rules once somebody has read a warning.
    pub opens_rules: bool,
    /// Whether each thing moderators do takes a permission of its own.
    pub asks_each: bool,
    /// What the hotel calls those who come to it.
    pub what_people_are: String,
}

/// A line of chat, as it is in the log.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Line {
    /// When it was said, in seconds since 1970.
    pub at: i64,
    /// Who said it.
    pub user: i32,
    /// What they are called.
    pub name: String,
    /// What they said.
    pub text: String,
    /// Whether it is what a call for help is about.
    pub is_marked: bool,
}

/// A visit to a room, and what was said by the visitor while it lasted.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Visit {
    /// Which room.
    pub room: i32,
    /// What it is called.
    pub name: String,
    /// When they came in, in seconds since 1970.
    pub came: i64,
    /// When they left, or 0.
    pub left: i64,
    /// What they said, the last first.
    pub lines: Vec<Line>,
}

/// Whoever something is to be done to.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Subject {
    /// Which user.
    pub user: i32,
    /// What they are called.
    pub name: String,
    /// Their rank.
    pub rank: i32,
    /// The address they were at last.
    pub address: String,
    /// The machine they were on last, or nothing.
    pub machine: String,
}

/// What there is to know of somebody at a glance.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Dossier {
    /// Which user.
    pub user: i32,
    /// What they are called.
    pub name: String,
    /// What they look like.
    pub figure: String,
    /// When they first came, in seconds since 1970.
    pub joined: i64,
    /// When they were last here.
    pub last_here: i64,
    /// Whether they are here now.
    pub is_here: bool,
    /// How often they have called for help.
    pub calls: i32,
    /// How often for nothing.
    pub abusive_calls: i32,
    /// How often they were warned.
    pub cautions: i32,
    /// How often they were banned.
    pub bans: i32,
    /// How often they were kept from trading.
    pub trade_locks: i32,
    /// Until when they are, or 0.
    pub trade_locked_until: i64,
    /// When they last bought something, or 0.
    pub last_purchase: i64,
    /// How many others were banned who were on the same machine.
    pub linked_bans: i32,
    /// Their address for mail.
    pub mail: String,
    /// The number of their rank.
    pub rank: i32,
    /// When something was last done about them, or 0.
    pub last_penalty: i64,
}

/// All that is told of somebody who is asked about by name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Portrait {
    /// Which user.
    pub user: i32,
    /// What they are called.
    pub name: String,
    /// What they say of themselves.
    pub motto: String,
    /// Their rank.
    pub rank: i32,
    /// Their mail.
    pub mail: String,
    /// The address they first came from.
    pub first_address: String,
    /// The one they came from last.
    pub address: String,
    /// How many credits they have.
    pub credits: i32,
    /// What else they have: the numbers of the currencies, and how much of each.
    pub money: Vec<(i32, i32)>,
    /// How often they were banned.
    pub bans: i32,
    /// What keeps them out now, if anything does.
    pub ban: Option<Banishment>,
    /// What they came to be called of late, the last first, and when.
    pub names: Vec<(i64, String)>,
    /// Who else is from where they are, the first there was first.
    pub others: Vec<Double>,
}

/// Somebody who is from the same address as somebody else.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Double {
    /// Which user.
    pub user: i32,
    /// What they are called.
    pub name: String,
    /// When they first came, in seconds since 1970.
    pub joined: i64,
    /// When they were last here.
    pub last_here: i64,
}

/// A ban, as it is in the books.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Banishment {
    /// How far it reaches, by the name the database has for that.
    pub reach: String,
    /// Why.
    pub reason: String,
    /// Who has done it.
    pub staff: i32,
    /// When, in seconds since 1970.
    pub at: i64,
    /// Until when.
    pub until: i64,
    /// Their address.
    pub address: String,
    /// Their machine.
    pub machine: String,
    /// What it was about.
    pub topic: i32,
}

/// Which of the records on somebody are looked into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drawer {
    /// How often they were warned or muted.
    Cautions,
    /// When they were banned.
    Bans,
    /// When others on their machine were.
    LinkedBans,
    /// When they were kept from trading.
    TradeLocks,
}

impl Drawer {
    /// Its number.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Cautions => 0,
            Self::Bans => 1,
            Self::LinkedBans => 2,
            Self::TradeLocks => 3,
        }
    }

    /// The drawer of this number.
    #[must_use]
    pub const fn numbered(number: i32) -> Option<Self> {
        Some(match number {
            0 => Self::Cautions,
            1 => Self::Bans,
            2 => Self::LinkedBans,
            3 => Self::TradeLocks,
            _ => return None,
        })
    }
}

/// One of the records on somebody.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Record {
    /// When it was, in seconds since 1970, or 0 when nobody knows.
    pub at: i64,
    /// Whom it is about.
    pub name: String,
    /// Who did it, or nothing.
    pub staff: String,
    /// What was done.
    pub kind: String,
    /// Why.
    pub reason: String,
    /// When it ends, or 0 when it has no end.
    pub ends: i64,
}

/// What somebody is told of a call for help of theirs.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outcome {
    /// Its number.
    pub id: i32,
    /// When they made it, in seconds since 1970.
    pub made: i64,
    /// What they wrote.
    pub text: String,
    /// What it is about.
    pub topic: i32,
    /// Whom it is about.
    pub reported: String,
    /// When it was closed, or nothing.
    pub closed: Option<i64>,
    /// Whether something was done about whoever it is about.
    pub is_acted_on: bool,
    /// Whether that was done by the hotel itself.
    pub is_automatic: bool,
    /// Where their appeal stands: none, waiting, acted on, or not.
    pub appeal: i32,
    /// When they appealed, or 0.
    pub appealed: i64,
    /// When that was seen to, or nothing.
    pub appeal_closed: Option<i64>,
}

impl Outcome {
    /// Whether they may appeal: once, and when nothing was done.
    #[must_use]
    pub const fn may_be_appealed(&self) -> bool {
        self.appeal == 0 && self.closed.is_some() && !self.is_acted_on
    }
}

#[cfg(test)]
mod tests {
    use super::{Drawer, Outcome};

    #[test]
    fn every_drawer_has_its_number() {
        for number in 0..4 {
            assert_eq!(Drawer::numbered(number).map(Drawer::number), Some(number));
        }
        assert_eq!(Drawer::numbered(4), None);
        assert_eq!(Drawer::numbered(-1), None);
    }

    #[test]
    fn only_what_was_let_pass_can_be_appealed_and_only_once() {
        let closed = Outcome {
            closed: Some(5),
            ..Outcome::default()
        };
        assert!(closed.may_be_appealed());
        for not in [
            Outcome::default(),
            Outcome {
                is_acted_on: true,
                ..closed.clone()
            },
            Outcome {
                appeal: 1,
                ..closed
            },
        ] {
            assert!(!not.may_be_appealed());
        }
    }
}
