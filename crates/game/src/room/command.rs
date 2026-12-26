//! What can be asked of a room.

use polaris_protocol::Packet;

use super::profile::Profile;
use super::rights::Rights;
use super::visitor::VisitId;
use crate::floor::Position;

/// Somebody about to come in.
#[derive(Debug)]
pub struct Arrival<C> {
    /// The visit, by which they are known from now on.
    pub visit: VisitId,
    /// What the others see of them.
    pub profile: Profile,
    /// What they may do in the room. The others see it, and the owner is never shown out for doing
    /// nothing.
    pub rights: Rights,
    /// What they alone are sent once the room has been described to them, such as what they may do in
    /// it. The room hands it on because only the room knows when that is.
    pub welcome: Vec<Packet>,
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
