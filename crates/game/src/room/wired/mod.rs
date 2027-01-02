//! Wired going off.
//!
//! The [boxes](crate::furniture::wired) of a room wait for things to [happen](event). Whatever does is
//! held against every [trigger](triggers) that waits for its sort, and where one has got what it waits
//! for, its [stack] [goes off](run): the [conditions] beside it are looked at, and the
//! [effects] do what they do.
//!
//! # One thing after the other
//!
//! What an effect does may itself be what another trigger waits for. That one has its turn when
//! everything that came of the first thing is done, not in the middle of it. Clients are told of it all
//! [at the end](news).
//!
//! Among the effects there can be [selectors](selection), which [find](seek) the furniture and the people
//! that the others [are about](sources), and one of them can have stacks go off that lie elsewhere, by a
//! [signal](signals).
//!
//! # Furniture on the move
//!
//! Some [effects](movers) have furniture go somewhere, and it may run into people on its way, which is
//! another thing a trigger can wait for. How a piece [gets there](moves) is the same for all of them.
//!
//! # People on the move
//!
//! Others have [people](bidding) go somewhere. They are [pushed](pushing) or put on furniture, or furniture
//! [comes to them](following) and goes along as they walk. Some are [held](freezing) where they are, and go
//! nowhere by themselves until they are let go.
//!
//! # Variables
//!
//! People, furniture and the room can have [variables], which effects change and conditions look
//! at, and a trigger can wait for that. Messages can [say](wording) what they are, and what somebody says
//! can be one.
//!
//! # Time
//!
//! Effects can wait, and triggers wait for a time. Both count in [pulses](clock) of a twentieth of a
//! second, and are seen to at the beginning of each cycle, before anybody takes a step.
//!
//! # No end of it
//!
//! Two stacks can have each other go off for ever. How often one thing may lead to another, how much is
//! done in a second and how often one person may set something off all have [limits](meter); what goes
//! beyond them does not happen.

mod approaching;
mod bidding;
mod bots;
mod chests;
pub(super) mod clock;
mod command;
mod conditions;
mod contracts;
mod copying;
mod directives;
mod effects;
mod environment;
mod event;
mod film_packet;
mod filming;
mod following;
mod foreseeing;
mod freezing;
mod games;
mod gauges;
mod gifts;
mod gravity;
mod happenings;
mod keys;
mod labels;
mod links;
mod look_packet;
mod looks;
mod media;
mod memory;
mod menu;
mod meter;
mod monitor;
mod movers;
mod moves;
mod news;
mod noting;
mod order;
mod packet;
mod passes;
mod persons;
mod places;
mod progress;
pub(super) mod provisions;
mod pushing;
mod rankings;
mod restoring;
mod riders;
mod run;
mod seek;
mod selection;
mod setting;
mod shots;
mod signals;
mod sources;
mod stack;
mod styling;
mod supplies;
mod taps;
mod teleport;
mod treating;
mod triggers;
mod tuning;
mod variables;
mod windows;
mod wording;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use approaching::Search;
use bots::{Delivery as Carrying, Tail};
use clock::Clock;
pub use command::WiredCommand;
pub use copying::{Appraisal, Construction, Fate, Finding, Material, Spare, Supplies};
use environment::Environment;
pub use event::Who;
pub(super) use event::{Cause, Event};
pub(super) use filming::View;
use following::Follower;
use gauges::Gauges;
pub use gifts::PrizeCall;
use gravity::Gravity;
pub use gravity::GravityRules;
use jiff::tz::TimeZone;
use keys::Renewals;
use links::Links;
pub use links::{Delivery, Errand, LinkRules, LinkStanding, LinkWish, Shipment};
pub use looks::LookLimits;
use looks::Looks;
use memory::{Memory, Numbers};
pub use menu::MenuOf;
pub(super) use meter::Ration;
use meter::{Chain, Meter};
use monitor::Unmet;
pub use monitor::{About, LogLevel, LogQuery, Monitor, MonitorRules, MonitorWish, Trouble};
use news::News;
use passes::Passed;
pub use progress::{Advancement, Gain};
pub use provisions::{Bequest, Dispatch, Exit, OtherRoom, Provision, Stock};
use pushing::{Arrival, Departing};
pub use rankings::BoardWish;
use rankings::Rankings;
pub(super) use setting::{DARK, is_box};
use shots::Shots;
use signals::Reception;
use stack::{Laid, Scene};
pub(super) use taps::Taps;
pub use taps::Telling;
use teleport::Traveller;
use variables::commons::Commons;
pub use variables::commons::{Loan, Needs, SharedNews, Told};
use variables::folds::Fold;
use variables::scopes::{Luggage, Scopes};
pub use variables::{
    ByHand, CellQuery, Change, Face, Held, HolderQuery, Keeper, PieceWish, SetNumber, TableEntry,
    ToolWish, Upkeep, VariableEntry, WebCall, WebRoom, WebSort, WebVariable,
};
use variables::{Faces, Overviews, Strides, Values};
use windows::Windows;
use wording::Caught;

use super::Room;
use super::bearing::Bearing;
use super::colouring::Paint;
use super::syllabus::Syllabus;
use super::visitor::{Client, Departure, VisitId};
use crate::floor::Position;
use crate::furniture::wired::contract::Wares;
use crate::furniture::wired::{Action, Bounty, FormLimits, Freeze, Setup, Wardrobe};
use crate::furniture::{
    Arrangement, Articles, FloorItem, Footing, Hues, ItemId, Nature, Rule, Teleporter,
};
use crate::walking::Unit;

/// How many things may wait for their turn while others are seen to.
const MOST_WAITING: usize = 1_000;

/// How long dice roll that boxes throw, in thousandths of a second.
const ROLLS_FOR: u32 = 1_500;

/// What a window looks like in which a box tells somebody something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlertLooks {
    /// Like any other.
    #[default]
    Usual,
    /// As it did in the past.
    Old,
}

/// What holds for the wired of a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WiredRules {
    /// How far people may go in setting boxes.
    pub limits: FormLimits,
    /// What somebody reads whom nobody can show out, when wired tries.
    pub unkickable: String,
    /// What the owner of the room reads then.
    pub owner_unkickable: String,
    /// By which clocks boxes go that ask what time it is.
    pub zone: TimeZone,
    /// How much may go through its Links.
    pub links: LinkRules,
    /// How many extras may show what variables are beside whoever has them.
    pub gauges: usize,
    /// Whether people deal only with chests of whoever has the effect that has them do so.
    pub own_chests_only: bool,
    /// The furniture there is in the hotel, for contracts.
    pub wares: Arc<Wares>,
    /// The same, for boxes that have more of it made.
    pub articles: Articles,
    /// The colours of furniture of which each is a piece of its own.
    pub hues: Hues,
    /// Whether whoever comes in does not see the boxes, and none of them lights up.
    pub hides_boxes: bool,
    /// The achievements wired may get people further with, if an extra of the room names them as well.
    pub achievements: Arc<BTreeSet<String>>,
    /// The quests and the tasks of the day there are.
    pub syllabus: Arc<Syllabus>,
    /// Of how much a room remembers that it looks otherwise than it is.
    pub looks: LookLimits,
    /// How its furniture falls that wired has fall.
    pub gravity: GravityRules,
    /// For whom an effect rests.
    pub rests: Rests,
    /// The effects that boxes can have people wear.
    pub wardrobe: Arc<Wardrobe>,
    /// What the windows look like in which boxes tell people something.
    pub alerts: AlertLooks,
    /// How much it may do, and from when on that is too much.
    pub monitor: MonitorRules,
    /// How many variables a person or a piece of furniture can have.
    pub held: usize,
}

impl Default for WiredRules {
    fn default() -> Self {
        Self {
            limits: FormLimits::default(),
            unkickable: "I'm unkickable".to_owned(),
            owner_unkickable: "I'm the room owner".to_owned(),
            zone: TimeZone::UTC,
            links: LinkRules::default(),
            gauges: gauges::USUAL_MOST,
            own_chests_only: false,
            wares: Arc::default(),
            articles: Articles::default(),
            hues: Hues::default(),
            hides_boxes: false,
            achievements: Arc::default(),
            syllabus: Arc::default(),
            looks: LookLimits::default(),
            gravity: GravityRules::default(),
            rests: Rests::default(),
            wardrobe: Arc::default(),
            alerts: AlertLooks::Usual,
            monitor: MonitorRules::default(),
            held: variables::USUALLY_HELD,
        }
    }
}

/// For whom an effect rests that does so for a while after it has gone off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Rests {
    /// For everybody.
    #[default]
    ForAll,
    /// For whoever it went off for, if it needs somebody.
    ForEach,
}

/// What somebody may set the boxes in a room to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sway {
    /// Nothing: they may not set them.
    #[default]
    Nothing,
    /// Anything but who has rights in the room.
    Most,
    /// Anything.
    Everything,
}

/// What somebody may do with wired in a room, and it with them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each says something of its own that somebody may do"
)]
pub struct WiredPass {
    /// Whether they may see what the boxes are set to.
    pub may_look: bool,
    /// Whether they may set them, and to what.
    pub may_set: Sway,
    /// Whether it cannot show them out.
    pub is_unkickable: bool,
    /// What they may have boxes give people.
    pub bounty: Bounty,
    /// Whether they only try the room out, and build nothing in it.
    pub is_testing: bool,
    /// Whether they try the room out at all, which whoever may move furniture anywhere does while they build as ever.
    pub tries_out: bool,
    /// Whether every room is as good as theirs, and so is every box in one.
    pub owns_all: bool,
}

/// What somebody's client understands of how furniture and people move. It is told of nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Understanding {
    /// That furniture goes along a curve, or is seen to go further than it does.
    pub bends: bool,
    /// That people jump.
    pub jumps: bool,
    /// That one sees less of furniture than there is.
    pub veils: bool,
}

/// How many people and rooms there are in the hotel, which messages can say.
///
/// The hotel keeps it, and every room reads it whenever it likes.
#[derive(Debug, Default)]
pub struct Census {
    people: AtomicUsize,
    rooms: AtomicUsize,
}

impl Census {
    /// So many people are in the hotel now.
    pub fn count_people(&self, people: usize) {
        self.people.store(people, Ordering::Relaxed);
    }

    /// So many rooms are open now.
    pub fn count_rooms(&self, rooms: usize) {
        self.rooms.store(rooms, Ordering::Relaxed);
    }

    /// How many people are in the hotel.
    #[must_use]
    pub fn people(&self) -> usize {
        self.people.load(Ordering::Relaxed)
    }

    /// How many rooms are open.
    #[must_use]
    pub fn rooms(&self) -> usize {
        self.rooms.load(Ordering::Relaxed)
    }
}

/// A box in the room.
#[derive(Debug)]
struct Placed {
    setup: Arc<Setup>,
    /// Nobody has set it yet.
    is_fresh: bool,
    /// What it has picked that somebody has taken up. It may be back by now.
    away: BTreeSet<ItemId>,
    memory: Memory,
}

impl Placed {
    /// What it is set to, but for furniture that has been taken up and is not back.
    fn setup_here(&self, arrangement: &Arrangement) -> Arc<Setup> {
        let mut setup = Arc::clone(&self.setup);
        let away = self.away.iter();
        for id in away.filter(|id| arrangement.item(**id).is_none()) {
            Arc::make_mut(&mut setup).forget(*id);
        }
        setup
    }
}

/// Effects that wait before they go off.
#[derive(Debug)]
struct Late {
    scene: Scene,
    /// Whether its selectors look again, for they could not when it was set off and no box has asked since what they
    /// would have found.
    looks_again: bool,
    /// The variables they have with them.
    luggage: Luggage,
    /// Whether what they do to the same number is put together.
    folds: bool,
    /// Whether there is only one, of a stack that does not go in order. It does what it does by itself.
    is_alone: bool,
    effects: Vec<ItemId>,
    /// The boxes without which none of them does anything any more.
    needs: Vec<ItemId>,
}

/// Something that is to happen later.
#[derive(Debug)]
enum Job {
    /// Effects go off that have waited.
    Act(Box<Late>),
    /// Somebody who is about to be taken somewhere stands still.
    Halt(Who),
    /// What is where they are taken to counts as walked onto, though they are not there yet.
    WalkAhead(Who, Position),
    /// They are about to be there, and are taken nowhere else any more.
    Bind(Who),
    /// They are there. Whether they have walked onto what is there is only said now.
    Land(Who, Position, bool),
    /// What nothing holds up falls.
    Fall,
    /// Somebody stops glowing.
    Fade(Who),
    /// Somebody is shown out.
    Kick(VisitId),
    /// Somebody has got where they were moved to.
    Arrive(Arrival),
    /// Clients hear that they are there.
    ComeToRest(Who, Position),
    /// Clients hear once more how they sit or lie there.
    ShowResting(Who, Position),
    /// Somebody goes on to where they were walking before they were moved.
    WalkOn(Departing),
    /// Somebody is let go who was held where they were.
    Thaw(VisitId),
    /// A bot that brings somebody something looks where they are.
    Deliver(Carrying),
    /// One that goes after somebody does.
    Tail(Tail),
    /// Somebody goes to another room, or to another teleporter.
    Go(VisitId, Exit),
    /// A dice comes to rest that was to do so in this pulse, if it has not been picked up.
    Settle(ItemId, u64),
    /// It is seen to what has become of everything that flies.
    WatchShots,
}

/// What wired makes of something that is said.
#[derive(Debug, Clone, Default)]
struct Hearing {
    /// Whether signals wait until it has been heard.
    keeps_signals: bool,
    /// Whether a stack has gone off for it that keeps it from being heard.
    is_hushed: bool,
    /// Who hears it, if one has said so.
    audience: Option<Audience>,
}

/// Who hears a line besides whoever has said it.
#[derive(Debug, Clone, Default)]
pub(super) struct Audience {
    who: BTreeSet<Who>,
    /// The colour of the mark on it, by the client's number.
    colour: i32,
}

impl Audience {
    /// Whether some visitor does.
    pub(super) fn has(&self, visit: VisitId) -> bool {
        self.who.contains(&Who::Visitor(visit))
    }

    /// The colour of the mark on it.
    pub(super) fn mark(&self) -> Option<u8> {
        u8::try_from(self.colour).ok()
    }
}

/// What has come of a line that wired has heard.
#[derive(Debug, Default)]
pub(super) struct Answer {
    /// Whether nobody else is to hear it, but for those who are.
    pub(super) is_hidden: bool,
    /// Who hears it, if that is not whoever is near.
    pub(super) audience: Option<Audience>,
}

/// Something that is noticed as everybody has their turn, and told of when all have.
#[derive(Debug)]
enum Noted {
    /// Somebody has sat down or got up.
    Acted(VisitId, Action),
    /// Something else has become of them.
    Befell(Cause, VisitId),
}

/// The wired of a room.
#[derive(Debug)]
pub(super) struct Wired {
    boxes: BTreeMap<ItemId, Placed>,
    /// The triggers that wait for each sort of thing.
    listening: BTreeMap<Cause, BTreeSet<ItemId>>,
    clock: Clock,
    meter: Meter,
    chain: Chain,
    reception: Reception,
    links: Links,
    /// What is being done because something has come out of a Link.
    errand: Option<Errand>,
    /// The line that is being answered.
    line: Hearing,
    /// What is planned, by the pulse it is due in and then the order it was planned in.
    planned: BTreeMap<(u64, u64), Job>,
    next_plan: u64,
    /// What has happened while something else was being seen to, and how deep in the middle of other things that was.
    waiting: VecDeque<(Event, u32)>,
    is_busy: bool,
    /// Whether what effects have wired hear is heard at once, as it is when time had something go off.
    is_prompt: bool,
    /// Whether effects go off that have waited. What they have signalled while something else that comes of
    /// them is seen to is heard when all of them are done.
    is_late: bool,
    /// The effect that is just doing something, if one is.
    acting: Option<ItemId>,
    news: News,
    /// How many times a stack has gone off, or tried to.
    last_firing: u64,
    travellers: BTreeMap<Who, Traveller>,
    /// Who is held where they are, and how.
    frozen: BTreeMap<VisitId, Freeze>,
    /// Who has been put somewhere in this cycle, and does not walk away again by a click they made before
    /// they saw it.
    deafened: BTreeSet<VisitId>,
    /// The furniture that goes along with people who walk.
    followers: Vec<Follower>,
    /// The cycle people last took steps in.
    stepped_in: u64,
    /// How much the bots of the room have said for it.
    ration: Ration,
    /// When the room was last told that a box can use none of its chests.
    warned_at: Option<u64>,
    /// When whoever has rights was last told that a box cannot do something, by the key of what they read.
    failed_at: BTreeMap<&'static str, u64>,
    /// How much furniture has been asked of the hotel that is not there yet, by times.
    orders: u8,
    search: Search,
    /// What those looked like before that a box has dressed.
    undressed: BTreeMap<VisitId, String>,
    census: Arc<Census>,
    values: Values,
    commons: Commons,
    /// How often a box has been set, put down or taken away.
    settings: u64,
    /// The variables of the stacks that are going off.
    scopes: Scopes,
    /// What those of them want done with numbers whose effects go off at once, the innermost last.
    folds: Vec<Fold>,
    /// How many things are being seen to in the middle of one another.
    nesting: u32,
    gravity: Gravity,
    gauges: Gauges,
    rankings: Rankings,
    renewals: Renewals,
    /// Where people are to be once the effects are done that say so.
    strides: Strides,
    /// What clients know of the boxes there are, and how often one had been set by then. Nothing yet if it has not been told of
    /// that the room is open.
    environment: Option<(u64, Environment)>,
    /// The boxes about quests and tasks of the day.
    pursuits: BTreeSet<ItemId>,
    /// The day those of the day are of, counted from 1970.
    day: i64,
    /// How all looks that looks otherwise than it is.
    looks: Looks,
    /// The windows people have open.
    windows: Windows,
    /// The number of the last bubble on somebody's view.
    last_bubble: i32,
    /// The dice that roll because boxes have thrown them, and the pulses they come to rest in.
    rolling: BTreeMap<ItemId, u64>,
    /// What has been thrown.
    shots: Shots,
    /// How much it has given another colour of late.
    pub(super) paint: Paint,
    /// What people have done as they walk, which is told of when everybody has had their turn.
    acts: Vec<Noted>,
    /// The boxes that have let somebody by since that was written down.
    passed: Passed,
    /// How it gets on, for whoever builds with it.
    monitor: Monitor,
    /// What the stacks that are going off have not found, the innermost last.
    unmet: RefCell<Vec<Unmet>>,
    /// What clients have been told of the variables.
    telling: Overviews,
    /// Who people are who are not here.
    faces: Faces,
    /// What tells how long stacks take, if anything does.
    stopwatch: Option<fn() -> Duration>,
}

impl Wired {
    /// No wired at all.
    pub(super) fn none() -> Self {
        Self {
            boxes: BTreeMap::new(),
            listening: BTreeMap::new(),
            clock: Clock::new(),
            meter: Meter::default(),
            chain: Chain::default(),
            reception: Reception::default(),
            links: Links::default(),
            errand: None,
            line: Hearing::default(),
            planned: BTreeMap::new(),
            next_plan: 0,
            waiting: VecDeque::new(),
            is_busy: false,
            is_prompt: false,
            is_late: false,
            acting: None,
            news: News::default(),
            last_firing: 0,
            travellers: BTreeMap::new(),
            frozen: BTreeMap::new(),
            deafened: BTreeSet::new(),
            followers: Vec::new(),
            stepped_in: 0,
            ration: Ration::default(),
            warned_at: None,
            failed_at: BTreeMap::new(),
            orders: 0,
            search: Search::default(),
            undressed: BTreeMap::new(),
            census: Arc::default(),
            values: Values::default(),
            commons: Commons::default(),
            settings: 0,
            scopes: Scopes::default(),
            folds: Vec::new(),
            nesting: 0,
            gravity: Gravity::default(),
            gauges: Gauges::default(),
            rankings: Rankings::default(),
            renewals: Renewals::default(),
            strides: Strides::default(),
            pursuits: BTreeSet::new(),
            day: 0,
            looks: Looks::default(),
            windows: Windows::default(),
            last_bubble: 0,
            rolling: BTreeMap::new(),
            shots: Shots::default(),
            paint: Paint::default(),
            acts: Vec::new(),
            environment: None,
            passed: Passed::default(),
            monitor: Monitor::default(),
            unmet: RefCell::default(),
            telling: Overviews::default(),
            faces: Faces::default(),
            stopwatch: None,
        }
    }

    /// The same where there may be so much of it.
    pub(super) fn under(rules: &WiredRules) -> Self {
        Self {
            monitor: Monitor::new(rules.monitor),
            ..Self::none()
        }
    }

    /// How many seconds the room has been open.
    pub(super) const fn seconds_open(&self) -> u64 {
        self.clock.cycle().div_euclid(2)
    }

    /// The pulse it is.
    pub(super) const fn now(&self) -> u64 {
        self.clock.now()
    }

    /// The pulse it is as far as what clients see goes. What somebody does between two cycles counts as done when
    /// the first of them began.
    pub(super) const fn seen(&self) -> u64 {
        self.clock.seen()
    }

    /// A dice has been thrown.
    pub(super) fn roll(&mut self, id: ItemId) {
        let due = self.clock.after(clock::pulses(ROLLS_FOR));
        self.rolling.insert(id, due);
        self.plan(due, Job::Settle(id, due));
    }

    /// Whether a dice rolls that a box has thrown.
    pub(super) fn is_rolling(&self, id: ItemId) -> bool {
        self.rolling.contains_key(&id)
    }

    /// The pulse this cycle began with.
    pub(super) const fn cycle_began(&self) -> u64 {
        self.clock.cycle_began()
    }

    /// Somebody is about to do something.
    pub(super) const fn interrupt(&mut self) {
        self.clock.interrupt();
    }

    /// The room begins a cycle, after so many that have been left out, and does something before wired does anything.
    pub(super) const fn begin_cycle(&mut self, left_out: u32) {
        self.clock.begin_late(left_out);
    }

    /// Whether a stack is going off.
    pub(super) const fn is_at_work(&self) -> bool {
        self.is_busy
    }

    /// Something else is about to happen than what has just been.
    pub(super) const fn begin(&mut self) {
        self.clock.begin();
    }

    /// Everybody has had their turn to take a step.
    pub(super) const fn have_stepped(&mut self) {
        self.stepped_in = self.clock.cycle();
    }

    /// Somebody has done something in their turn. That is for when everybody has had theirs.
    pub(super) fn note_act(&mut self, visit: VisitId, action: Action) {
        self.acts.push(Noted::Acted(visit, action));
    }

    /// Something else has become of somebody in their turn.
    pub(super) fn note_deed(&mut self, cause: Cause, visit: VisitId) {
        self.acts.push(Noted::Befell(cause, visit));
    }

    /// Somebody does not walk anywhere by the next click they make in this cycle.
    fn deafen(&mut self, visit: VisitId) {
        self.deafened.insert(visit);
    }

    /// Whether a click of somebody comes to nothing. The next one does not.
    pub(super) fn swallows_click(&mut self, visit: VisitId) -> bool {
        self.deafened.remove(&visit)
    }

    /// Somebody has left the room.
    pub(super) fn part_with(&mut self, visit: VisitId) {
        self.frozen.remove(&visit);
        self.deafened.remove(&visit);
        self.looks.part_with(visit);
        self.windows.part_with(visit);
        let who = Who::Visitor(visit);
        self.followers.retain(|follower| follower.who != who);
    }

    /// Whether any trigger waits for something of this sort.
    pub(super) fn waits_for(&self, cause: Cause) -> bool {
        self.listening
            .get(&cause)
            .is_some_and(|triggers| !triggers.is_empty())
    }

    /// Whether any waits for somebody to say something.
    pub(super) fn hears_lines(&self) -> bool {
        self.waits_for(Cause::Said) || self.waits_for(Cause::SaidName)
    }

    /// The number of the next bubble on somebody's view.
    const fn next_bubble(&mut self) -> i32 {
        self.last_bubble = if self.last_bubble >= i32::MAX - 1 {
            1
        } else {
            self.last_bubble + 1
        };
        self.last_bubble
    }

    /// The number of the next time a stack goes off.
    const fn next_firing(&mut self) -> u64 {
        self.last_firing += 1;
        self.last_firing
    }

    /// What a box is set to.
    fn setup(&self, id: ItemId) -> Option<&Arc<Setup>> {
        self.boxes.get(&id).map(|placed| &placed.setup)
    }

    /// What the variables were an extra goes by, if it has done so already since a stack went off.
    fn numbers_kept(&self, id: ItemId, firing: u64) -> Option<Numbers> {
        self.boxes.get(&id)?.memory.numbers(firing)
    }

    fn memory(&mut self, id: ItemId) -> Option<&mut Memory> {
        self.boxes.get_mut(&id).map(|placed| &mut placed.memory)
    }

    /// How many cycles have gone by since the clocks were started.
    const fn elapsed(&self) -> u64 {
        self.clock.elapsed()
    }

    /// Puts a box in the room, or sets it.
    fn install(&mut self, id: ItemId, mut setup: Setup, is_fresh: bool) {
        let passed = setup.take_passed();
        self.settings = self.settings.wrapping_add(1);
        self.stop_listening(id);
        self.stop_referring(id);
        self.gauges.note(id, &setup);
        self.rankings.note(id, &setup);
        if matches!(setup, Setup::Pursuit(_)) {
            self.pursuits.insert(id);
        }
        if let Setup::Reference(reference) = &setup {
            self.commons.refer(id, reference);
        }
        if let Some(trigger) = stack::trigger(&setup) {
            let listening = self.listening.entry(trigger.cause()).or_default();
            listening.insert(id);
        }
        let placed = self.boxes.entry(id).or_insert_with(|| Placed {
            setup: Arc::new(Setup::fresh(setup.kind())),
            is_fresh,
            away: BTreeSet::new(),
            memory: Memory::default(),
        });
        placed.memory.wind(&setup, &self.clock);
        placed.memory.set_out_anew();
        placed.memory.passes.begin(&setup, passed);
        if *placed.setup != setup {
            placed.memory.await_anew();
        }
        placed.setup = Arc::new(setup);
        placed.is_fresh = is_fresh;
        placed.away.clear();
    }

    fn stop_referring(&mut self, id: ItemId) {
        if let Some(placed) = self.boxes.get(&id)
            && let Setup::Reference(reference) = &*placed.setup
        {
            self.commons.refer_no_more(id, reference);
        }
    }

    fn stop_listening(&mut self, id: ItemId) {
        for triggers in self.listening.values_mut() {
            triggers.remove(&id);
        }
    }

    /// Something that was picked for boxes will never be in the room again, and they do without it.
    pub(super) fn unpick(&mut self, id: ItemId) {
        for placed in self.boxes.values_mut() {
            if placed.setup.mentions(id) {
                Arc::make_mut(&mut placed.setup).forget(id);
            }
        }
    }

    /// Something has left the room. If it was a box it is gone. Where it was picked for others it still is, though they
    /// do without it for as long as it is away.
    pub(super) fn forget(&mut self, id: ItemId) {
        self.settings = self.settings.wrapping_add(1);
        self.stop_referring(id);
        self.boxes.remove(&id);
        self.passed.forget(id);
        self.gravity.let_go(id);
        self.gauges.forget(id);
        self.rankings.forget(id);
        self.renewals.forget(id);
        self.pursuits.remove(&id);
        self.looks.forget(id);
        self.rolling.remove(&id);
        self.shots.forget(id);
        self.stop_listening(id);
        self.followers
            .retain(|follower| follower.item != id && follower.effect != id);
        for placed in self.boxes.values_mut() {
            placed.memory.forget(id);
            if placed.setup.mentions(id) {
                placed.away.insert(id);
            }
        }
    }

    /// These are about to leave the room, and what of them are boxes. They were never picked for each other, so that need
    /// not be looked at for every two of them.
    pub(super) fn forget_all(&mut self, ids: &[ItemId]) {
        for id in ids {
            self.boxes.remove(id);
        }
    }

    /// Starts the clocks of the room again.
    fn reset_timers(&mut self) {
        let start = self.clock.reset();
        for id in self.listening.get(&Cause::Time).into_iter().flatten() {
            if let Some(placed) = self.boxes.get_mut(id) {
                placed.memory.rewind(start);
            }
        }
    }

    /// Plans something for a pulse.
    fn plan(&mut self, due: u64, job: Job) {
        self.planned.insert((due, self.next_plan), job);
        self.next_plan += 1;
    }

    /// Has every effect that waits go off this much later. What has begun already comes to its end all the same.
    fn put_off(&mut self, pulses: u64) {
        let planned = std::mem::take(&mut self.planned).into_iter();
        let later = planned.map(|((due, order), job)| {
            let by = if matches!(job, Job::Act(..)) {
                pulses
            } else {
                0
            };
            ((due.saturating_add(by), order), job)
        });
        self.planned = later.collect();
    }

    /// The next thing that is due by now.
    fn next_due(&mut self) -> Option<Job> {
        let first = self.planned.first_entry()?;
        let job = (first.key().0 <= self.clock.now()).then(|| first.remove())?;
        if matches!(job, Job::Act(_)) {
            self.monitor.end_wait();
        }
        Some(job)
    }
}

/// Where everybody was, to see who has gone where.
#[derive(Debug, Default)]
pub(super) struct Whereabouts(Vec<(Who, Position)>);

impl<C: Client> Room<C> {
    /// Something has happened.
    pub(super) fn happen(&mut self, event: Event) {
        let step = (event.cause == Cause::WalkedOn).then(|| Event {
            cause: Cause::SteppedOn,
            ..event.clone()
        });
        self.notice(event);
        if let Some(step) = step {
            self.notice(step);
        }
    }

    fn notice(&mut self, event: Event) {
        if !self.wired.waits_for(event.cause) || self.rules(Rule::WiredStop) {
            return;
        }
        if self.wired.is_busy {
            if self.wired.is_prompt && event.cause.is_put_off() {
                self.wired.is_prompt = false;
                self.wired.nesting += 1;
                let chain = self.wired.chain;
                self.see_through(|room| {
                    room.set_off(&event);
                });
                self.wired.chain = chain;
                self.wired.nesting -= 1;
                self.wired.is_prompt = true;
            } else if self.wired.waiting.len() < MOST_WAITING {
                // What wired has put off itself is in the middle of nothing.
                let before = if event.cause.is_put_off() {
                    0
                } else {
                    self.wired.nesting
                };
                self.wired.waiting.push_back((event, before + 1));
            }
            return;
        }
        self.see_to(|room| room.set_off(&event));
    }

    /// Something has happened that wired sees to before whatever had it happen goes on, even if that is an effect.
    pub(super) fn happen_at_once(&mut self, event: Event) {
        if !self.wired.is_busy {
            self.happen(event);
        } else if !self.rules(Rule::WiredStop) {
            self.interject(&event);
        }
    }

    /// Somebody has said something. Says whether nobody else is to hear it, which is settled before anything comes
    /// of it. What the signals come to that it has stacks send is for [after](Self::answer_signals) it has been heard.
    pub(super) fn answer(&mut self, line: &Event) -> Answer {
        if self.rules(Rule::WiredStop) {
            return Answer::default();
        }
        self.wired.line = Hearing {
            keeps_signals: true,
            ..Hearing::default()
        };
        // Those that wait for the name of whoever speaks have their turn after all others.
        let by_name = self
            .wired
            .waits_for(Cause::SaidName)
            .then(|| line.as_name());
        let is_hidden = self.see_to(|room| {
            let events = || std::iter::once(line).chain(&by_name);
            let is_hidden = events().any(|event| room.hides(event));
            for event in events() {
                room.set_off(event);
            }
            is_hidden
        });
        let heard = std::mem::take(&mut self.wired.line);
        Answer {
            is_hidden,
            audience: heard.audience,
        }
    }

    /// A line has been heard, or has not. Sees to the signals that it had stacks send.
    pub(super) fn answer_signals(&mut self) {
        if !self.wired.is_busy && !self.wired.waiting.is_empty() {
            self.see_to(|_| ());
        }
    }

    /// The same for a line of a bot. Nobody settles beforehand whether others hear that: all that comes of it has before
    /// they do, in the middle of anything else that is being seen to, and only then is it known.
    pub(super) fn answer_bot(&mut self, line: &Event) -> bool {
        if self.rules(Rule::WiredStop) {
            return false;
        }
        let before = std::mem::replace(
            &mut self.wired.line,
            Hearing {
                keeps_signals: !self.wired.is_busy,
                ..Hearing::default()
            },
        );
        if self.wired.is_busy {
            self.interject(line);
        } else {
            self.see_to(|room| room.set_off(line));
        }
        std::mem::replace(&mut self.wired.line, before).is_hushed
    }

    /// Whether any trigger keeps a line from being heard.
    fn hides(&mut self, line: &Event) -> bool {
        self.triggers_for(line.cause)
            .into_iter()
            .any(|(id, setup)| {
                let Some(trigger) = stack::trigger(&setup).filter(|trigger| trigger.hides_line())
                else {
                    return false;
                };
                let Some(caught) = self.awaits(id, trigger, line) else {
                    return false;
                };
                let firing = self.wired.next_firing();
                self.would_go_off(Scene::new(id, line.clone(), firing), &caught)
            })
    }

    /// Sees to one thing, and to all that comes of it. Then everybody is told.
    fn see_to<T>(&mut self, what: impl FnOnce(&mut Self) -> T) -> T {
        self.wired.is_busy = true;
        self.wired.nesting = 1;
        self.wired.chain = Chain::default();
        let outcome = what(self);
        // What time has set off sends signals that are seen to in their turn. Those of anything else come after all that
        // has come of it otherwise.
        let is_of_time = std::mem::take(&mut self.wired.is_prompt);
        self.wired.is_late = false;
        self.wired.nesting = 1;
        let mut signals = VecDeque::new();
        while let Some((event, nesting)) = self.wired.waiting.pop_front() {
            if event.signal.is_none() || self.wired.shots.are_told_of {
                self.set_off_in(nesting, &event);
            } else if is_of_time {
                self.see_through(|room| room.set_off(&event));
            } else {
                signals.push_back((event, nesting));
            }
        }
        if !self.wired.line.keeps_signals {
            for (signal, _) in std::mem::take(&mut signals) {
                self.see_through(|room| room.set_off(&signal));
            }
        }
        self.wired.waiting = signals;
        self.wired.is_busy = false;
        if !self.wired.waiting.is_empty() {
            // They bring along what there is yet.
            self.tell_unless_kept();
            return outcome;
        }
        self.wired.reception.forget_chains();
        self.wired.scopes.clear();
        self.tell_unless_kept();
        outcome
    }

    /// Tells everybody what there is to tell, unless all of a pulse is told of together.
    fn tell_unless_kept(&mut self) {
        if !self.wired.news.gathers() && self.wired.has_news() {
            self.tell_news();
        }
    }

    /// Sees to something, and to all that comes of it before anything that waits already.
    fn see_through(&mut self, what: impl FnOnce(&mut Self)) {
        let mut others = std::mem::take(&mut self.wired.waiting);
        what(self);
        while let Some((event, nesting)) = self.wired.waiting.pop_front() {
            if self.wired.is_late && event.signal.is_some() {
                others.push_back((event, nesting));
            } else {
                self.set_off_in(nesting, &event);
            }
        }
        self.wired.waiting = others;
    }

    /// Has every trigger go off that has waited for something so deep in the middle of others, unless that is too deep.
    fn set_off_in(&mut self, nesting: u32, event: &Event) {
        let deepest = self.wired.monitor.rules().depth;
        if nesting > deepest {
            self.note_depth(nesting, deepest, event.cause.name());
            return;
        }
        let before = std::mem::replace(&mut self.wired.nesting, nesting);
        self.set_off(event);
        self.wired.nesting = before;
    }

    /// Has every trigger go off that has waited for this.
    fn set_off(&mut self, event: &Event) {
        self.wired.come_to_cycle();
        let (meter, clock) = (&mut self.wired.meter, &self.wired.clock);
        if let Some(Who::Visitor(visit)) = event.who
            && !event.is_by_wired
            && !meter.admits_person((visit, event.cause), clock.now())
        {
            return;
        }
        if !self.admits(event) {
            return;
        }
        self.wired.news.open();
        self.rouse(event);
        self.publish();
    }

    /// Something has been seen to. Everybody is told of all that came of it at once, unless it is part of
    /// something else.
    pub(super) fn publish(&mut self) {
        if self.wired.news.close() && self.wired.has_news() {
            self.tell_news();
        }
    }

    /// The same, however often anything has gone off already. What the stacks do with variables they have done themselves,
    /// whoever has set them off by changing one.
    fn rouse(&mut self, event: &Event) {
        let origin = self.wired.values.change_by(None);
        for (id, _) in self.triggers_for(event.cause) {
            // It may have been set to something else by now, or be gone.
            let Some(setup) = self.wired.setup(id).map(Arc::clone) else {
                continue;
            };
            let Some(trigger) = stack::trigger(&setup) else {
                continue;
            };
            // What a trigger goes by is not what its stack is about.
            self.wired.begin_looking();
            let caught = self.awaits(id, trigger, event);
            self.wired.end_looking();
            if let Some(caught) = caught {
                self.start(id, event.clone(), &caught);
            }
        }
        self.wired.values.change_by(origin);
    }

    /// The triggers that wait for something of some sort, and what they are set to.
    fn triggers_for(&self, cause: Cause) -> Vec<Laid> {
        let waiting = self.wired.listening.get(&cause);
        let waiting = waiting.into_iter().flatten();
        let set = waiting.filter_map(|&id| Some((id, Arc::clone(self.wired.setup(id)?))));
        set.collect()
    }

    /// Has the stack of a trigger go off by itself.
    fn start(&mut self, trigger: ItemId, event: Event, caught: &Caught) {
        self.wired.chain = Chain::default();
        let firing = self.wired.next_firing();
        self.go_off(Scene::new(trigger, event, firing), caught);
    }

    /// Lets some cycles go by: what has waited happens, and triggers go off that wait for a time.
    pub(super) fn run_wired(&mut self, cycles: u32) {
        self.run_pulses(cycles);
        self.turn_day();
        self.show_gauges();
        self.tell_of_variables();
        self.show_rankings();
    }

    fn run_pulses(&mut self, cycles: u32) {
        let pulses = self.wired.clock.advance(cycles);
        self.wired.deafened.clear();
        let is_stopped = self.rules(Rule::WiredStop);
        if is_stopped {
            // By as much as it takes for none of them to be due now, if cycles were left out.
            self.wired.put_off(u64::from(cycles) * clock::PULSES);
        }
        let is_anybody_there = !self.visitors.is_empty() || !self.residents.is_empty();
        let runs_on_time = !is_stopped && is_anybody_there && self.wired.waits_for(Cause::Time);
        if !runs_on_time && self.wired.planned.is_empty() {
            self.wired.clock.end_with(pulses.end - 1);
            return;
        }
        self.wired.come_to_cycle();
        let last = pulses.end - 1;
        for pulse in pulses {
            self.wired.clock.come_to(pulse);
            let gathers = self.wired.monitor.rules().gathers_news();
            if gathers {
                self.wired.news.gather();
            }
            while let Some(job) = self.wired.next_due() {
                if gathers && !matches!(job, Job::Act(_)) {
                    // Whoever hears of it at once is to have heard of what came before.
                    self.tell_gathered();
                    self.finish(job);
                    self.wired.news.gather();
                } else {
                    self.finish(job);
                    self.tell_if_much(gathers);
                }
            }
            if runs_on_time {
                self.run_timers(gathers);
            }
            if gathers {
                self.tell_gathered();
            }
        }
        self.wired.clock.end_with(last);
    }

    /// Tells everybody what there is to tell in the middle of a pulse of which all is told together, if it is a lot.
    fn tell_if_much(&mut self, gathers: bool) {
        if gathers && self.wired.news.is_much() {
            self.tell_gathered();
            self.wired.news.gather();
        }
    }

    /// Tells everybody all that has been kept for them in this pulse.
    fn tell_gathered(&mut self) {
        self.wired.news.tells_again();
        self.publish();
    }

    fn run_timers(&mut self, gathers: bool) {
        let waiting = self.wired.listening.get(&Cause::Time);
        let waiting: Vec<ItemId> = waiting.into_iter().flatten().copied().collect();
        for id in waiting {
            let Some(placed) = self.wired.boxes.get_mut(&id) else {
                continue;
            };
            let trigger = stack::trigger(&placed.setup);
            let is_due =
                trigger.is_some_and(|trigger| placed.memory.is_due(trigger, &self.wired.clock));
            let event = Event::new(Cause::Time, None);
            if is_due && self.admits(&event) {
                self.see_to(|room| {
                    room.wired.is_prompt = true;
                    room.wired.news.open();
                    room.start(id, event, &Caught::default());
                    room.publish();
                });
                self.tell_if_much(gathers);
            }
        }
    }

    /// Does what was planned.
    fn finish(&mut self, job: Job) {
        match job {
            Job::Act(late) => {
                let is_there = |id: &ItemId| self.wired.setup(*id).is_some();
                if is_there(&late.scene.trigger) && late.needs.iter().all(is_there) {
                    self.see_to(|room| {
                        room.wired.is_prompt = true;
                        room.wired.is_late = true;
                        room.wired.nesting = 0;
                        room.act_late(*late);
                    });
                }
            }
            Job::Halt(who) => self.tell_where(who),
            Job::WalkAhead(who, to) => self.walk_ahead(who, to),
            Job::Bind(who) => self.bind(who),
            Job::Land(who, to, walks_on) => self.land(who, to, walks_on),
            Job::Fall => self.have_fall(),
            Job::Fade(who) => self.fade(who),
            Job::Kick(visit) => {
                self.show_out(Departure::Kicked, |visitor| visitor.visit == visit);
            }
            Job::Arrive(arrival) => self.get_there(arrival),
            Job::ComeToRest(who, at) => self.arrive_by_wired(who, at),
            Job::ShowResting(who, at) => self.show_resting(who, at),
            Job::WalkOn(departing) => self.walk_on(departing),
            Job::Thaw(visit) => self.thaw(visit),
            Job::Deliver(delivery) => self.go_on_delivering(delivery),
            Job::Tail(tail) => self.go_on_tailing(tail),
            Job::Go(visit, exit) => self.go_away(visit, exit),
            Job::Settle(id, due) => {
                if self.wired.rolling.get(&id) == Some(&due) {
                    self.wired.rolling.remove(&id);
                    self.come_to_rest(id);
                }
            }
            Job::WatchShots => self.watch_shots(),
        }
    }

    /// Where everybody is.
    pub(super) fn whereabouts_now(&self) -> Whereabouts {
        let people = self.visitors.iter();
        let people = people.map(|v| (Who::Visitor(v.visit), v.unit.position()));
        let bots = self.residents.iter();
        let bots = bots.map(|r| (Who::Bot(r.bot.id), r.unit.position()));
        // A horse with somebody on it does not count as walking.
        let pets = self.companions.iter().filter(|c| c.rider.is_none());
        let pets = pets.map(|c| (Who::Pet(c.pet.id), c.unit.position()));
        Whereabouts(people.chain(bots).chain(pets).collect())
    }

    /// Sees who has walked off something or onto it since.
    pub(super) fn notice_steps(&mut self, before: &Whereabouts) {
        self.wired.clock.begin();
        // What comes of one of these steps may move others, who have not walked anywhere.
        let places = before.0.iter().filter_map(|&(who, from)| {
            let to = self.unit_of(who)?.position();
            Some((who, from, to))
        });
        let places: Vec<_> = places.collect();
        for noted in std::mem::take(&mut self.wired.acts) {
            match noted {
                Noted::Acted(visit, action) => self.has_acted(visit, action),
                Noted::Befell(cause, visit) => self.befall(cause, Who::Visitor(visit)),
            }
        }
        for (who, from, to) in places {
            if let Who::Visitor(visit) = who
                && to != from
                && let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit)
            {
                let [_, last] = visitor.trail;
                visitor.trail = [last, Some(from)];
            }
            let turned_away = self.unit_of_mut(who).and_then(Unit::take_turned_away);
            if to == from {
                if let Some(gate) = turned_away {
                    self.turn_away(who, from, gate);
                }
                continue;
            }
            if let Who::Visitor(visit) = who {
                self.ride_over(visit, from, to);
            }
            self.skate(who, to);
            let arrangement = &self.ground.arrangement;
            let left = arrangement.top(from, None);
            let entered = arrangement.top(to, None).filter(|item| {
                // Whoever slips through a gate as it shuts has not walked onto it.
                item.item.definition.kind.footing != Footing::WhenOpen || item.item.is_walkable()
            });
            let is_new = entered.is_some_and(|item| item.item.definition.kind.noticed.begins_again);
            let left = left.map(|item| item.item.id);
            let entered = entered.map(|item| item.item.id);
            if left == entered {
                if is_new {
                    self.notice_footing(who, None, entered);
                } else if let Some(item) = entered.filter(|&item| self.is_told_of(who, item)) {
                    self.happen(Event::new(Cause::SteppedOn, Some(who)).with(item));
                }
                continue;
            }
            self.come_onto(who, left, entered, |room| room.tread(who, from, to));
        }
    }

    /// Somebody comes off something, and onto something else, and wired hears of either before `tread` does what that does
    /// otherwise. But whoever comes through a gate is in its team by the time wired hears of that.
    pub(super) fn come_onto(
        &mut self,
        who: Who,
        left: Option<ItemId>,
        entered: Option<ItemId>,
        tread: impl FnOnce(&mut Self),
    ) {
        if entered.is_some_and(|item| self.is_team_gate(item)) {
            self.notice_footing(who, left, None);
            tread(self);
            self.notice_footing(who, None, entered);
        } else {
            self.notice_footing(who, left, entered);
            tread(self);
        }
    }

    pub(super) fn is_team_gate(&self, id: ItemId) -> bool {
        let item = self.ground.arrangement.item(id);
        item.is_some_and(|item| item.definition.kind.nature.is_team_gate())
    }

    /// Whether wired is told that somebody walks onto something. It is not of a tile that takes people somewhere, only of their
    /// stepping off it, nor of what leaves them alone.
    fn is_told_of(&self, who: Who, id: ItemId) -> bool {
        let teleporter = self.teleporter_of(id);
        let item = self.ground.arrangement.item(id);
        !matches!(teleporter, Some(Teleporter::Tile | Teleporter::ClubTile))
            && item.is_none_or(|item| item.definition.kind.noticed.begins)
            && !self.is_harmless(who, id)
    }

    /// Lets wired know that somebody is off something, or on something else, or both.
    fn notice_footing(&mut self, who: Who, left: Option<ItemId>, entered: Option<ItemId>) {
        for (cause, item) in [(Cause::WalkedOff, left), (Cause::WalkedOn, entered)] {
            // It is never told of getting out of a trap.
            let is_told = |item: &ItemId| match cause {
                Cause::WalkedOff => !self.is_trap(*item),
                _ => self.is_told_of(who, *item),
            };
            if let Some(item) = item.filter(is_told) {
                self.happen(Event::new(cause, Some(who)).with(item));
                if cause == Cause::WalkedOn {
                    self.notice_entry(who, item);
                }
            }
        }
    }

    /// Somebody has walked onto something. A bot has got somewhere with that, and nobody dances on what one sits or lies
    /// on.
    pub(super) fn notice_entry(&mut self, who: Who, item: ItemId) {
        if matches!(who, Who::Bot(_)) {
            self.happen(Event::new(Cause::Arrived, Some(who)).with(item));
        }
        let item = self.ground.arrangement.item(item);
        let is_for_rest =
            item.is_some_and(|item| item.definition.allows_sitting || item.definition.allows_lying);
        if is_for_rest {
            self.stop_dancing(who);
        }
    }

    pub(super) fn stop_dancing(&mut self, who: Who) {
        let packet = match who {
            Who::Visitor(visit) => {
                let visitor = self.visitors.iter_mut().find(|v| v.visit == visit);
                visitor.and_then(|visitor| visitor.bearing.stop_dancing(visitor.unit.id()))
            }
            Who::Bot(bot) => {
                let resident = self.residents.iter_mut().find(|r| r.bot.id == bot);
                resident.and_then(|resident| resident.bearing.stop_dancing(resident.unit.id()))
            }
            Who::Pet(_) => None,
        };
        if let Some(packet) = packet {
            self.tell(packet);
            match who {
                Who::Visitor(_) => self.befall(Cause::StoppedDancing, who),
                Who::Bot(bot) => self.write_down(bot),
                Who::Pet(_) => {}
            }
        }
    }

    /// A piece has been moved. Whoever was on it and is not any more has walked off it, though they stand
    /// where they stood.
    ///
    /// The emulator goes by the squares from the piece's own on, as many as it is long one way and wide the
    /// other, however it is turned.
    pub(super) fn notice_moved_away(&mut self, piece: &FloorItem, to: Position) {
        let definition = &piece.item.definition;
        let from = piece.position;
        if from == to
            || !definition.kind.noticed.ends_when_moved
            || !self.wired.waits_for(Cause::WalkedOff)
        {
            return;
        }
        let is_roller = |item: &FloorItem| item.item.definition.kind.nature == Nature::Roller;
        if self.ground.arrangement.at(from).any(is_roller) {
            return;
        }
        let (along_x, along_y) = (definition.length, definition.width);
        let is_within = |at: u16, start: u16, size: u16| {
            at.checked_sub(start).is_some_and(|steps| steps < size)
        };
        let is_on = |at: Position, corner: Position| {
            is_within(at.x, corner.x, along_x) && is_within(at.y, corner.y, along_y)
        };
        let left = self.everybody().filter_map(|(who, unit)| {
            let at = unit.position();
            (is_on(at, from) && !is_on(at, to)).then_some(who)
        });
        let left: Vec<Who> = left.collect();
        for who in left {
            self.happen(Event::new(Cause::WalkedOff, Some(who)).with(piece.item.id));
        }
    }

    /// Somebody who has not walked has come off something, and onto something else.
    pub(super) fn cross(
        &mut self,
        who: Who,
        from: Position,
        left: Option<ItemId>,
        entered: Option<ItemId>,
    ) {
        self.wired.clock.begin();
        self.come_onto(who, left, entered, |room| {
            room.change_footing(who, from, left, entered);
        });
    }

    /// Somebody has been put where they are, who was on this square or in no room before. They come off what was under them
    /// there, and onto what is here.
    pub(super) fn be_put(&mut self, who: Who, from: Option<Position>) {
        let Some(to) = self.unit_of(who).map(Unit::position) else {
            return;
        };
        let top = |at| {
            self.ground
                .arrangement
                .top(at, None)
                .map(|item| item.item.id)
        };
        let (left, entered) = (from.and_then(top), top(to));
        if from != Some(to) && left != entered {
            self.cross(who, from.unwrap_or(to), left, entered);
        }
    }

    /// Whoever it is, as they walk about the room.
    pub(super) fn unit_of(&self, who: Who) -> Option<&Unit> {
        match who {
            Who::Visitor(visit) => self.visitor(visit).map(|visitor| &visitor.unit),
            Who::Bot(bot) => {
                let resident = self.residents.iter().find(|r| r.bot.id == bot);
                resident.map(|resident| &resident.unit)
            }
            Who::Pet(pet) => {
                let companion = self.companions.iter().find(|c| c.pet.id == pet);
                companion.map(|companion| &companion.unit)
            }
        }
    }

    pub(super) fn unit_of_mut(&mut self, who: Who) -> Option<&mut Unit> {
        match who {
            Who::Visitor(visit) => {
                let visitor = self.visitors.iter_mut().find(|v| v.visit == visit);
                visitor.map(|visitor| &mut visitor.unit)
            }
            Who::Bot(bot) => {
                let resident = self.residents.iter_mut().find(|r| r.bot.id == bot);
                resident.map(|resident| &mut resident.unit)
            }
            Who::Pet(pet) => {
                let companion = self.companions.iter_mut().find(|c| c.pet.id == pet);
                companion.map(|companion| &mut companion.unit)
            }
        }
    }

    /// The effect somebody wears, by the client's number.
    pub(super) fn effect_of(&self, who: Who) -> i32 {
        self.bearing_of(who).effect()
    }

    /// What somebody wears and holds. Pets do neither unless wired has them.
    fn bearing_of(&self, who: Who) -> Bearing {
        let bearing = match who {
            Who::Visitor(visit) => self.visitor(visit).map(|visitor| visitor.bearing),
            Who::Bot(bot) => {
                let resident = self.residents.iter().find(|r| r.bot.id == bot);
                resident.map(|resident| resident.bearing)
            }
            Who::Pet(pet) => {
                let companion = self.companions.iter().find(|c| c.pet.id == pet);
                companion.map(|companion| companion.bearing)
            }
        };
        bearing.unwrap_or_default()
    }

    /// The same, where it can be changed.
    pub(super) fn bearing_of_mut(&mut self, who: Who) -> Option<&mut Bearing> {
        match who {
            Who::Visitor(visit) => {
                let visitor = self.visitors.iter_mut().find(|v| v.visit == visit);
                visitor.map(|visitor| &mut visitor.bearing)
            }
            Who::Bot(bot) => {
                let resident = self.residents.iter_mut().find(|r| r.bot.id == bot);
                resident.map(|resident| &mut resident.bearing)
            }
            Who::Pet(pet) => {
                let companion = self.companions.iter_mut().find(|c| c.pet.id == pet);
                companion.map(|companion| &mut companion.bearing)
            }
        }
    }

    /// Wakes somebody, if they were asleep.
    pub(super) fn wake(&mut self, who: Who) {
        if let Who::Visitor(visit) = who
            && let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit)
            && visitor.idleness.stir()
        {
            let unit = visitor.unit.id();
            self.tell_idle(unit, false);
            self.befall(Cause::WokeUp, who);
        }
    }
}
