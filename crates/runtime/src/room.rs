//! What the runtime needs to know about a room, which is as little as possible.

use std::time::Duration;

use core::fmt;

/// A room's id, as the database and the protocol use it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RoomId(i32);

impl RoomId {
    /// The room with this id.
    #[must_use]
    pub const fn new(id: i32) -> Self {
        Self(id)
    }

    /// The numeric id.
    #[must_use]
    pub const fn get(self) -> i32 {
        self.0
    }
}

impl From<i32> for RoomId {
    fn from(id: i32) -> Self {
        Self(id)
    }
}

impl fmt::Display for RoomId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// A room the runtime can own and drive.
///
/// The runtime knows nothing else about a room: not what is in it, not how it walks its units, not
/// how it talks to the database. It owns the value, delivers commands to it and ticks it, and the
/// game crate decides what any of that means.
///
/// # Ownership
///
/// A room is **moved into** its shard and is only ever reached as `&mut self` from that shard's own
/// thread. There is no `Arc`, no lock and no way to obtain a second reference, so the exclusivity
/// the reference implementation maintains by convention — and insures with `synchronized` blocks —
/// is here a property the compiler enforces. Anything outside the shard that wants to act on a room
/// sends it a [`Room::Command`].
///
/// This is why the trait requires `Send` but not `Sync`: a room crosses threads once, when it is
/// handed to its shard, and is never shared.
pub trait Room: Send + 'static {
    /// What can be asked of this room from outside its shard.
    type Command: Send + 'static;

    /// The room's id. Must not change: it decides which shard owns the room.
    fn id(&self) -> RoomId;

    /// Applies one command.
    ///
    /// Called from the owning shard before [`Room::tick`], in the order the commands were sent.
    fn apply(&mut self, command: Self::Command);

    /// Tells the room how long ago its cycle began. Called before each command, and when something is [`due`](Room::due).
    ///
    /// Most of what a room does keeps to its cycles, and a room that has nothing else to do need not know.
    fn reach(&mut self, into_cycle: Duration) {
        let _ = into_cycle;
    }

    /// How long after its cycle began the room has something to do before the next, if it has: a ball that rolls on, for
    /// one. Asked after each command, cycle and [`reach`](Room::reach). Whatever is due after the next cycle has begun
    /// is for that one to see to.
    fn due(&self) -> Option<Duration> {
        None
    }

    /// Advances the room by one cycle.
    ///
    /// Called every [`crate::ShardConfig::period`] — 500 ms in the reference implementation — for as
    /// long as the room is in the shard. The answer says whether there is to be another: a room is the
    /// only one who knows it has been empty long enough, and the shard is the only one who can let go
    /// of it.
    fn tick(&mut self, tick: Tick) -> Next;

    /// How much there is in the room, for whoever wants to know how the hotel is doing.
    fn load(&self) -> Load {
        Load::default()
    }
}

/// How much there is in a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Load {
    /// How many pieces of furniture.
    pub items: usize,
    /// How many squares its floor measures, with those nobody can stand on.
    pub squares: usize,
}

/// What a room wants after a cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// To be cycled again.
    Run,
    /// To be dropped: it has nothing left to do.
    ///
    /// A command already on its way to a room that closes is dropped with it, as one for any room
    /// the shard does not hold is.
    Close,
}

/// What a room is told about the cycle it is running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tick {
    /// How many cycles this room has run, starting at 0.
    pub count: u64,
    /// How many scheduled cycles were dropped immediately before this one.
    ///
    /// Non-zero means the shard fell behind and chose not to run the backlog; see
    /// [`crate::CatchUp`]. A room that integrates over time can use it to stay honest.
    pub skipped: u32,
}
