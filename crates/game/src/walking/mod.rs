//! Getting from one square to another.
//!
//! - [`rules`] is how a room lets its units walk.
//! - [`grid`] is the floor as somebody walking sees it, with everybody in the way.
//! - [`search`] finds the way.
//! - [`surface`] is what there is on a square to stand, sit or lie on.
//! - [`status`] is what a unit is seen doing, by the names the client has for it.
//! - [`mod@unit`] takes the way, a step a cycle.

pub mod grid;
pub mod rules;
pub mod search;
pub mod status;
pub mod surface;
pub mod unit;

pub use grid::{Grid, Occupied};
pub use rules::Rules;
pub use search::{Ending, Search};
pub use status::Status;
pub use surface::{Cover, Rest, Seat, Surface};
pub(crate) use unit::IN_THE_SADDLE;
pub use unit::{Bond, Pace, StatusRecord, Unit};
