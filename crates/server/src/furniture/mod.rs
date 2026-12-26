//! The hotel's side of its furniture: what there is to have, what people have of it, and how both are
//! kept in the database.
//!
//! What stands in a room is [`polaris_game::Room`]'s for as long as the room is open. A copy is
//! always in exactly one place: in a room, or in its owner's inventory.

pub mod packet;

mod catalogue;
mod category;
mod inventory;
pub(crate) mod table;

pub use catalogue::{Article, Catalogue, Place, StoredItem};
pub use category::Category;
pub(crate) use inventory::Inventory;
