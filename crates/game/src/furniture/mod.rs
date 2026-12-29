//! What stands in a room and hangs on its walls.
//!
//! - [`Definition`] is one kind of thing in the catalogue, [`Item`] one copy of it that somebody
//!   owns, and [`FloorItem`] and [`WallItem`] a copy with a place in a room.
//! - [`Kind`] is how such a thing behaves, by the name the catalogue gives its behaviour.
//! - [`Arrangement`] is everything in one room. It answers what is on a square, how high it is and
//!   whether somebody can walk, sit or lie there.
//! - [`placing`] holds the rules on what may be put where.
//! - [`details`] is what some furniture shows instead of a number.
//! - [`highscore`] is about the boards that show who was best.
//! - [`window`] is about furniture with windows that wired opens for people.
//! - [`wired`] is about the boxes that have a room do things by itself.
//! - [`packet`] is how all of it is written down for the clients.

pub mod chest;
pub mod details;
pub mod highscore;
pub mod note;
pub mod packet;
pub mod placing;
pub mod window;
pub mod wired;

mod arrangement;
mod articles;
mod crest;
mod definition;
mod dial;
mod dimmer;
mod facing;
mod furnished;
mod gift;
mod hues;
mod item;
mod kind;
mod parcel;
mod promise;
mod service;
mod totem;

pub use arrangement::Arrangement;
pub use articles::Articles;
pub use crest::{Crest, CrestLook};
pub use definition::{Definition, MYSTERY_BOX, Mount, RECYCLER_BOX};
pub use dial::Dial;
pub use dimmer::{Light, Lights};
pub use facing::{Drawing, Facings};
pub use furnished::FurnishedFloor;
pub use gift::Gift;
pub use hues::Hues;
pub(crate) use hues::distance;
pub use item::{
    FloorItem, Growth, Item, ItemId, Limited, Owner, Record, Spot, Stage, WallItem, WallPlace,
};
pub use kind::{
    Banzai, Clock, Conduct, Crackable, Football, Footing, Freeze, Gate, Goods, Helper, Kind,
    Nature, Noticed, PetFixture, Reach, Rink, Rule, Shown, Tag, TeamColour, Teleporter, Tread,
    Usage, Yields,
};
pub use parcel::{Figure, Parcel, rarity, seeded};
pub use promise::Engraving;
pub use service::{Cracks, Membership, Service, Shuffle, Worth};
pub use totem::{Totem, effect as totem_effect, next_head, set_on};
