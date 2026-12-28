//! The effects people have, to wear whenever they like.

mod closet;
pub mod packet;
pub(crate) mod table;

pub use closet::{Closet, Owned};
pub use table::{Gift, Given};
