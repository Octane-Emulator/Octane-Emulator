//! The hotel's side of its rooms: how they are kept, who gets into them, and what a client is told
//! before it is in one.
//!
//! What goes on inside is [`polaris_game::Room`]'s.

pub mod drawing;
pub mod estate;
pub mod line;
pub mod packet;
pub mod redrawing;
pub mod regime;
pub mod replica;
pub mod settings;

pub(crate) mod door;
pub(crate) mod occupant;
mod record;
mod standing;
pub(crate) mod table;

pub use record::{Access, Chat, Idling, Model, Moderation, Papers, RoomGroup, RoomRecord, Surface};
pub use standing::{GroupRank, Standing};
