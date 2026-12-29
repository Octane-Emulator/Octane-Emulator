//! Photos: what a client says there is to see, and the picture of it.
//!
//! The official client does not send a picture when somebody takes a photo. It sends a [`Scene`]: every wall, floor and
//! drawing in sight by its name, with where it is. [`Scene::draw`] makes the picture, with the drawings in [`Assets`],
//! which are the files that clients fetch themselves.
//!
//! Nothing here speaks to the network. Whoever draws hands over what can [`Fetch`] the pictures that are elsewhere.
//!
//! # Fidelity
//!
//! What is drawn is what the emulator draws, point for point, for scenes of the official client. That comes down to how
//! its drawing library rounds, which is written down where it matters: `area` for edges, `turn` for what is slanted, and
//! `ink` for what one can see through.

use std::time::Instant;

mod area;
mod assets;
pub mod bundle;
mod decode;
mod doorway;
mod draw;
mod filter;
mod ink;
mod library;
mod loader;
mod number;
mod picture;
mod place;
mod scene;
mod seal;
mod strip;
mod turn;
mod wall;

pub use assets::{Assets, Places};
pub use decode::NotAPicture;
pub use picture::Picture;
pub use scene::{Limits, NotAScene, Scene};
pub use seal::{client_clock, is_sealed, seal};
pub use strip::{NoStrip, Spot, Still, Strip};

pub(crate) use area::Area;

/// It takes longer to draw something than it may.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("it takes too long to draw it")]
pub struct Late;

/// What gets pictures that are elsewhere.
pub trait Fetch {
    /// The file at an address, unless it is not there by then or may not be asked for.
    fn fetch(&self, address: &str, until: Instant) -> Option<Vec<u8>>;
}

/// How pictures from elsewhere are got for one photo.
#[derive(Debug, Clone, Copy)]
pub struct Fetching<'a> {
    /// What gets them.
    pub by: &'a dyn Fetch,
    /// How many there may be.
    pub most: u32,
    /// The most points that one may have.
    pub largest: u64,
    /// When there has been enough of it.
    pub until: Instant,
}

/// How a photo is to be.
#[derive(Debug, Clone, Copy)]
pub struct Brief<'a> {
    /// How wide and how high, in points.
    pub size: (i64, i64),
    /// The colour there is behind the room, unless the client says it.
    pub background: [u8; 3],
    /// The wallpaper of the room.
    pub wallpaper: &'a str,
    /// The most points that what is on one wall or floor may have.
    pub largest_texture: i64,
    /// How pictures from elsewhere are got, if they are.
    pub fetching: Option<Fetching<'a>>,
    /// When it has to be done.
    pub until: Instant,
}
