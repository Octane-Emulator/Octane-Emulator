//! The hotel's side of its furniture: what there is to have, what people have of it, and how both are
//! kept in the database.
//!
//! What stands in a room is [`polaris_game::Room`]'s for as long as the room is open. A copy is
//! always in exactly one place: in a room, or in its owner's inventory.

pub mod drawing;
pub mod letting;
pub mod packet;
pub mod rental;
pub mod window;

mod catalogue;
mod category;
mod make;
pub(crate) mod plants;
mod remains;
pub(crate) mod table;

pub use catalogue::{Article, Catalogue, Place, Sort, StoredItem};
pub use category::Category;
pub use make::{Make, coloured, palette};
pub use remains::{Haul, Remains};
