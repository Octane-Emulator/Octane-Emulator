//! What can be asked of a room.

use std::sync::Arc;

use polaris_protocol::Packet;

use super::bot::{Bot, BotId, Briefing, Lesson, Licence, Serve};
use super::chat::{Ears, Line, Presence};
use super::order::{Order, Shove};
use super::profile::Profile;
use super::rights::Rights;
use super::survey::Question;
use super::visitor::VisitId;
use crate::floor::{Direction, Position};
use crate::furniture::{Item, ItemId, WallPlace};
use crate::walking::Pace;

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
    /// The effect they wear, by the client's number. Zero is none.
    pub effect: i32,
    /// How fast they walk.
    pub pace: Pace,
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
    /// Somebody clears the room of furniture. If it is theirs, everything goes back to its owner, and
    /// otherwise only what they own themselves. Notes on the wall stay.
    PickAll(VisitId),
    /// Somebody clears the room of what is not their own, if it is their room or their group's.
    EjectAll(VisitId),
    /// Somebody is made to do something.
    Order(VisitId, Order),
    /// Somebody makes somebody else go somewhere: the first the second.
    Shove(VisitId, VisitId, Box<Shove>),
    /// Somebody wants to know what a square is like.
    Survey(VisitId, Question),
    /// Whether people may walk diagonally from now on.
    AllowDiagonals(bool),
    /// Somebody puts a bot of theirs in the room. The [`Ledger`](super::Ledger) says what became of
    /// it, as for furniture.
    PlaceBot(VisitId, Box<Bot>, Position, Licence),
    /// Somebody sets a bot down somewhere else, or turns it.
    MoveBot(VisitId, BotId, Position, Direction),
    /// Somebody takes a bot out of the room.
    TakeBot(VisitId, BotId, Licence),
    /// Somebody wants to know how something about a bot is set, by the client's number for it.
    AskBot(VisitId, BotId, i32),
    /// Somebody teaches a bot something.
    Teach(VisitId, BotId, Box<Lesson>),
    /// The hotel has found out for a doorman who has called.
    Brief(Box<Briefing>),
    /// Whether bots may walk from now on.
    AllowBotsToWalk(bool),
    /// What barkeepers have from now on.
    ServeFrom(Arc<[Serve]>),
}
