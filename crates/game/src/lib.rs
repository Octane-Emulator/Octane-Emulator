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
pub use furniture::wired::sheet::WITH_KEYS;
pub use furniture::{Arrangement, Definition, FurnishedFloor, Item, ItemId};
pub use room::bot::{Bot, BotId};
pub use room::filming::{gibberish, seen_from_outside};
pub use room::pet::{Pet, PetId};
pub use room::{
    About, Adorning, AlertLooks, Answer, Arrival, Away, BanzaiRules, Bequest, BoardWish, BotRule,
    Broken, ByHand, CellQuery, Census, Change, ChatRules, ChestCall, ChestCommand, ChestDeed,
    ChestGift, ChestInsight, ChestQuestion, ChestShare, ChestWish, Client, ColourReach, Coming,
    Command, Craft, Delivery, Departure, Dimming, Disc, Dispatch, Due, Ears, Echoes, Emotion,
    Encounter, End, Endowment, Entrance, Entry, Errand, ExactSpot, Exit, Face, Feat, FeatRules,
    Filming, Findings, Fitted, Force, FreezeRules, Gear, Gesture, GiftReason, Goal, GravityRules,
    Handling, Held, Hindrance, HolderQuery, IdleChoice, IdleRules, Invitation, Jukebox, Keeper,
    Keys, Lead, Lease, Ledger, Lens, Level, Licence, Line, LinkRules, LinkStanding, LinkWish, Loan,
    Lodged, LogLevel, LogQuery, LookLimits, MenuOf, Monitor, MonitorRules, MonitorWish, Moved,
    MusicOrder, MusicRules, Naming, Needs, Objection, Ongoing, Order, OtherRoom, Outfit, Pad, Pair,
    PieceWish, Pinned, Placement, Plant, PlantRules, Playlist, Playlists, Pocket, Presence,
    PrizeCall, Profile, PromiseWish, Provision, Purpose, Question, Redrawing, Rests, Results,
    Rights, RollerRules, Room, Score, ScreenOrder, SetNumber, Settings, Shape, SharedNews,
    Shipment, Shove, Space, Stage, Step, Stock, Survey, Sway, TableEntry, Talker, Telling, Told,
    Tool, ToolWish, Trouble, Understanding, Unpacked, Upkeep, VariableEntry, Video, VisitId, Voice,
    Wanted, WebCall, WebRoom, WebSort, WebVariable, Who, WiredCommand, WiredPass, WiredRules,
    Writing, mystery_colour, squares_taken,
};
pub use room::{
    Advancement, Assignment, Exercise, Gain, Headway, OpenTo, PursuitDeed, QuestHeadway, Syllabus,
    TaskHeadway,
};
pub use room::{Appraisal, Construction, Fate, Finding, Material, Spare, Supplies};
pub use room::{
    Fitting, LoadCommand, LoadFigures, LoadPhase, LoadPiece, LoadTally, Scenario, Stress,
};
pub use walking::{Ending, Grid, Occupied, Pace, Rules, Search, Status, StatusRecord, Unit};
