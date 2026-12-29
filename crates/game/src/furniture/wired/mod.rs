//! Wired: boxes that have a room do things by itself.
//!
//! The boxes that lie on one square work together. A **trigger** waits for something to happen, such as
//! somebody walking onto a carpet. When it does, **selectors** beside it find the furniture and the
//! people it is to be about, the **conditions** say whether to go on, and if they do, the **effects** do
//! something about it. **Extras** change how: one effect at a time, say, or no more than twice a second.
//! **Makers** are for the whole room: each makes a variable, which people and furniture can then have.
//!
//! This module is about a box by itself: [which there are](BoxKind), [how one is set](Setup), the
//! [form](Form) people fill in to set it, and what they are [shown](sheet) of it. What happens when
//! they go off is the running room's, in `room::wired`.

pub mod contract;
pub mod sheet;

mod approach;
mod blueprint;
mod bot;
mod catching;
mod chest;
mod directive;
mod drawing;
mod enrolling;
mod film;
mod flight;
mod form;
mod game;
mod gauge;
mod gift;
mod happening;
mod hours;
mod kind;
mod label;
mod leaderboard;
mod letters;
mod link;
mod log;
mod look;
mod media;
mod menu;
mod path;
mod person;
mod place;
mod progress;
mod pursuit;
mod push;
mod route;
mod selector;
mod setup;
mod shared;
mod signal;
mod source;
mod style;
mod supply;
mod table;
mod treat;
mod tuning;
mod variable;
mod web;
mod window;
mod wording;

pub use approach::{Approach, ApproachFault, ApproachKind, Errand};
pub use blueprint::{Blueprint, DrawnBox, DrawnPiece, Pick};
pub use bot::{Act, ActKind, Cast, CastSource, Cue, CueFault, Speech};
pub use catching::Catcher;
pub(crate) use catching::catch;
pub use chest::{ChestFault, Earnings, Models, Payment, Payout, Stocktaking, Stored};
pub use directive::{Clicks, Dictation, Directive, DirectiveKind, Hearers, Mute};
pub use enrolling::{Enrolling, EnrollingKind, Enrolment, GuildFault, OwnGuild};
pub use film::{
    Darkness, Ending, Film, FilmFault, FilmParts, Focus, Guidance, Measure, Shot, ShotKind,
    Speech as FilmSpeech, Tint,
};
pub use flight::{Bend, Curve, Shape, Throw};
pub use form::{Fault, Form, FormLimits, Holdings, Lastings, TableFault, Terms};
pub use game::{
    Choice, ClockCheck, ClockOrder, ClockShift, Contest, Enlisting, GameCheck, GameCheckKind,
    GameFault, HighScoreCheck, Play, PlayKind, Reading as ClockReading, Reward, Side, Sport,
    Standing,
};
pub use gauge::{Audience, Bound, Gauge, Looks as GaugeLooks, Showing};
pub(crate) use gauge::{Face, Reading, Shown, packet as gauge_packet};
pub use gift::{
    Boon, BoonKind, Bounty, Fund, Gift, GiftFault, GiftLimits, Prize, Raffle, Spacing, Stock,
    Wealth,
};
pub use happening::{ButtonChoice, GroupChange, Happening, HappeningKind, Tap};
pub use hours::{DateRange, Days, Extent, Hours, Span, Ticked, Timing, TimingKind, Zone};
pub use kind::{
    BoxKind, CheckKind, EffectKind, ExtraKind, Family, GaugeKind, SelectorKind, TriggerKind,
};
pub use label::Label;
pub(crate) mod packet;

pub use leaderboard::{
    BoardColumn, BoardFilter, Head, Leaderboard, LeaderboardFault, RankedBy, Wanted,
};
pub(crate) use leaderboard::{box_of, order_number};
pub(crate) use letters::is_same;
pub use link::{Frame, Intake, Letter, LinkFault, Parcel, Row, Speaker, Taken, Worth};
pub use log::{LogLevel, Note};
pub use look::{Appearance, Audience as Onlookers, Glow, Look, LookFault, LookKind, Veil};
pub(crate) use look::{hundredths_of_whole, time_for};
pub use media::{Advert, AdvertLimits, Broadcast, Jingle, Media, MediaFault, MediaKind, SoundPack};
pub(crate) use menu::{About as ButtonState, Against, Asked, Asks, Clause, Whose};
pub use menu::{Button, MenuFault};
pub use path::{Detour, Heading, Turn};
pub use person::{Company, LevelCheck, Likeness, Once, PersonCheck, PersonKind, Quality, Range};
pub use place::{PlaceCheck, PlaceCheckKind, Radius, typed};
pub use progress::{Progress, ProgressKind};
pub use pursuit::{Aim, Pursuit};
pub use push::{Being, Bidding, Freeze, Push, Resume, Spin};
pub use route::{Destination, Route, Terrain};
pub use selector::{
    Action, Area, Comparison, Filter, Relation, Selector, Sorts, Sought, Surroundings,
};
pub use setup::{
    Aspects, Beat, Check, Condition, Course, Deed, Delay, Effect, Extra, Flock, Keyword, Lift,
    LiftWay, Looks, Matching, Message, Patrol, Physics, Quantifier, Rule, Setup, Snapshot, Tally,
    Trigger, Watch,
};
pub use shared::{
    Lent, Neighbour, Notice, Offer, Offered, Offers, Reference, SharedId, Ticks, Words,
};
pub use signal::{Listening, Signal};
pub use source::{FurniSource, Picks, Reach, Source, UserSource};
pub use style::{Costume, Outfit, Style, StyleFault, StyleKind, Tailor, Wardrobe};
pub(crate) use style::{with_tags, without_tags};
pub use supply::{
    DoubleHeight, Doubling, Endowing, Making, Model, Supply, SupplyFault, SupplyKind,
};
pub use table::{
    Address, Amount, Bookmark, Cells, ChangeCells, Column, CompareCells, Criterion, Description,
    Handling, Layout, LayoutFault, Named, OneCell, Owned, RowCell, RowId, Rows, Share, State,
    StoredRows, Survey, Table, TableLimits, TableRow, TableWatch, Upkeep, Which,
};
pub(crate) use table::{Exchange, Sight, TableNews, is_marked, mark_and_column};
pub use treat::{SendOff, Treat, TreatFault, TreatKind};
pub use tuning::{Tuning, TuningKind};
pub use variable::{
    Age, Calendar, Captions, Described, Echo, Having, Held, Holder, Hunt, Ladder, Lasting, Levels,
    Listed, Maker, Moments, NameFault, Naming, Occasion, Operand, Operation, Order, Origins,
    Pointer, Rank, Ranking, Rise, Subject, Unit, Variable, VariableWatch,
};
pub(crate) use variable::{Part, PartId, Trimmings, remarks, setups_beside};
pub use web::{WebKey, WebKeys};
pub use window::{Answers, WindowCheck, WindowDeed, WindowFault, windows_of};
pub(crate) use wording::{Draft, SAID, place};
pub use wording::{Insert, InsertFault, Written};

pub(crate) use setup::hundredths;
