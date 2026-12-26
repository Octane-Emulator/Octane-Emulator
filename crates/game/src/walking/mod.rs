//! Getting from one square to another.
//!
//! - [`rules`] is how a room lets its units walk.
//! - [`grid`] is the floor as somebody walking sees it, with everybody in the way.
//! - [`search`] finds the way.
//! - [`status`] is what a unit is seen doing, by the names the client has for it.
//! - [`mod@unit`] takes the way, a step a cycle.

pub mod grid;
pub mod rules;
pub mod search;
pub mod status;
pub mod unit;

pub use grid::{Floor, Grid, Occupied};
pub use rules::Rules;
pub use search::{Ending, Search};
pub use status::Status;
pub use unit::{Pace, StatusRecord, Unit};
