//! What can be asked of a room.

use std::any::Any;
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use octane_protocol::Packet;

use super::adorning::Adorning;
use super::altar::Craft;
use super::bot::{Bot, BotId, Briefing, Lesson, Manners, Serve};
use super::building::{ExactSpot, Level, Tool};
use super::chat::{Ears, Line, Presence};
use super::chests::ChestCommand;
use super::chore::Handling;
use super::colouring::Reach;
use super::curios::Endowment;
use super::dimming::Dimming;
use super::filming::Filming;
use super::gesture::Gesture;
use super::group::Keys;
use super::guise::Shape;
use super::journey::Lead;
use super::letting::Lease;
use super::load::LoadCommand;
use super::music::{Disc, MusicOrder};
use super::mystery::Pair;
use super::order::{Order, Shove};
use super::pads::Pad;
use super::pet::{
    Courting, Gardening, Grooming, Litter, NestOrder, Pet, PetId, Seeds, Species, Words,
};
use super::pocket::Pocket;
use super::profile::{Gender, Group, GroupRole, Introduction, Profile};
use super::redrawing::Redrawing;
use super::revision::Revision;
use super::rights::{Licence, Rights};
use super::screens::ScreenOrder;
use super::snares::Gear;
use super::spending::{End, Unpacked};
use super::sticking::Writing;
use super::survey::Question;
use super::syllabus::Headway;
use super::visitor::Entrance;
use super::visitor::VisitId;
use super::wired::{Understanding, WiredCommand, WiredPass};
use crate::floor::{Direction, Position};
use crate::furniture::{Crest, Definition, Engraving, FloorItem, Item, ItemId, WallPlace};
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
    /// What opens for them that does not for everybody.
    pub keys: Keys,
    /// What they may do with wired, and it with them.
    pub wired: WiredPass,
    /// What their client understands of what wired does.
    pub understands: Understanding,
    /// What they have in their pocket, which the hotel goes on counting.
    pub pocket: Arc<Pocket>,
    /// How far they are with quests and the tasks of the day, which the room is told of when that changes.
    pub headway: Headway,
    /// The effect they wear, by the client's number. Zero is none.
    pub effect: i32,
    /// How many seconds it lasts yet, or zero for as long as they have no other.
    pub effect_for: i32,
    /// Until when they may say nothing in the room, in seconds since 1970. Nobody is kept from it here: only
    /// wired goes by it.
    pub muted_until: i64,
    /// The same for the whole hotel.
    pub silenced_until: i64,
    /// How fast they walk.
    pub pace: Pace,
    /// The teleporter they come by. If it is not there they come by the door.
    pub by: Option<ItemId>,
    /// How a box has sent them here, if one has. A teleporter it has sent them by does not open: they stand where it
    /// does.
    pub sent: Option<Entrance>,
    /// What they alone are sent once the room has been described to them, such as what they may do in
    /// it. The room hands it on because only the room knows when that is.
    pub welcome: Vec<Packet>,
    /// The poll they are asked to take part in, if there is one.
    pub poll: Option<Packet>,
    /// What they alone are sent after everything else about the room.
    pub afterword: Vec<Packet>,
    /// How to reach them.
    pub client: C,
}

/// Something that goes for all bots of a room.
#[derive(Debug, Clone)]
pub enum BotRule {
    /// Whether they may walk, and pets do anything.
    MayWalk(bool),
    /// What barkeepers have, and what Frank says.
    Serve(Arc<[Serve]>, Arc<Manners>),
}

/// Where something new is meant to go in a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Placement {
    /// On the floor, with its corner on a square, facing some way.
    Floor(Position, Direction),
    /// On a wall.
    Wall(WallPlace),
}

/// What somebody gives something up for, which not everything will do for.
pub struct Purpose(Box<dyn FnOnce(&Item) -> bool + Send>);

impl Purpose {
    /// One that takes what this is true of. It must not wait: the whole room does.
    pub fn new(takes: impl FnOnce(&Item) -> bool + Send + 'static) -> Self {
        Self(Box::new(takes))
    }

    pub(super) fn takes(self, item: &Item) -> bool {
        (self.0)(item)
    }
}

impl fmt::Debug for Purpose {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Purpose").finish_non_exhaustive()
    }
}

/// What can be asked of a room. One that names a visit that is over is ignored.
#[derive(Debug)]
pub enum Command<C> {
    /// Somebody comes in, at the door.
    Enter(Box<Arrival<C>>),
    /// Somebody goes, to another room or out of the hotel. Their client is not shown the hotel view:
    /// whoever asks knows where they are going.
    Leave(VisitId),
    /// Somebody who is about to go comes back right away, to where they are now.
    KeepPlace(VisitId),
    /// Somebody may say nothing in the room until then, in seconds since 1970, or may again if that has been.
    Mute(VisitId, i64),
    /// The same, but nowhere in the hotel.
    Silence(VisitId, i64),
    /// Nobody but those with rights may say anything in the room, or everybody may again.
    Hush(bool),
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
    /// The same, in a bubble that looks like this.
    NotifyIn(VisitId, String, i32),
    /// This is different about somebody from now on.
    Introduce(VisitId, Box<Introduction>),
    /// Somebody puts something of theirs in the room. The [`Ledger`](super::Ledger) says what became
    /// of it, unless the room is gone before it could be put there.
    Place(VisitId, Box<Item>, Placement),
    /// Somebody moves something on the floor, or turns it.
    Move(VisitId, ItemId, Position, Direction),
    /// Somebody builds with something else from now on. Who may is for whoever asks to know.
    Build(VisitId, Tool),
    /// Somebody sets how high things are placed on a tile that says so.
    SetLevel(VisitId, ItemId, Level),
    /// Somebody puts something that is on the floor exactly somewhere.
    PutAt(VisitId, ItemId, ExactSpot),
    /// Somebody wants to rent something of theirs for longer, or, if this is so, to have it for good. It is
    /// answered with [`Entry::RentAsked`](super::Entry::RentAsked).
    AskRent(VisitId, ItemId, bool),
    /// Something is rented for so many seconds from now on, or, below zero, not any more.
    Rent(ItemId, i32),
    /// Somebody does something with furniture that shows more than a number.
    Adorn(VisitId, ItemId, Adorning),
    /// Somebody moves something on a wall.
    MoveOnWall(VisitId, ItemId, WallPlace),
    /// Somebody picks something up.
    PickUp(VisitId, ItemId),
    /// The same, but they are to be asked first if anything is lost by that.
    TryPickUp(VisitId, ItemId),
    /// Somebody picks up several things at once, out of the list of what is in the room.
    PickUpMany(VisitId, Vec<ItemId>),
    /// Somebody gives up something of theirs for good, if it is what they can give up for this.
    GiveUp(VisitId, ItemId, Purpose),
    /// Somebody opens a gift of theirs. The box may take its time to burst.
    Unwrap(VisitId, ItemId),
    /// Says who is awake, by [`Entry::Awake`](super::Entry::Awake) with the same number.
    CountAwake(u32),
    /// Looks for whoever goes by a number in the room, who is not who asks, and says what both are to
    /// it: [`Entry::Met`](super::Entry::Met).
    Meet(VisitId, i32),
    /// Has the clients see that somebody is trading, or is not any more.
    Trade(VisitId, bool),
    /// Somebody uses something.
    Use(VisitId, ItemId),
    /// Somebody clicks something, whether they may use it or not.
    Click(VisitId, ItemId),
    /// Somebody does something with a piece of furniture other than using it.
    Handle(VisitId, ItemId, Handling),
    /// Somebody sticks a note on a wall. The room answers with [`Entry::Placed`](super::Entry::Placed) or
    /// [`Entry::Refused`](super::Entry::Refused).
    Stick(VisitId, Box<Item>, WallPlace),
    /// Somebody writes on a note.
    WriteNote(VisitId, ItemId, Box<Writing>),
    /// Somebody reads a note.
    ReadNote(VisitId, ItemId),
    /// Somebody tears off a note or a photo.
    TearOff(VisitId, ItemId),
    /// Somebody does something with the dimmer of the room.
    Dim(VisitId, Dimming),
    /// Something that is [broken](super::Entry::Broken) is empty, and goes or is whole again. This was in it, if it is to
    /// appear in the room.
    BreakUp(ItemId, Option<Box<Item>>),
    /// Somebody uses up something of theirs. The room answers with [`Entry::UsedUp`](super::Entry::UsedUp), if they may.
    UseUp(VisitId, ItemId, End),
    /// Somebody wants something of the jukebox.
    Music(VisitId, MusicOrder),
    /// Somebody wants something of a screen.
    Screen(VisitId, ItemId, ScreenOrder),
    /// Everybody is asked this, for so many seconds.
    Quiz(String, u16),
    /// Somebody says yes or no to what everybody is asked.
    Vote(VisitId, bool),
    /// Somebody has pressed a pad of the soundboard, and everybody hears it.
    Press(VisitId, Box<Pad>),
    /// These discs are in a jukebox that has come into the room.
    LoadDiscs(ItemId, Vec<Disc>),
    /// Somebody uses something, and says which of the things it does. It matters to a jukebox only, which plays from that
    /// disc on.
    UseAt(VisitId, ItemId, i32),
    /// Somebody gives something another colour: how much red, green and blue there is in it.
    Recolour(VisitId, ItemId, Reach, [i32; 3]),
    /// Somebody wants something at a table that things are made on. The room answers with
    /// [`Entry::AtAltar`](super::Entry::AtAltar).
    AtAltar(VisitId, ItemId, Box<Craft>),
    /// Somebody wants to know who rents a space. The room answers with [`Entry::SpaceAsked`](super::Entry::SpaceAsked).
    AskSpace(VisitId, ItemId),
    /// Somebody wants to rent a space. The room answers with [`Entry::SpaceWanted`](super::Entry::SpaceWanted).
    WantSpace(VisitId, ItemId),
    /// Somebody ends the rent of a space, if they may.
    CancelSpace(VisitId, ItemId),
    /// Somebody has paid for a space, and rents it from now on.
    LetSpace(ItemId, Lease),
    /// This is on a statue from now on, for what somebody has promised.
    Promise(ItemId, Box<Engraving>),
    /// Somebody has this written on a trophy of theirs, which says who they are and when it was as well.
    Engrave(VisitId, ItemId, String),
    /// Somebody does not wait any longer for whoever has to open a box with them.
    CancelMystery(VisitId),
    /// The hotel has seen to a box that was [unlocked](super::Entry::Unlocked). If this is so both have what was in it,
    /// and otherwise nothing has happened.
    Unlocked(Pair, bool),
    /// The hotel has seen to something that was [used up](super::Entry::UsedUp). If this is so it is gone, and otherwise it
    /// stays what it was.
    Spent(ItemId, bool),
    /// The hotel has seen to something that was given up [for something else](super::End). It is gone, and everybody
    /// sees this.
    Reveal(ItemId, Vec<Packet>),
    /// Somebody looks like this from now on.
    Appear(VisitId, String, Gender),
    /// Somebody wants to know something about whoever goes by a number in the room, who may be themselves. If there is
    /// such a person the room answers with [`Entry::Identified`](super::Entry::Identified).
    Identify(VisitId, i32),
    /// Somebody has an effect from now on, and wears it.
    Endow(VisitId, Endowment),
    /// A box that was [opened](super::Entry::UsedUp) is empty: this was in it.
    Unpack(ItemId, Box<Unpacked>),
    /// Where a teleporter leads that somebody is in, as the room has [asked](super::Entry::Boarded).
    Lead(VisitId, Lead),
    /// Somebody wants two teleporters to lead to each other.
    Relink(VisitId, ItemId, ItemId),
    /// They do, from now on.
    Link(VisitId, ItemId, ItemId),
    /// These teleporters lead nowhere any more, if they are here.
    Unlink(Vec<ItemId>),
    /// The room is where this group is at home from now on, or no group if it is zero.
    BelongTo(i32),
    /// Something is asked of its wired.
    Wired(WiredCommand),
    /// Something is asked of its chests.
    Chests(ChestCommand),
    /// Somebody clears the room of furniture. If it is theirs, everything goes back to its owner, and
    /// otherwise only what they own themselves. Notes on the wall stay.
    PickAll(VisitId),
    /// Takes everything out that is on loan from the builders' club, if they are at home here or see to its group. It
    /// goes back to nobody.
    ReturnLoans(VisitId),
    /// Somebody clears the room of what is not their own, if it is their room or their group's.
    EjectAll(VisitId),
    /// Everything that is in the room goes back to its owners, but for notes on the wall.
    ReturnAll,
    /// Everything of a user's that is in the room goes back to them, but for notes on the wall. They need
    /// not be there.
    ReturnTo(i32),
    /// What somebody may do in the room is something else from now on.
    Entitle(VisitId, Rights, WiredPass),
    /// Somebody shows another group with their name from now on, or none, and the room hears of it if
    /// that is so.
    Wear(VisitId, Option<Group>, bool),
    /// Somebody has this many points for what they have achieved from now on, and everybody sees it. They are told this
    /// first, if there is something: which badges they wear by then.
    Honour(VisitId, i32, Option<Packet>),
    /// A group has come to be called something else, or has another badge.
    KnowGroup(Group),
    /// The furniture of a group comes to look like this, and everybody sees it at once if that is so.
    Dress(Arc<Crest>, bool),
    /// Something else opens for somebody from now on, and these are the groups they are in.
    HandKeys(VisitId, Keys, Vec<i32>),
    /// Somebody is something else in the group of the room from now on, and everybody hears of it if
    /// that is so.
    Enrol(VisitId, GroupRole, bool),
    /// Somebody's client understands more of what wired does, or less.
    Understand(VisitId, Understanding),
    /// Somebody is made to do something.
    Order(VisitId, Order),
    /// Somebody does something by a button of their client.
    Gesture(VisitId, Gesture),
    /// Somebody wants to know the tags of whoever goes by this number in the room.
    ShowTags(VisitId, i32),
    /// Somebody makes somebody else go somewhere: the first the second.
    Shove(VisitId, VisitId, Box<Shove>),
    /// Somebody is still there, and is to be told by this client what they were told by another.
    Reconnect(VisitId, C),
    /// Nobody sees somebody from now on, or they come in by the door again if this is not so.
    Vanish(VisitId, bool),
    /// Is a crocodile to whoever is here, and hears this. Those who come in later see a person.
    Crickey(VisitId, Box<Line>),
    /// Somebody looks like an animal from now on.
    TakeShape(VisitId, Shape),
    /// Somebody else, or nobody, goes, dances and waves from now on when they want to do so themselves.
    LeadOn(VisitId, Option<VisitId>),
    /// Somebody wants to know everything about a piece of furniture, which they have clicked for it to have this state.
    /// The room answers with [`Entry::LookedInto`](super::Entry::LookedInto).
    LookInto(VisitId, ItemId, i32),
    /// Somebody has clicked a piece of furniture that may be hidden from them. If it is on the floor, the room answers
    /// with [`Entry::Sought`](super::Entry::Sought).
    Seek(VisitId, ItemId),
    /// Whether nobody who comes in sees the wired of the room from now on.
    HideWired(bool),
    /// Somebody wants to know what a square is like.
    Survey(VisitId, Question),
    /// Whether people may walk diagonally from now on.
    AllowDiagonals(bool),
    /// How many cycles rollers rest from now on, or `-1` for them to stand still.
    SetRollerSpeed(i32),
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
    /// Something about bots goes differently from now on.
    RuleBots(BotRule),
    /// What is settled about furniture that people step onto is something else from now on.
    Equip(Arc<Gear>),
    /// Somebody puts a pet of theirs in the room, on a square or wherever there is space beside them.
    /// The [`Ledger`](super::Ledger) says what became of it, as for furniture.
    PlacePet(VisitId, Box<Pet>, Option<Position>, Licence),
    /// Somebody sets a pet down somewhere else, or turns it.
    MovePet(VisitId, PetId, Position, Direction),
    /// Somebody takes a pet out of the room.
    TakePet(VisitId, PetId, Licence),
    /// Somebody goes to scratch a pet. The [`Ledger`](super::Ledger) hears when they are there.
    ///
    /// Unless they may, they only do if it is a plant.
    ScratchPet(VisitId, PetId, bool),
    /// Somebody has scratched a pet, and may.
    PetScratched(PetId, i32),
    /// Somebody goes to give a pet what they hold.
    GivePet(VisitId, PetId),
    /// Somebody draws a new floor plan for the room. The [`Ledger`](super::Ledger) says whether anything is in the way.
    Redraw(VisitId, Box<Redrawing>),
    /// Somebody who draws a floor plan wants to know where there is furniture.
    ShowSquaresTaken(VisitId),
    /// Nobody says these words in the room from now on, and people may say all others.
    BanWords(Vec<String>),
    /// Somebody puts away what they hold.
    PutAway(VisitId),
    /// Somebody wants to respect this user. The [`Ledger`](super::Ledger) hears of it if they are here and can be.
    WantToRespect(VisitId, i32),
    /// Somebody has respected this user, whom people have respected so often now.
    Respected(VisitId, i32, i32),
    /// Somebody goes up to somebody, to give them what they hold.
    HandTo(VisitId, i32),
    /// Somebody wants to know how a pet is, at some time in seconds since 1970.
    InspectPet(VisitId, PetId, i64),
    /// Somebody wants to know what a pet can do.
    AskPet(VisitId, PetId),
    /// Somebody calls a pet something else, by a name the hotel has nothing against.
    RenamePet(VisitId, PetId, String),
    /// Somebody does something with a horse.
    Groom(VisitId, PetId, Grooming),
    /// Somebody does something for a plant.
    Garden(VisitId, PetId, Gardening),
    /// Somebody wants something with two plants, of which these are the seeds.
    Court(VisitId, [PetId; 2], Courting, Seeds),
    /// Somebody wants something with a nest that two pets are in to breed.
    Nest(VisitId, ItemId, NestOrder),
    /// What came of planting a seed. `None` is nothing.
    Sprout(ItemId, Option<Box<Pet>>),
    /// What came of two pets in a nest. `None` is nothing.
    Born(Box<Litter>, Option<Box<Pet>>),
    /// This is what is left of a plant, where it stood.
    LeaveCompost(Box<FloorItem>),
    /// Somebody has other words for what pets can do from now on.
    NameTricks(VisitId, Words),
    /// The kinds of animals there are, which have changed.
    KnowSpecies(Arc<[Arc<Species>]>),
    /// The furniture that has changed, by its number in the catalogue. Everybody is told how high everything is now.
    Redefine(Arc<HashMap<i32, Arc<Definition>>>),
    /// Something about being filmed.
    Film(Filming),
    /// It is filled to see how much it can carry, or emptied of that.
    Load(LoadCommand),
    /// Nobody is to come in any more. If nobody is there it closes in the next cycle, as it does by itself after a while.
    CloseUp,
    /// Everything is to be written down as it is now. This is dropped after that, and also if there is no such room.
    WriteDown(Box<dyn Any + Send>),
}
