//! The room: its floor, and what stands on it.
//!
//! - [`direction`] is the eight ways a unit or an item can face.
//! - [`height`] is how a tile's stacking height reaches the client.
//! - [`tile`] is one square of floor.
//! - [`layout`] reads a room's model into a floor.
//!
//! # What is deliberately not here
//!
//! The reference implementation keeps a pathfinder's working state on the tiles it walks over —
//! the cost so far, the guess at the cost remaining, which tile it came from. That is per-search
//! state living on shared data: two searches in one room at once write over each other, and the
//! only thing keeping them apart is that the room cycle happens to run them one at a time. A search
//! here will carry its own working state, so the floor it reads is a floor it cannot write to.

#![forbid(unsafe_code)]

pub mod direction;
pub mod height;
pub mod layout;
pub mod tile;

pub use direction::Direction;
pub use layout::{Layout, LayoutError};
pub use tile::{Position, Tile, TileState};
