//! What can be asked of a room.

use polaris_protocol::Packet;

use super::chat::{Ears, Line, Presence};
use super::profile::Profile;
use super::rights::Rights;
use super::visitor::VisitId;
use crate::floor::{Direction, Position};
use crate::furniture::{Item, ItemId, WallPlace};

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
    /// How they come across when they say something.
    pub presence: Presence,
    /// What they hear of what the others say.
    pub ears: Ears,
    /// What they alone are sent once the room has been described to them, such as what they may do in
    /// it. The room hands it on because only the room knows when that is.
    pub welcome: Vec<Packet>,
    /// How to reach them.
    pub client: C,
}

/// Where something new is meant to go in a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Placement {
    /// On the floor, with its corner on a square, facing some way.
    Floor(Position, Direction),
    /// On a wall.
    Wall(WallPlace),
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
    /// Somebody says something they may say. A whisper to somebody who is not there is ignored.
    Say(VisitId, Box<Line>),
    /// Somebody tried to say something they may not. The others do not hear it, but they are awake,
    /// and have stopped typing.
    SayNothing(VisitId),
    /// Somebody starts typing, or stops.
    Type(VisitId, bool),
    /// Somebody hears differently from now on, having come to ignore someone, for one.
    Hear(VisitId, Box<Ears>),
    /// The hotel has something to tell somebody, to be shown to them alone in a bubble of their own.
    Notify(VisitId, String),
    /// Somebody puts something of theirs in the room. The [`Ledger`](super::Ledger) says what became
    /// of it, unless the room is gone before it could be put there.
    Place(VisitId, Box<Item>, Placement),
    /// Somebody moves something on the floor, or turns it.
    Move(VisitId, ItemId, Position, Direction),
    /// Somebody moves something on a wall.
    MoveOnWall(VisitId, ItemId, WallPlace),
    /// Somebody picks something up.
    PickUp(VisitId, ItemId),
    /// Somebody uses something.
    Use(VisitId, ItemId),
}
