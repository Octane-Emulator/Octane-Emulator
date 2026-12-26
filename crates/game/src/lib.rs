//! The room: its floor, who walks on it, and the room itself, running.
//!
//! Each of the three stands on the one before it:
//!
//! - [`floor`] is the squares, read from the model a hotel stores.
//! - [`walking`] is units, and the way they find across the floor.
//! - [`room`] puts people on it, runs them a cycle at a time, and tells their clients.
//!
//! # What the floor does not carry
//!
//! The reference implementation's tiles have fields for a pathfinder's working state, from an
//! earlier search that wrote on the tiles it walked over. Here that state belongs to the [`Search`],
//! which borrows the floor to read and cannot write to it.

#![forbid(unsafe_code)]

pub mod floor;
pub mod room;
pub mod walking;

pub use floor::{Direction, Layout, LayoutError, Position, Tile, TileState};
pub use room::{
    Arrival, Client, Command, Departure, IdleChoice, IdleRules, Profile, Rights, Room, Settings,
    VisitId,
};
pub use walking::{Ending, Floor, Grid, Occupied, Pace, Rules, Search, Status, StatusRecord, Unit};
