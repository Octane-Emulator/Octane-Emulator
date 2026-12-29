//! What people type with a colon in front.
//!
//! `:sit` is said in the chat bar like anything else, and is no more than a line until somebody
//! recognises it. The [`Vocabulary`] does: it knows by which words each [`Instruction`] goes in this
//! hotel, which has its own in its texts. [`Typed`] takes the line apart.
//!
//! Nothing in here carries anything out. That is for the [hotel](crate::hotel) to do, which knows
//! who is where.

pub mod packet;

mod about;
mod closing;
mod coordinates;
mod dictation;
mod instruction;
mod listing;
mod pet_info;
pub(crate) mod table;
mod typed;
mod vocabulary;

pub use about::{Statistics, about, credits, for_the_house};
pub use closing::Closing;
pub use coordinates::Words;
pub use instruction::{Instruction, Verb};
pub use listing::describe;
pub use pet_info::PetInfo;
pub use typed::{Typed, mute_seconds};
pub use vocabulary::Vocabulary;

/// Something somebody has typed and the hotel has tried to do, for the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Who typed it.
    pub user: i32,
    /// What the log calls it.
    pub command: &'static str,
    /// What they typed, without the colon.
    pub line: String,
    /// Whether it was done.
    pub is_done: bool,
    /// When, in seconds since 1970.
    pub at: i64,
}
