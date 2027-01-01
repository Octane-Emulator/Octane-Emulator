//! Guild badges: what their codes mean, and the pictures they stand for.
//!
//! A hotel stores a guild's badge as a short code, such as `b010150s020134`: one to five parts, each
//! an element of the hotel's, a colour and a place. [`BadgeCode`] is such a code, and
//! [`Elements::draw`] makes the picture of it.
//!
//! Nothing here reads a file or a database. Whoever draws hands over the hotel's [`Elements`], with
//! the pictures of their layers.
//!
//! ```
//! use octane_badge::{BadgeCode, Colour, Element, Elements, Picture};
//!
//! let mut elements = Elements::default();
//! elements.colours.insert(1, Colour::from_hex("ff0000"));
//! let layer = Picture::new(1, 1, vec![[255, 255, 255, 255]]);
//! elements.bases.insert(10, Element { tinted: layer, plain: None });
//!
//! let code: BadgeCode = "b010010".parse()?;
//! let badge = elements.draw(&code).unwrap();
//! assert_eq!(badge.pixels()[0], [255, 0, 0, 255]);
//! # Ok::<(), octane_badge::NotABadge>(())
//! ```
//!
//! # Fidelity
//!
//! A change to how a badge is drawn repaints every guild in the hotel. So this draws what the
//! reference implementation draws, pixel for pixel, and keeps what may look like a mistake in it:
//!
//! - a colour is always one of the colours for bases, for symbols too ([`Elements::colours`]);
//! - a colour that cannot be read is white ([`Colour::from_hex`]);
//! - a pixel that shows through stops doing so when it is tinted, even in white
//!   ([`Element::tinted`]);
//! - the places `0` and `9` are the same ([`Place::of`]).

mod code;
mod colour;
mod elements;
mod picture;
mod place;

pub use code::{BadgeCode, Family, NotABadge, Part};
pub use colour::Colour;
pub use elements::{Element, Elements};
pub use picture::{Picture, Pixel, SIZE, over, over_shares, share};
pub use place::Place;
