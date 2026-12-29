//! The room: its floor, who walks on it, what stands on it, and the room itself, running.
//!
//! Each of the four stands on the one before it:
//!
//! - [`floor`] is the squares, read from the model a hotel stores.
//! - [`walking`] is units, and the way they find across the floor.
//! - [`furniture`] is what stands on the squares, and how people sit, lie and walk on it.
//! - [`room`] puts people on it, runs them a cycle at a time, has them talk, and tells their clients.
//!
//! # What the floor does not carry
//!
//! The reference implementation's tiles have fields for a pathfinder's working state, from an
//! earlier search that wrote on the tiles it walked over. Here that state belongs to the [`Search`],
//! which borrows the floor to read and cannot write to it.

#![forbid(unsafe_code)]

pub mod floor;
pub mod furniture;
pub mod room;
pub mod walking;
mod wall_clock;

pub use floor::{Direction, Layout, LayoutError, Position, Tells, Tile, TileState};
pub use furniture::{Arrangement, Definition, FurnishedFloor, Item, ItemId};
pub use room::bot::{Bot, BotId};
pub use room::filming::{gibberish, seen_from_outside};
pub use room::pet::{Pet, PetId};
pub use room::{
    Adorning, Answer, Arrival, BanzaiRules, BotRule, Broken, Census, ChatRules, Client,
    ColourReach, Command, Craft, Delivery, Departure, Dimming, Disc, Ears, Echoes, Emotion,
    Encounter, End, Endowment, Entry, Errand, ExactSpot, Feat, FeatRules, Filming, Findings,
    Fitted, Force, FreezeRules, Gear, Gesture, Goal, Handling, Held, Hindrance, IdleChoice,
    IdleRules, Jukebox, Keeper, Keys, Lead, Lease, Ledger, Lens, Level, Licence, Line, LinkRules,
    LinkStanding, LinkWish, Loan, MusicOrder, MusicRules, Naming, Needs, Objection, Order, Outfit,
    Pad, Pair, Placement, Plant, PlantRules, Playlist, Playlists, Presence, Profile, PromiseWish,
    Purpose, Question, Redrawing, Results, Rights, RollerRules, Room, Score, ScreenOrder, Settings,
    Shape, SharedNews, Shipment, Shove, Space, Stage, Step, Survey, Sway, TableEntry, Talker, Told,
    Tool, Understanding, Unpacked, VariableEntry, Video, VisitId, Voice, WiredCommand, WiredPass,
    WiredRules, Writing, mystery_colour, squares_taken,
};
pub use walking::{Ending, Grid, Occupied, Pace, Rules, Search, Status, StatusRecord, Unit};
