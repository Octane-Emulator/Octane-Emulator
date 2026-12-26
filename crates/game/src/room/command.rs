//! What can be asked of a room.

use super::profile::Profile;
use super::visitor::VisitId;
use crate::floor::Position;

/// Somebody about to come in.
#[derive(Debug)]
pub struct Arrival<C> {
    /// The visit, by which they are known from now on.
    pub visit: VisitId,
    /// What the others see of them.
    pub profile: Profile,
    /// Whether the room is theirs.
    pub is_owner: bool,
    /// How to reach them.
    pub client: C,
}

/// What can be asked of a room. One that names a visit that is over is ignored.
#[derive(Debug)]
pub enum Command<C> {
    /// Somebody comes in, at the door.
    Enter(Box<Arrival<C>>),
    /// Somebody goes, to another room or out of the hotel. Their client is not shown the hotel view:
    /// whoever asks knows where they are going.
    Leave(VisitId),
    /// Somebody clicked a square to walk there.
    Walk(VisitId, Position),
    /// Somebody clicked a square to look at it.
    Look(VisitId, Position),
}
