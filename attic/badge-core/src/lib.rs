//! Guild badge drawing, as the Polaris emulator does it.
//!
//! A badge is a short code such as `b01015s02013`: one to five parts, each naming an element of the
//! hotel's catalogue, a colour and a place to sit. [`compose`] turns a [`BadgeCode`] and a
//! [`Catalogue`] into a 39×39 PNG-ready image.
//!
//! Nothing here reads a file or a database. Supply [`Catalogue`] and [`PartImages`] yourself, or
//! use the `badge-catalogue` crate, which implements both over a hotel's `guilds_elements` rows and
//! its `badgeparts` folder.
//!
//! ```
//! use std::str::FromStr;
//! use badge_core::{BadgeCode, PartKind};
//!
//! let code = BadgeCode::from_str("b01015s02013").unwrap();
//! assert_eq!(code.len(), 2);
//! assert_eq!(code.parts()[0].kind, PartKind::Base);
//! assert_eq!(code.parts()[1].id, 20);
//! assert_eq!(code.parts()[1].position, 3);
//! ```
//!
//! # Fidelity
//!
//! The emulator has drawn badges the same way for years and every group's badge is stored as a
//! code, not as a picture — so any change to the drawing rules silently repaints the whole hotel.
//! This crate therefore reproduces the reference implementation exactly, quirks included, and each
//! quirk is documented where it lives rather than fixed:
//!
//! - a part's colour id is always looked up in `base_color`, never in `symbol_color` ([`compose`]);
//! - position digits `0` and `9` both mean the top-left corner ([`Anchor::from_digit`]);
//! - a malformed hex colour falls back to white instead of refusing to draw ([`Mask::from_hex`]);
//! - the top and bottom rows centre a part differently from the middle row ([`Anchor::offset`]);
//! - the `enabled` flag of an element does not stop it being drawn ([`Element::enabled`]).

#![forbid(unsafe_code)]
#![warn(missing_docs, clippy::pedantic)]
#![allow(clippy::module_name_repetitions)]

mod anchor;
mod catalogue;
mod code;
mod colour;
mod compose;

pub use anchor::Anchor;
pub use catalogue::{Catalogue, Element, ElementKind, PartImages};
pub use code::{BADGE_SIZE, BadgeCode, BadgeCodeError, BadgePart, MAX_PARTS, PART_LEN, PartKind};
pub use colour::{Mask, recolour};
pub use compose::{Composition, PartOutcome, compose, compose_full};
