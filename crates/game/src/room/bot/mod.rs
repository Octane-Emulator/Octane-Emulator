//! Bots: figures people put in their rooms, who stand about, stroll and say their lines.
//!
//! A [`Bot`] is what the hotel knows of one, wherever it is. In a room it has a unit like anybody
//! else's: it walks, sits down on chairs, is in the way, and people look at it when it speaks. It has
//! no client, holds no rights, and never falls asleep.
//!
//! # Trades
//!
//! What sets one bot apart from another is its [`Trade`]. A barkeeper hears when somebody near it
//! asks for something it [serves](Serving), and brings it to them. A doorman tells the owner of the
//! room who has called while they were away, once they say they want to know; the room does not know
//! itself, and asks the hotel with [`BotEntry::OwnerIsHere`]. Frank serves like a barkeeper, and has
//! [manners](Manners) besides.
//!
//! # Who may do what
//!
//! Whoever runs the room puts bots down, and teaches them. A bot that is moved needs somebody with
//! rights, and one that is taken out the owner of the room; people may always move and take their own.

mod escort;
mod keeping;
mod resident;
mod service;
mod speech;

use std::fmt;

pub use escort::Manners;
pub use speech::Phrases;
pub(super) use speech::Utterance;

pub(super) use resident::Resident;

use super::command::BotRule;
use super::profile::Gender;
use super::visitor::VisitId;
use crate::floor::{Direction, Position};
use crate::furniture::Owner;

/// A bot, by its number in the hotel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BotId(i32);

impl BotId {
    /// The bot with this number.
    #[must_use]
    pub const fn new(id: i32) -> Self {
        Self(id)
    }

    /// The number.
    #[must_use]
    pub const fn get(self) -> i32 {
        self.0
    }

    /// Whether it is only there to see how much a room can carry. Nothing in the database has its number.
    #[must_use]
    pub const fn is_passing(self) -> bool {
        self.0 >= Self::FIRST_PASSING
    }

    /// The first of the numbers of those.
    const FIRST_PASSING: i32 = i32::MAX - 10_000_000;

    /// The number the clients know it by once it is in a room: people and bots share one row of
    /// numbers there, and a bot's are below zero.
    #[must_use]
    pub const fn in_room(self) -> i32 {
        self.0.wrapping_neg()
    }
}

impl fmt::Display for BotId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A bot, wherever it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bot {
    /// Which one it is.
    pub id: BotId,
    /// What it is called.
    pub name: String,
    /// What it has to say about itself.
    pub motto: String,
    /// What it looks like.
    pub figure: String,
    /// Whether it is dressed as a man or a woman.
    pub gender: Gender,
    /// Whose it is.
    pub owner: Owner,
    /// What it does for a living.
    pub trade: Trade,
    /// What it dances, by the client's number. Zero is nothing.
    pub dance: i32,
    /// The effect that is its own, by the client's number. Zero is none. In a room it may be wearing another for a while.
    pub effect: i32,
    /// The speech bubble it talks in, by its number.
    pub bubble: i32,
    /// Whether it strolls about, and walks over to those it serves.
    pub roams: bool,
    /// What it says of its own accord.
    pub patter: Patter,
}

/// What a bot does besides standing about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Trade {
    /// Nothing.
    #[default]
    None,
    /// Brings people what they ask for.
    Barkeeper,
    /// Tells the owner of the room who has called.
    Doorman,
    /// Brings people what they ask for, answers them and shows them out: Frank.
    Escort,
}

/// What a bot says of its own accord.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Patter {
    /// The lines.
    pub lines: Vec<String>,
    /// Whether it says them at all.
    pub is_spoken: bool,
    /// Whether it says them in any order, and not one after the other.
    pub is_shuffled: bool,
    /// How many seconds it waits before each.
    pub every: u32,
}

/// A bot in a room, and where in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Lodger {
    /// The bot, dancing and wearing what it does there.
    pub bot: Bot,
    /// The square it is on.
    pub position: Position,
    /// How high it stands.
    pub height: f64,
    /// Which way it faces.
    pub facing: Direction,
}

/// What holds for the bots of a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotRules {
    /// How many there may be in the room.
    pub limit: usize,
    /// Whether they may walk. Where they may not, pets do nothing at all.
    pub may_walk: bool,
    /// How many squares they stroll from where they were put, or `None` for anywhere.
    pub stroll: Option<u16>,
    /// Whether the menu of a bot opens again for whoever has dressed it, sent it strolling or had it
    /// dance, so that they can go on.
    pub reopens_menu: bool,
    /// What a bot may say when it is put down.
    pub greetings: Vec<String>,
    /// How barkeepers go about their work.
    pub serving: Serving,
    /// What bots say and look for in what they are to say, in the words of the hotel.
    pub phrases: Phrases,
}

impl BotRules {
    /// Has something go differently from now on.
    pub(super) fn follow(&mut self, rule: BotRule) {
        match rule {
            BotRule::MayWalk(may_walk) => self.may_walk = may_walk,
            BotRule::Serve(menu, manners) => {
                self.serving.menu = menu;
                self.serving.manners = manners;
            }
        }
    }
}

impl Default for BotRules {
    fn default() -> Self {
        Self {
            limit: 10,
            may_walk: true,
            stroll: Some(5),
            reopens_menu: true,
            greetings: Vec::new(),
            serving: Serving::default(),
            phrases: Phrases::default(),
        }
    }
}

/// What barkeepers have, and how far they go to bring it. Distances are in squares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Serving {
    /// What people may ask for, and what they are given: the first of these words in what somebody
    /// says decides.
    pub menu: std::sync::Arc<[Serve]>,
    /// What Frank says besides.
    pub manners: std::sync::Arc<Manners>,
    /// How far off a barkeeper still hears somebody ask.
    pub hears: i32,
    /// How far off it may hand something over without having got there: when there is no way, or it is
    /// not one to walk.
    pub hands_over: i32,
    /// How near it walks before it hands something over.
    pub reaches: i32,
}

impl Default for Serving {
    fn default() -> Self {
        Self {
            menu: std::sync::Arc::default(),
            manners: std::sync::Arc::default(),
            hears: 5,
            hands_over: 8,
            reaches: 3,
        }
    }
}

/// Something a barkeeper has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Serve {
    /// The word for it, in small letters.
    pub word: String,
    /// What is put in people's hands, by the client's number.
    pub item: i32,
}

/// What a bot is taught by whoever runs the room it is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lesson {
    /// To look like whoever teaches it, down to the effect they wear.
    Look,
    /// To say this, and when.
    Patter(Patter),
    /// To stroll about, or to stay where it is if it does already.
    Roam,
    /// The next dance there is, or to stand still after the last.
    Dance,
    /// To go by this name.
    Name(String),
    /// To have this to say about itself.
    Motto(String),
    /// To face a quarter further round.
    Turn,
}

/// What a doorman tells the owner of the room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Briefing {
    /// What it says when they come in.
    pub greeting: String,
    /// What it has to tell, if anybody has called.
    pub account: Option<Account>,
}

/// What a doorman tells the owner once they want to hear it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// What they say to hear it, whether in capitals or not.
    pub password: String,
    /// What it tells them.
    pub text: String,
}

/// Something that happened to a bot, for the hotel to write down or see to.
#[derive(Debug, Clone, PartialEq)]
pub enum BotEntry {
    /// It was put in the room by whom.
    MovedIn(VisitId, Box<Lodger>),
    /// It could not be put in the room by whom, and stays where it was.
    Refused(VisitId, BotId),
    /// Something about it has changed.
    Changed(Box<Lodger>),
    /// It was taken out of the room, and is back with its owner. Nobody can tell where it was.
    MovedOut(Box<Bot>),
    /// It could not be taken out by whom: it is theirs, and they have as many as they may keep.
    Kept(VisitId),
    /// The owner of the room is here, and there is a doorman who has not told them yet who has
    /// called. It waits for its [`Briefing`].
    OwnerIsHere(VisitId),
}
