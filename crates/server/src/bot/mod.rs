//! The hotel's side of its bots: whose they are, what may be made of them, and how they are kept in
//! the database.
//!
//! What a bot does is [the room's](polaris_game::room::bot), for as long as the room is open. Like a
//! piece of furniture, a bot is always in exactly one place: in a room, or with its owner.

pub mod packet;

mod manners;
mod patter;
pub(crate) mod table;

use polaris_game::room::bot::Serving;

use crate::date::DateFormat;
pub use manners::manners;
pub use patter::{PatterLimits, read_patter};

/// The hotel's rules for bots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotCare {
    /// How many there may be in a room.
    pub per_room: usize,
    /// How many somebody may keep who takes one out of a room.
    pub per_person: usize,
    /// How long a name may be, in the client's way of counting.
    pub name_length: usize,
    /// How long a motto may be, counted likewise.
    pub motto_length: usize,
    /// What a bot may be taught to say.
    pub patter: PatterLimits,
    /// How many squares they stroll from where they were put, or `None` for anywhere.
    pub stroll: Option<u16>,
    /// Whether the menu of a bot opens again for whoever has just used it.
    pub reopens_menu: bool,
    /// What a bot may say when it is put down.
    pub greetings: Vec<String>,
    /// How far barkeepers go. What they have is not a setting.
    pub serving: Serving,
    /// How a doorman says when somebody has called.
    pub dates: DateFormat,
}

/// Somebody who has been in a room, for a doorman to tell its owner of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visitor {
    /// What they are called.
    pub name: String,
    /// When they last came, in seconds since 1970.
    pub at: i64,
}
