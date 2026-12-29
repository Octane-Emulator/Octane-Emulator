//! What a room tells the hotel about what is in it.

use std::sync::Arc;

use super::adorning::Objection;
use super::altar::Craft;
use super::bot::BotEntry;
use super::cracking::Broken;
use super::curios::Endowment;
use super::feat::Feat;
use super::games::Results;
use super::goal::Goal;
use super::guise::Findings;
use super::letting::Space;
use super::mystery::Pair;
use super::pet::PetEntry;
use super::plants::Plant;
use super::promising::PromiseWish;
use super::redrawing::{Hindrance, Redrawing};
use super::rights::Rights;
use super::spending::End;
use super::visitor::VisitId;
use super::wired::{LinkStanding, LinkWish, Needs, SharedNews, Shipment, VariableEntry};
use crate::furniture::wired::{Family, Form, Offer, Setup};
use crate::furniture::{Item, ItemId, Lights, Record};

/// Where a room reports what happens to the furniture, the bots and the pets in it.
///
/// A room does not know how they are saved or where they go when they are picked up. Everything
/// that has to outlive the room is entered here as it happens, in the order it happens.
pub trait Ledger: Send + 'static {
    /// Takes an entry. Must not wait: the whole room does, for as long as this takes.
    fn enter(&self, entry: Entry);
}

/// Somebody in the room, for whoever is looking for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Encounter {
    /// As what the hotel knows them.
    pub visit: VisitId,
    /// The number they go by in the room.
    pub unit: i32,
    /// What they may do there.
    pub rights: Rights,
}

/// What somebody is to look like.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outfit {
    /// Which figure.
    pub figure: String,
    /// Whether that is what they look like of their own, and not for as long as they are in the room.
    pub is_own: bool,
    /// Whether they wear it. Otherwise the hotel is to look at it first, and to introduce them in what comes of it.
    pub is_worn: bool,
}

/// Something that happened to a piece of furniture, a bot or a pet.
#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    /// It was put in the room by [`Command::Place`](super::Command::Place).
    Placed(VisitId, Record),
    /// The room is to have this floor plan, by whom, and what was in its way is out.
    Redrawn(VisitId, Box<Redrawing>),
    /// It is not to have the plan somebody has drawn, for this.
    Hindered(VisitId, Hindrance),
    /// It could not be put in the room by whom, and stays where it was.
    Refused(VisitId, ItemId),
    /// Something about it has changed: where it is, or its state.
    Changed(Record),
    /// It was taken out of the room by whom, and is back with its owner.
    PickedUp(VisitId, Box<Item>),
    /// Somebody has given up what was theirs by [`Command::GiveUp`](super::Command::GiveUp). It is out
    /// of the room, and nowhere else yet.
    GivenUp(VisitId, Box<Item>),
    /// It was torn off the wall, and is no more.
    Discarded(ItemId),
    /// Somebody has put on what a mannequin wears, and looks like this from now on.
    Dressed(VisitId, Outfit),
    /// Somebody looks like this from now on, in the clothes of a team, or, if this is so, in their own again.
    Kitted(VisitId, Outfit),
    /// Whether everybody may show everybody else out now.
    KickWars(bool),
    /// Nobody may take photos from now on, or people may again.
    CameraOff(bool),
    /// The colour behind the room is another now: red, green and blue.
    Toned([u8; 3]),
    /// Something was not done, which the hotel has words for.
    Objected(VisitId, Objection),
    /// Its rent has run out, and it is no more. This user had it.
    RanOut(ItemId, i32),
    /// Somebody wants to rent something of theirs for longer, or, if this is so, to have it for good. It is
    /// a copy of this piece of furniture.
    RentAsked(VisitId, ItemId, i32, bool),
    /// Somebody has touched the pole for notes, and is to be told what it is for.
    TouchedPole(VisitId),
    /// Whoever's gift it is has opened it. What is in it is theirs from now on, and the box is no
    /// more, though it may be seen in the room for a while yet.
    Unwrapped(Box<Item>),
    /// Somebody uses up something of theirs, for this. It is answered with
    /// [`Command::Spent`](super::Command::Spent), and nobody takes it before.
    UsedUp(VisitId, End, Box<Item>),
    /// Something is broken, and is to be emptied. Once that is done it is answered with
    /// [`Command::BreakUp`](super::Command::BreakUp).
    Broken(Broken),
    /// Two people have opened a box together, and are to have what is in it.
    Unlocked(Pair),
    /// Somebody wants something at what is this piece of furniture, by its number in the catalogue. `None` is not there.
    AtAltar(VisitId, Option<i32>, Box<Craft>),
    /// Somebody wants to know who rents a space, and what it costs.
    SpaceAsked(VisitId, Space),
    /// Somebody wants to rent a space. Once it is paid for it is answered with
    /// [`Command::LetSpace`](super::Command::LetSpace).
    SpaceWanted(VisitId, Space),
    /// This user does not rent this space any more. They have back what they had in it.
    Vacated(ItemId, i32),
    /// Somebody has come to a way out, which leads to the room of this number.
    WayOut(VisitId, i32),
    /// Somebody is to have an effect.
    Endowed(VisitId, Endowment),
    /// Somebody looked for somebody by [`Command::Meet`](super::Command::Meet), who may not be there.
    Met(Encounter, Option<Encounter>),
    /// Somebody asked by [`Command::Identify`](super::Command::Identify) who goes by this number: it is this user, who
    /// looks like this.
    Identified(VisitId, i32, i32, String),
    /// Somebody asked by [`Command::LookInto`](super::Command::LookInto) how a piece of furniture is.
    LookedInto(Box<Findings>),
    /// Somebody has clicked this by [`Command::Seek`](super::Command::Seek), and it is there.
    Sought(VisitId, ItemId),
    /// They have said this aloud, which has an `@` in it, in a room with bots and pets of these names.
    Called(VisitId, String, Vec<String>),
    /// Somebody wants to respect somebody who is here too. It is answered with
    /// [`Command::Respected`](super::Command::Respected) if they may.
    Respects(VisitId, VisitId),
    /// Somebody wants to know what whoever goes by this number says of themselves: it is this user.
    TagsAsked(VisitId, i32, i32),
    /// Everybody who is awake, as was asked for with this number.
    Awake(u32, Vec<i32>),
    /// Somebody has put a disc in this jukebox. It is in the room, and nobody has it.
    DiscIn(VisitId, ItemId, ItemId),
    /// A disc is out of this jukebox, and back with its owner.
    DiscOut(ItemId, Box<Item>),
    /// This is the jukebox of the room from now on. It is answered with
    /// [`Command::LoadDiscs`](super::Command::LoadDiscs).
    JukeboxIn(ItemId),
    /// There is no jukebox in the room any more.
    JukeboxOut,
    /// The room closes. This disc plays, and is as many milliseconds along.
    Played(Option<(ItemId, u32)>),
    /// Somebody has come to be in a team of a game, or is not any more.
    Plays(VisitId, bool),
    /// A round of a game is over.
    Scored(Results),
    /// This is how far a plant is. `None` when it is no plant in the room any more.
    Grown(ItemId, Option<Plant>),
    /// These were taken out all at once, and are back with their owner: they all have the same.
    Cleared(Vec<Item>),
    /// It is a box, and is set to something else.
    Wired(ItemId, Box<Setup>),
    /// Something got a variable that is for good, lost it, or it is another number now.
    Variable(VariableEntry),
    /// Somebody is in a teleporter, and the room does not know where it leads. It is answered with
    /// [`Command::Lead`](super::Command::Lead).
    Boarded(VisitId, ItemId),
    /// Somebody is in a hopper, which is of this kind of furniture. It is answered in the same way, with any other that
    /// is.
    Hopped(VisitId, ItemId, i32),
    /// Somebody sets off for the other room that the teleporter they are in leads to.
    Departed(VisitId),
    /// Somebody has two teleporters of theirs lead to each other. Once that is written down it is answered with
    /// [`Command::Link`](super::Command::Link).
    Relinked(VisitId, ItemId, ItemId),
    /// The room is lit otherwise.
    Lit(Box<Lights>),
    /// Wired gives a user rights in the room, or takes them.
    Rights(i32, bool),
    /// A stack has sent something through a Link, for whatever hears that.
    Sent(Shipment),
    /// Somebody wants something with a Link, and may have it or not.
    Wished(VisitId, ItemId, LinkWish, LinkStanding),
    /// What the room lets others go by, and which of them it goes by itself.
    Declared(Arc<Offer>, Needs),
    /// Something has become of a variable that several rooms go by.
    Shared(SharedNews),
    /// Somebody opens a box, or sends in a form for one of some family, that has something on it which the other rooms of
    /// the owner offer. The room is to be told with [`WiredCommand::Consult`](super::WiredCommand::Consult) what that is.
    Consulted(VisitId, ItemId, Option<(Family, Box<Form>)>),
    /// Somebody has done something that is counted for them.
    Feat(Feat),
    /// This user has done something that a quest may ask for. It only counts if they are in the hotel.
    Strove(i32, Goal),
    /// This user has skated for so many seconds, of which each minute counts for this.
    Skated(i32, &'static str, i32),
    /// Somebody wants something with what they have promised on this, which is of this name. It is answered with
    /// [`Command::Promise`](super::Command::Promise).
    PromiseAsked(VisitId, ItemId, String, PromiseWish),
    /// Something that happened to a bot.
    Bot(BotEntry),
    /// Something that happened to a pet.
    Pet(PetEntry),
}
