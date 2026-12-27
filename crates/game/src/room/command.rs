//! What can be asked of a room.

use std::sync::Arc;

use polaris_protocol::Packet;

use super::bot::{Bot, BotId, Briefing, Lesson, Serve};
use super::chat::{Ears, Line, Presence};
use super::order::{Order, Shove};
use super::pet::{Pet, PetId, Species, Words};
use super::profile::Profile;
use super::revision::Revision;
use super::rights::{Licence, Rights};
use super::survey::Question;
use super::visitor::VisitId;
use super::wired::{Delivery, LinkWish, Loan, SharedNews, Understanding, WiredPass};
use crate::floor::{Direction, Position};
use crate::furniture::wired::{Family, Form, Neighbour, Offer};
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
    /// Their own words for what pets can do.
    pub words: Words,
    /// What they may do with wired, and it with them.
    pub wired: WiredPass,
    /// What their client understands of what wired does.
    pub understands: Understanding,
    /// The effect they wear, by the client's number. Zero is none.
    pub effect: i32,
    /// Until when they may say nothing in the room, in seconds since 1970. Nobody is kept from it here: only
    /// wired goes by it.
    pub muted_until: i64,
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
    /// Somebody may say nothing in the room until then, in seconds since 1970, or may again if that has been.
    Mute(VisitId, i64),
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
    /// Somebody clicks something, whether they may use it or not.
    Click(VisitId, ItemId),
    /// Somebody wants to know what a box is set to.
    OpenBox(VisitId, ItemId),
    /// Somebody sets a box, with a form for one of some family, or one that could not be made out.
    SetBox(VisitId, ItemId, Family, Option<Box<Form>>),
    /// The other rooms of the owner offer this, which somebody has to know who opens a box or has sent in a form for it.
    Consult(
        VisitId,
        ItemId,
        Option<(Family, Box<Form>)>,
        Arc<[Neighbour]>,
    ),
    /// This is what the others have that the room goes by, and nothing else.
    Borrow(Box<Loan>),
    /// One of them offers something else from now on.
    NoteOffer(Arc<Offer>),
    /// Something has become of a variable that several rooms go by, and whether it is this room that has said so.
    HearOf(SharedNews, bool),
    /// Somebody's client wants to know whether the list of variables it has is still right.
    SumUpVariables(VisitId),
    /// Somebody's client has this list of variables, each by its name and its number, and wants to know what
    /// is not right about it.
    CompareVariables(VisitId, Vec<(String, i32)>),
    /// Somebody wants something with a Link. The [`Ledger`](super::Ledger) says whether it is theirs.
    WishForLink(VisitId, ItemId, LinkWish),
    /// Of all Links of a user that are here, only these are heard by anything from now on.
    ConnectLinks(i32, Vec<ItemId>),
    /// Something comes out of a Link.
    Deliver(Box<Delivery>),
    /// Somebody clears the room of furniture. If it is theirs, everything goes back to its owner, and
    /// otherwise only what they own themselves. Notes on the wall stay.
    PickAll(VisitId),
    /// Somebody clears the room of what is not their own, if it is their room or their group's.
    EjectAll(VisitId),
    /// Everything of a user's that is in the room goes back to them, but for notes on the wall. They need
    /// not be there.
    ReturnTo(i32),
    /// What somebody may do in the room is something else from now on.
    Entitle(VisitId, Rights, WiredPass),
    /// Somebody's client understands more of what wired does, or less.
    Understand(VisitId, Understanding),
    /// Somebody is made to do something.
    Order(VisitId, Order),
    /// Somebody makes somebody else go somewhere: the first the second.
    Shove(VisitId, VisitId, Box<Shove>),
    /// Somebody wants to know what a square is like.
    Survey(VisitId, Question),
    /// Whether people may walk diagonally from now on.
    AllowDiagonals(bool),
    /// The owner has changed how the room is set up.
    Revise(Box<Revision>),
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
    /// Whether bots may walk from now on, and pets do anything.
    AllowBotsToWalk(bool),
    /// What barkeepers have from now on.
    ServeFrom(Arc<[Serve]>),
    /// Somebody puts a pet of theirs in the room, on a square or wherever there is space beside them.
    /// The [`Ledger`](super::Ledger) says what became of it, as for furniture.
    PlacePet(VisitId, Box<Pet>, Option<Position>, Licence),
    /// Somebody sets a pet down somewhere else, or turns it.
    MovePet(VisitId, PetId, Position, Direction),
    /// Somebody takes a pet out of the room.
    TakePet(VisitId, PetId, Licence),
    /// Somebody goes to scratch a pet. The [`Ledger`](super::Ledger) hears when they are there.
    ScratchPet(VisitId, PetId),
    /// Somebody has scratched a pet, and may.
    PetScratched(PetId),
    /// Somebody goes to give a pet what they hold.
    GivePet(VisitId, PetId),
    /// Somebody wants to know how a pet is, at some time in seconds since 1970.
    InspectPet(VisitId, PetId, i64),
    /// Somebody wants to know what a pet can do.
    AskPet(VisitId, PetId),
    /// Somebody calls a pet something else, by a name the hotel has nothing against.
    RenamePet(VisitId, PetId, String),
    /// Somebody has other words for what pets can do from now on.
    NameTricks(VisitId, Words),
    /// The kinds of animals there are, which have changed.
    KnowSpecies(Arc<[Arc<Species>]>),
}
