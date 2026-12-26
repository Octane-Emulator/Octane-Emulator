//! The room: its floor, and what stands on it.
//!
//! - [`direction`] is the eight ways a unit or an item can face.
//! - [`height`] is how a tile's stacking height reaches the client.
//! - [`tile`] is one square of floor.
//! - [`layout`] reads a room's model into a floor.
//! - [`path`] finds the way from one square to another.
//! - [`status`] is what a unit is seen doing, by the names the client has for it.
//! - [`mod@unit`] is somebody in the room: where they are, where they are going, and the step they take
//!   each cycle.
//!
//! # What the floor does not carry
//!
//! The reference implementation's tiles have fields for a pathfinder's working state, from an
//! earlier search that wrote on the tiles it walked over. Here that state belongs to the [`Search`],
//! which borrows the floor to read and cannot write to it.

#![forbid(unsafe_code)]

pub mod direction;
pub mod height;
pub mod layout;
pub mod path;
pub mod status;
pub mod tile;
pub mod unit;

pub use direction::Direction;
pub use layout::{Layout, LayoutError};
pub use path::{Ending, Floor, Grid, Occupied, Rules, Search};
pub use status::Status;
pub use tile::{Position, Tile, TileState};
pub use unit::{Pace, StatusRecord, Unit};
