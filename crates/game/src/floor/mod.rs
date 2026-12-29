//! The floor of a room: its squares, and how they are read from the hotel's models.
//!
//! - [`direction`] is the eight ways a unit or an item can face.
//! - [`height`] is how heights reach the client.
//! - [`tile`] is one square.
//! - [`layout`] reads a room's model into a floor.

pub mod direction;
pub mod height;
pub mod layout;
pub mod tile;

pub use direction::Direction;
pub use layout::{Layout, LayoutError};
pub use tile::{Position, Tells, Tile, TileState};
