//! Wired: boxes that have a room do things by itself.
//!
//! The boxes that lie on one square work together. A **trigger** waits for something to happen, such as
//! somebody walking onto a carpet. When it does, the **conditions** beside it say whether to go on,
//! and if they do, the **effects** do something about it. **Extras** change how: one effect at a time,
//! say, or no more than twice a second.
//!
//! This module is about a box by itself: [which there are](BoxKind), [how one is set](Setup), the
//! [form](Form) people fill in to set it, and what they are [shown](sheet) of it. What happens when
//! they go off is the running room's, in `room::wired`.

pub mod sheet;

mod flight;
mod form;
mod kind;
mod path;
mod setup;
mod source;
mod variable;

pub use flight::{Bend, Curve, Shape, Throw};
pub use form::{Fault, Form, FormLimits};
pub use kind::{BoxKind, CheckKind, EffectKind, ExtraKind, Family, TriggerKind};
pub use path::{Detour, Heading, Turn};
pub use setup::{
    Aspects, Beat, Check, Condition, Course, Deed, Delay, Effect, Extra, Flock, Keyword, Lift,
    LiftWay, Looks, Matching, Message, Patrol, Physics, Quantifier, Rule, Setup, Snapshot, Tally,
    Trigger, Watch,
};
pub use source::{FurniSource, Picks, Reach, UserSource};
pub use variable::{Holder, Variable};
