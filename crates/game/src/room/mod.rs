//! A room with people in it, running.
//!
//! [`Room`] puts the floor, the units and the rules together and is what the runtime cycles. It is
//! driven by [`Command`]s from outside and by its own clock, and answers by sending packets to the
//! [`Client`]s of the people in it. It never waits, locks or reads the time.
//!
//! # One cycle
//!
//! 1. Whoever stepped onto the door in the last cycle leaves. That is the half second the client
//!    needs to draw the step.
//! 2. What [wired](crate::furniture::wired) has waited with happens, and it goes off where it has waited
//!    for a time. Gifts that somebody has opened burst, and dice come to rest.
//! 3. Everybody is taken in turn, in the order they came in, and the [bots](bot) and [pets](pet)
//!    after them: they grow idle, which bots and pets do not, and take a step. The others move out of
//!    the way or into it as it happens, so somebody may step where the one before them has just left.
//!    Wired goes off for whoever has walked onto something or off it.
//! 4. The [rollers](RollerRules) turn, if it is time for that, and take along what is on them.
//! 5. Whoever has been idle for too long leaves, and whoever was told to and has not found the door.
//! 6. Everybody hears, in one packet, of all who moved.
//!
//! The order in the third step is where this is stricter than the reference implementation, which
//! goes by a hash map's.
//!
//! # What a room does not decide
//!
//! Who may come in, and what may be said. Passwords, bans, full rooms and doorbells are settled before
//! [`Command::Enter`] is sent, and mutes, floods and the hotel's own filter before [`Command::Say`].

pub mod bot;
pub mod chat;
pub mod heavy;
mod idle;
pub mod packet;
pub mod pet;
pub mod profile;

mod adorning;
mod altar;
mod bearing;
mod building;
mod chance;
mod chests;
mod chore;
mod clock;
mod colouring;
mod command;
mod cracking;
mod curios;
mod dimming;
mod doubles;
mod feat;
mod fence;
pub mod filming;
mod furnishing;
mod games;
mod gate;
mod gesture;
mod gestures;
mod gift;
mod goal;
mod ground;
mod group;
mod guise;
mod handing;
mod intent;
mod journey;
mod ledger;
mod lending;
mod letting;
mod load;
mod music;
mod mystery;
mod neighbours;
mod order;
mod pads;
mod passage;
mod plants;
mod pocket;
mod promising;
mod quizzing;
mod redrawing;
mod renting;
mod restoring;
mod revision;
mod rights;
mod rolling;
mod ruling;
mod screens;
mod snares;
mod spending;
mod sticking;
mod survey;
mod syllabus;
mod testing;
mod timetable;
mod tread;
mod visitor;
mod wired;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use jiff::tz::TimeZone;
use octane_protocol::{Packet, WriteError};
use octane_runtime::{Load, Next, RoomId, Tick};
use tracing::error;

pub use adorning::{Adorning, Objection};
pub use altar::Craft;
pub(crate) use building::has_many;
pub use building::{ExactSpot, Level, Tool};
pub use chat::{ChatRules, Ears, Echoes, Emotion, Line, Presence, Talker, Voice};
pub use chests::{
    ChestCall, ChestCommand, ChestDeed, ChestGift, ChestInsight, ChestQuestion, ChestShare,
    ChestWish, Due, Invitation, Moved, Reason as GiftReason, Wanted,
};
pub use chore::Handling;
pub use colouring::Reach as ColourReach;
pub use command::{Arrival, BotRule, Command, Placement, Purpose};
pub use cracking::Broken;
pub use curios::Endowment;
pub use dimming::Dimming;
pub use feat::{Feat, FeatRules, Step};
pub use filming::{Filming, Lens};
pub use games::{BanzaiRules, FreezeRules, Results, Score};
pub use gesture::{Gesture, Stage};
pub use goal::Goal;
pub use group::Keys;
pub use guise::{Findings, Shape};
pub use idle::{IdleChoice, IdleRules};
pub use journey::Lead;
pub use ledger::{Encounter, Entry, Ledger, Lodged, Outfit};
pub use letting::{Lease, Space};
pub use load::{
    Figures as LoadFigures, Fitting, LoadCommand, Phase as LoadPhase, Piece as LoadPiece, Scenario,
    Stress, Tally as LoadTally,
};
pub use music::{Disc, Jukebox, MusicOrder, MusicRules};
pub use mystery::{Pair, mystery_colour};
pub use order::{Away, Force, Order, Shove};
pub use pads::Pad;
pub use plants::{Plant, PlantRules};
pub use pocket::{Coming, Ongoing, Pinned, Pocket};
pub use profile::Profile;
pub use promising::PromiseWish;
pub use redrawing::{Hindrance, Redrawing, squares_taken};
pub use revision::Revision;
pub use rights::{Licence, Rights};
pub use rolling::RollerRules;
pub use screens::{Playlist, Playlists, ScreenOrder, Video};
pub use snares::Gear;
pub use spending::{End, Naming, Unpacked};
pub use sticking::Writing;
pub use survey::{Answer, Question, Survey};
pub use syllabus::{
    Assignment, Exercise, Headway, OpenTo, PursuitDeed, QuestHeadway, Syllabus, TaskHeadway,
};
pub use visitor::{Client, Departure, Entrance, VisitId};
pub use wired::{
    About, Advancement, AlertLooks, Appraisal, Bequest, BoardWish, ByHand, CellQuery, Census,
    Change, Construction, Delivery, Dispatch, Errand, Exit, Face, Fate, Finding, Gain,
    GravityRules, Held, HolderQuery, Keeper, LinkRules, LinkStanding, LinkWish, Loan, LogLevel,
    LogQuery, LookLimits, Material, MenuOf, Monitor, MonitorRules, MonitorWish, Needs, OtherRoom,
    PieceWish, PrizeCall, Provision, Rests, SetNumber, SharedNews, Shipment, Spare, Stock,
    Supplies, Sway, TableEntry, Telling, Told, ToolWish, Trouble, Understanding, Upkeep,
    VariableEntry, WebCall, WebRoom, WebSort, WebVariable, Who, WiredCommand, WiredPass,
    WiredRules,
};

use crate::floor::{Direction, Layout, Position, Tells};
use crate::furniture::placing::Limits;
use crate::furniture::wired::Action;
use crate::furniture::{
    Arrangement, FloorItem, ItemId, Lights, Nature, Owner, Rule, packet as furniture_packet,
};
use crate::room::gate::Caller;
use crate::walking::{Rules, Status, StatusRecord, Unit};
use bearing::Bearing;
use bot::{BotId, BotRules, Resident};
use chance::Chance;
use chests::Chests;
use clock::Countdown;
use ground::Ground;
use idle::Idleness;
use intent::Act;
use ledger::Register;
use pet::{Companion, Courtship, PetRules, WRITE_DOWN_EVERY};
use visitor::{Clicks, Visitor};
use wired::{Cause, Event, Ration, Taps, View, Wired};

/// How many cycles a room stays open with nobody in it: half a minute.
const EMPTY_CYCLES: u32 = 60;

/// How many cycles people hold something, in a hotel that does not say: ten seconds.
const HOLD_FOR: u32 = 20;
/// For how many seconds the place is kept of whoever goes to come right back.
const PLACE_IS_KEPT: i32 = 5;

/// How a room is set up.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// What the room is called.
    pub name: String,
    /// Whose it is.
    pub owner: Owner,
    /// The number of the group it belongs to, or zero.
    pub group: i32,
    /// How its people may walk. The room fills in where the door is.
    pub walking: Rules,
    /// Whether stepping onto the door leaves the room.
    pub leave_by_door: bool,
    /// How long people may do nothing, or `None` to let them.
    pub idling: Option<IdleRules>,
    /// For how many cycles people hold what they were given, or `None` for as long as they stay.
    pub hold_for: Option<u32>,
    /// Whether it is one of the hotel's own rooms. Whoever is told to leave one is gone at once.
    pub is_public: bool,
    /// How high the walls are, or `-1` for as high as the floor makes them.
    pub wall_height: i32,
    /// How much furniture it holds.
    pub furniture: Limits,
    /// How its rollers run.
    pub rollers: RollerRules,
    /// How many seconds a pyramid stays as it is at most.
    pub pyramids_wait: usize,
    /// What clients are told of how high things stand.
    pub tells: Tells,
    /// What is settled about furniture that people step onto.
    pub gear: Arc<Gear>,
    /// What is settled about jukeboxes.
    pub music: MusicRules,
    /// What is settled about plants.
    pub plants: PlantRules,
    /// What tiles are worth in Battle Banzai.
    pub banzai: BanzaiRules,
    /// What is settled about Freeze.
    pub freeze: FreezeRules,
    /// Whether people keep on what the gate of a team has nothing in place of.
    pub kits_keep_clothes: bool,
    /// What somebody only wears once the hotel has looked at it.
    pub fitted: Fitted,
    /// How it is lit.
    pub lights: Lights,
    /// What holds for its chat.
    pub chat: ChatRules,
    /// What holds for its bots.
    pub bots: BotRules,
    /// What holds for its pets.
    pub pets: PetRules,
    /// What holds for its wired.
    pub wired: WiredRules,
    /// The clocks of the hotel, which boards for the best scores go by.
    pub zone: TimeZone,
    /// What chance starts from in this room. Two rooms with the same have their bots and pets do the same.
    pub seed: u64,
}

/// Which clothes that a room has for people it does not put on them by itself. The hotel does, once it has seen what
/// of them is for whoever wants them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Fitted {
    /// Those of mannequins.
    pub mannequins: bool,
    /// Those of teams.
    pub kits: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            name: String::new(),
            owner: Owner {
                id: 0,
                name: "".into(),
            },
            group: 0,
            walking: Rules::default(),
            leave_by_door: true,
            idling: Some(IdleRules::default()),
            hold_for: Some(HOLD_FOR),
            is_public: false,
            wall_height: -1,
            furniture: Limits::default(),
            rollers: RollerRules::default(),
            pyramids_wait: 18,
            tells: Tells::default(),
            gear: Arc::default(),
            music: MusicRules::default(),
            plants: PlantRules::default(),
            banzai: BanzaiRules::default(),
            freeze: FreezeRules::default(),
            kits_keep_clothes: false,
            fitted: Fitted::default(),
            lights: Lights::default(),
            chat: ChatRules::default(),
            bots: BotRules::default(),
            pets: PetRules::default(),
            wired: WiredRules::default(),
            zone: TimeZone::UTC,
            seed: 0,
        }
    }
}

/// A room with people in it.
pub struct Room<C> {
    id: RoomId,
    settings: Settings,
    ground: Ground,
    /// In the order they came in.
    visitors: Vec<Visitor<C>>,
    /// The bots, in the order they came in.
    residents: Vec<Resident>,
    /// The pets, in the order they came in.
    companions: Vec<Companion>,
    /// Whose plants somebody wants to breed theirs with.
    courtships: Vec<Courtship>,
    wired: Wired,
    /// The gifts that somebody is opening.
    gifts: Vec<gift::Opening>,
    /// What people have struck, and how often.
    cracked: Vec<cracking::Cracked>,
    /// What is being used up.
    spending: Vec<ItemId>,
    /// What furniture is busy with, in the order it began.
    chores: Vec<chore::Chore>,
    /// What two people are about to lock together.
    locks: adorning::Locks,
    /// Signs that people see for a moment.
    signs: Vec<ruling::Signs>,
    rollers: rolling::Rollers,
    /// When its pyramids open or shut next.
    tides: Vec<curios::Tide>,
    /// The boxes that wait for their keys.
    waiting: Vec<mystery::Waiting>,
    /// The cannons that have been lit.
    shots: Vec<heavy::Shot>,
    /// Who is in a trap.
    snared: Vec<snares::Snared>,
    /// The plants.
    bed: plants::Bed,
    /// The jukebox, and what plays.
    music: music::Music,
    /// What is on each screen that shows something.
    screens: HashMap<ItemId, screens::Showing>,
    /// How long it has been since the rents were last gone through.
    rents: renting::RentClock,
    /// Who is on their way through a gate.
    passages: Vec<passage::Passage>,
    /// Who is on their way through a teleporter.
    journeys: Vec<journey::Journey>,
    fences: fence::Fences,
    games: games::Games,
    /// What is to be done at some moment that need not be the beginning of a cycle.
    timetable: timetable::Timetable,
    /// Who has voted already with a sign, for each vote that is on.
    voters: BTreeMap<ItemId, BTreeSet<i32>>,
    /// What everybody is asked, or was the last time.
    quiz: Option<quizzing::Quiz>,
    tally: feat::Tally,
    /// What is told of people at the end of the cycle, after where everybody is, each by itself.
    afterwards: Vec<StatusRecord>,
    /// How long until the pets are written down again.
    pets_due: Countdown,
    /// The number the next unit gets. Never given out twice while the room is open, so that a client
    /// Where those stood who have gone to come right back, by their number, and since when.
    kept_places: Vec<(i32, Position, i32)>,
    /// cannot take somebody new for somebody who has left.
    next_unit: i32,
    empty_cycles: u32,
    /// Whether it is filmed, and who watches.
    film: filming::Film,
    /// What it is filled with to see how much it can carry.
    load: load::Run,
    crowd: load::Crowd,
    ledger: Box<dyn Ledger>,
    chance: Chance,
    /// Who looks into which chests.
    chests: Chests,
    doubles: doubles::Doubles,
    /// How it was when it opened.
    restoring: restoring::Restoring,
}

impl<C> fmt::Debug for Room<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Room")
            .field("id", &self.id)
            .field("visitors", &self.visitors.len())
            .field("residents", &self.residents.len())
            .field("companions", &self.companions.len())
            .finish_non_exhaustive()
    }
}

/// Where somebody stands: the square, how high that is, and which way they face.
type Standpoint = (Position, f64, Direction);

impl<C: Client> Room<C> {
    /// A room with nobody in it yet. What happens to its furniture, its bots and its pets is entered in the
    /// ledger.
    #[must_use]
    pub fn new(
        id: RoomId,
        layout: Layout,
        settings: Settings,
        arrangement: Arrangement,
        ledger: impl Ledger,
    ) -> Self {
        let wired = Wired::under(&settings.wired);
        let restoring = restoring::Restoring::of(&arrangement);
        let mut room = Self {
            id,
            ledger: Box::new(Register::new(ledger)),
            ground: Ground::new(layout, arrangement, settings.walking),
            chance: Chance::from_seed(settings.seed),
            chests: Chests::default(),
            doubles: doubles::Doubles::default(),
            restoring,
            settings,
            visitors: Vec::new(),
            residents: Vec::new(),
            companions: Vec::new(),
            courtships: Vec::new(),
            wired,
            gifts: Vec::new(),
            cracked: Vec::new(),
            spending: Vec::new(),
            chores: Vec::new(),
            locks: adorning::Locks::new(),
            signs: Vec::new(),
            rollers: rolling::Rollers::new(),
            tides: Vec::new(),
            waiting: Vec::new(),
            shots: Vec::new(),
            snared: Vec::new(),
            music: music::Music::default(),
            bed: plants::Bed::default(),
            screens: HashMap::new(),
            rents: renting::RentClock::default(),
            passages: Vec::new(),
            journeys: Vec::new(),
            fences: fence::Fences::default(),
            games: games::Games::default(),
            timetable: timetable::Timetable::default(),
            voters: BTreeMap::new(),
            quiz: None,
            tally: feat::Tally::default(),
            afterwards: Vec::new(),
            kept_places: Vec::new(),
            pets_due: Countdown::of(WRITE_DOWN_EVERY),
            next_unit: 0,
            empty_cycles: 0,
            film: filming::Film::default(),
            load: load::Run::default(),
            crowd: load::Crowd::default(),
        };
        room.settle_water();
        room.find_chests();
        room.open_gates(games::Sport::Banzai);
        room.open_gates(games::Sport::Freeze);
        room
    }

    fn enter(&mut self, arrival: Arrival<C>) {
        // Nobody is in a room twice.
        let user = arrival.profile.id;
        self.turn_boards_over();
        self.show_out(Departure::Replaced, |visitor| visitor.profile.id == user);

        let landing = arrival.by.and_then(|by| Some((by, self.landing_on(by)?)));
        let sent = arrival.sent.filter(|_| landing.is_none());
        let (by, (at, height, facing)) = self.entrance_of(user, landing, sent);
        let mut unit = Unit::new(self.next_unit, at, height, facing)
            .with_status(Status::FlatControl, arrival.rights.level().to_string());
        unit.set_pace(arrival.pace);
        let mut visitor = Visitor {
            trail: [None, None],
            visit: arrival.visit,
            profile: arrival.profile,
            rights: arrival.rights,
            presence: arrival.presence,
            ears: arrival.ears,
            client: arrival.client,
            unit,
            bearing: Bearing::wearing(arrival.effect, curios::cycles_of(arrival.effect_for)),
            idleness: Idleness::default(),
            clicks: Clicks::default(),
            words: arrival.words,
            intent: None,
            glance: None,
            keys: arrival.keys,
            wired: arrival.wired,
            doings: gestures::Doings::default(),
            taps: Taps::default(),
            colours_at: 0,
            understands: arrival.understands,
            pocket: arrival.pocket,
            warned_at: None,
            is_trading: false,
            view: View::default(),
            headway: arrival.headway,
            expects: 0,
            ration: Ration::default(),
            tools: building::Tools::default(),
            leaps: false,
            by,
            is_travelling: false,
            muted_until: arrival.muted_until,
            silenced_until: arrival.silenced_until,
            cycles_to_go: None,
            is_leaving: false,
            guise: guise::Guise::default(),
        };

        // Put together before they are in: were they in a room that cannot describe them, nobody who
        // came in after them could be told who is there.
        let introduction = packet::users([(&visitor.profile, &visitor.unit, visitor.by)]);
        let Some(introduction) = self.sound(introduction) else {
            visitor.client.left(Departure::Unpresentable);
            return;
        };
        let status = self.sound(packet::user_status(&[visitor.unit.announce()]));

        self.broadcast(&introduction);
        if let Some(status) = status {
            self.broadcast(&status);
        }
        for packet in visitor.bearing.describe(visitor.unit.id()) {
            self.tell(packet);
        }

        self.next_unit = self.next_unit.wrapping_add(1);
        self.ground.occupied.insert(at);
        self.visitors.push(visitor);
        self.empty_cycles = 0;
        if let Some((by, _)) = landing {
            self.come_out(arrival.visit, by);
        }
        self.describe_to_newcomer(&arrival.welcome);
        self.tell_badges();
        if let Some(newcomer) = self.visitors.last() {
            if let Some(poll) = &arrival.poll {
                newcomer.client.send(poll);
            }
            self.ask_newcomer();
            for packet in &arrival.afterword {
                newcomer.client.send(packet);
            }
        }
        if sent.is_some() {
            self.arrive_glowing(arrival.visit);
        }
        self.meet_owner(arrival.visit);
        self.greet(user);
        let who = Who::Visitor(arrival.visit);
        if let Some(item) = self.ground.arrangement.top(at, None).map(|i| i.item.id) {
            self.step_on(who, item);
        }
        self.happen(Event::new(
            Cause::Entered,
            Some(Who::Visitor(arrival.visit)),
        ));
        if user != self.settings.owner.id {
            self.strive_for(user, Goal::VisitRoom);
        }
        if let Some((by, _)) = landing
            && !self.is_hopper(by)
        {
            self.strive_for(user, Goal::UseTeleporter);
        }
    }

    /// How somebody comes in who comes out of a teleporter or was sent by a box, or does neither, and where that is.
    fn entrance_of(
        &mut self,
        user: i32,
        landing: Option<(ItemId, Standpoint)>,
        sent: Option<Entrance>,
    ) -> (Entrance, Standpoint) {
        let kept = self.kept_place(user);
        let beside = match sent {
            Some(Entrance::Teleporter(by)) => self.landing_at(by).map(|at| (by, at)),
            _ => None,
        };
        if let Some((by, at)) = landing.or(beside) {
            return (Entrance::Teleporter(by), at);
        }
        if sent.is_none()
            && let Some(at) = kept
        {
            return (Entrance::Door, at);
        }
        let is_by_link = sent == Some(Entrance::Link);
        let by = if is_by_link {
            Entrance::Link
        } else {
            Entrance::Door
        };
        (by, self.at_the_door())
    }

    /// Where people come in, how high they stand there, and which way they face.
    fn at_the_door(&self) -> (Position, f64, Direction) {
        let layout = &self.ground.layout;
        let door = layout.door();
        let height = layout.tile(door).map(|tile| tile.stack_height());
        (door, height.unwrap_or_default(), layout.door_direction())
    }

    /// Tells the last to come in what the room looks like and who is in it, themselves included, and
    /// then whatever else was meant for them.
    fn describe_to_newcomer(&mut self, welcome: &[Packet]) {
        let layout = &self.ground.layout;
        let mut packets = vec![
            packet::height_map(layout, self.settings.tells),
            packet::floor_model(layout, self.settings.wall_height),
        ];
        if !self.residents.is_empty() {
            packets.push(packet::bots(
                self.residents.iter().map(|r| (&r.bot, &r.unit)),
            ));
        }
        if !self.companions.is_empty() {
            packets.push(pet::packet::pets(
                self.companions.iter().map(|c| (&c.pet, &c.unit)),
            ));
        }
        let seen: Vec<_> = self
            .visitors
            .iter()
            .filter(|visitor| !visitor.guise.is_unseen)
            .map(|v| (&v.profile, &v.unit, v.by))
            .collect();
        packets.push(packet::users(seen));

        // Between cycles nobody is on their way from one square to the next, so telling one client
        // about a unit takes nothing away from what the others hear of it at the next cycle.
        let now = self.wired.seen();
        let bots = self.residents.iter_mut().map(|resident| &mut resident.unit);
        let pets = self
            .companions
            .iter_mut()
            .map(|companion| &mut companion.unit);
        let people = self
            .visitors
            .iter_mut()
            .filter(|visitor| !visitor.guise.is_unseen)
            .map(|visitor| &mut visitor.unit);
        let units = bots.chain(pets).chain(people);
        let records: Vec<StatusRecord> = units.filter_map(|unit| unit.report(now)).collect();
        packets.push(packet::user_status(&records));
        packets.extend(
            self.residents
                .iter()
                .flat_map(|resident| resident.bearing.describe(resident.unit.id())),
        );
        packets.extend(self.visitors.iter().flat_map(|visitor| {
            let unit = visitor.unit.id();
            let is_asleep = visitor.idleness.is_asleep();
            visitor
                .bearing
                .describe(unit)
                .chain(is_asleep.then(|| packet::user_idle(unit, true)))
                .chain(visitor.show_shape())
        }));

        let Some(newcomer) = self.visitors.last() else {
            return;
        };
        for packet in packets {
            if let Some(packet) = self.sound(packet) {
                newcomer.client.send(&packet);
            }
        }
        self.tell_who_ignores_whom();
        for packet in welcome {
            newcomer.client.send(packet);
        }

        // The walls before the floor: the client puts up the floor's furniture as it comes in.
        let arrangement = &self.ground.arrangement;
        if let Some(walls) = self.sound(furniture_packet::wall_items(arrangement.wall_items())) {
            newcomer.client.send(&walls);
        }
        let hides_wired = self.settings.wired.hides_boxes || arrangement.rules(Rule::HiddenWired);
        let floor = arrangement
            .floor_items()
            .filter(|item| !hides_wired || !guise::is_wired(item));
        let floor: Vec<&FloorItem> = floor.collect();
        let floor = self.sound(furniture_packet::floor_items(floor.into_iter()));
        for packet in floor.into_iter().flatten() {
            newcomer.client.send(&packet);
        }
        let visit = newcomer.visit;
        self.warn_of_repeats(visit);
        self.explain_rules();
        self.describe_looks();
    }

    /// Somebody has their own words for what pets can do.
    fn name_tricks(&mut self, visit: VisitId, words: pet::Words) {
        if let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) {
            visitor.words = words;
        }
    }

    /// Keeps in mind where there are bots and pets and no people. Whoever wants to sit down where one does goes there as if
    /// it was free, as far as they get.
    fn note_figures(&mut self) {
        let bots = self
            .residents
            .iter()
            .map(|resident| resident.unit.position());
        let pets = self
            .companions
            .iter()
            .map(|companion| companion.unit.position());
        let is_free_of_people =
            |at: &Position| self.visitors.iter().all(|v| v.unit.position() != *at);
        self.ground.figures = bots.chain(pets).filter(is_free_of_people).collect();
    }

    fn walk(&mut self, visit: VisitId, to: Position) {
        let visit = self.led_by(visit);
        let may_walk = self.visitor(visit).is_some_and(|v| v.view.may_walk());
        if self.is_frozen(visit) || !may_walk {
            return;
        }
        self.note_figures();
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        if !visitor.clicks.admit(to)
            || (!visitor.leaps && fence::is_jumping(&self.companions, visit))
        {
            return;
        }
        if visitor.unit.may_walk() && self.wired.swallows_click(visit) {
            return;
        }
        let walked = visitor.walk(&mut self.ground, to);
        let unit = visitor.unit.id();
        // A step the clients have not heard the end of is told before the next one begins.
        let is_behind =
            visitor.unit.is_ahead_of_clients() || visitor.unit.is_still(self.wired.seen());
        let resync = (walked.set_off && is_behind).then(|| visitor.unit.catch_up());
        if walked.woke {
            self.tell_idle(unit, false);
        }
        if let Some(leap) = walked.leapt {
            self.tell(packet::leapt(unit, None, leap.from, leap.to));
        }
        if let Some(record) = resync {
            self.tell(packet::user_status(&[record]));
        }
        if let Some(leap) = walked.leapt {
            self.tread(Who::Visitor(visit), leap.from.0, leap.to.0);
            self.bring_horses_at_once();
        }
        if walked.woke {
            self.befall(Cause::WokeUp, Who::Visitor(visit));
        }
    }

    fn look(&mut self, visit: VisitId, at: Position) {
        let visit = self.led_by(visit);
        let now = self.wired.now();
        if self.ground.layout.holds(at)
            && let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit)
            // Whoever has just clicked somebody may have to stay as they are.
            && visitor.may_look()
            && !visitor.taps.swallows_look(now)
            && visitor.look(at)
        {
            self.reach_out(visit, at);
        }
    }

    /// Everybody's turn: they grow idle, then take a step. Gives back of whom the clients have
    /// to hear, and what bots are about to say.
    fn take_turns(&mut self, cycles: u32) -> (Vec<Who>, Vec<(BotId, String)>) {
        self.carry_out_intents();
        self.run_passages();
        self.note_figures();
        let has_doorstop = self.rules(Rule::DoorStop);
        let mut news = Vec::new();
        let mut moved = Vec::new();

        for visitor in &mut self.visitors {
            let unit = visitor.unit.id();
            if let Some(rules) = self.settings.idling
                && visitor
                    .idleness
                    .pass(cycles, rules, visitor.bearing.is_dancing())
            {
                news.push(packet::user_idle(unit, true));
                self.wired.note_deed(Cause::DozedOff, visitor.visit);
            }
            news.extend(visitor.bearing.pass(unit, cycles, self.settings.hold_for));
            news.extend(visitor.bearing.pass_effect(unit, cycles));
            if let Some(to) = visitor.clicks.renew()
                && visitor.view.may_walk()
                && !fence::is_jumping(&self.companions, visitor.visit)
            {
                let walked = visitor.walk(&mut self.ground, to);
                if walked.woke {
                    news.push(packet::user_idle(unit, false));
                    self.wired.note_deed(Cause::WokeUp, visitor.visit);
                }
                let leap = walked.leapt;
                news.extend(leap.map(|leap| packet::leapt(unit, None, leap.from, leap.to)));
            }

            let sign = visitor.unit.show_sign();
            news.extend(sign.map(|record| packet::user_status(&[record])));
            visitor.hurry(cycles);
            visitor.pass_glance(cycles);

            let from = visitor.unit.position();
            let was_seated = visitor.is_seated();
            let was_down = was_seated || visitor.is_lying();
            let caller = Caller {
                keys: Some((visitor.keys, &visitor.profile.groups)),
                gender: Some(visitor.profile.gender),
                effect: visitor.bearing.effect(),
            };
            caller.look_ahead(&self.ground.arrangement, &mut visitor.unit);
            if self.ground.step(&mut visitor.unit) {
                moved.push(Who::Visitor(visitor.visit));
            }
            if visitor.is_seated() && !was_seated {
                if let Some(packet) = visitor.bearing.stop_dancing(unit) {
                    news.push(packet);
                    self.wired.note_deed(Cause::StoppedDancing, visitor.visit);
                }
                self.wired.note_act(visitor.visit, Action::Sit);
            }
            let now_at = visitor.unit.position();
            if now_at != from {
                if was_down {
                    self.wired.note_act(visitor.visit, Action::Stand);
                }
                if visitor.idleness.stir() {
                    news.push(packet::user_idle(unit, false));
                    self.wired.note_deed(Cause::WokeUp, visitor.visit);
                }
                let top = self.ground.arrangement.top(now_at, None);
                let is_by_teleporter = top.is_some_and(|top| {
                    matches!(top.item.definition.kind.nature, Nature::Teleporter(_))
                });
                visitor.is_leaving |= self.settings.leave_by_door
                    && !has_doorstop
                    && !is_by_teleporter
                    && !Self::is_in_doorway(&self.journeys, visitor.visit)
                    && now_at == self.ground.layout.door()
                    && !Self::is_passing(&self.passages, visitor.visit);
            }
        }

        self.bring_horses(&mut moved);
        for packet in news {
            self.tell(packet);
        }
        let lines = self.run_bots(cycles, &mut moved);
        // Where bots stay where they are, time stands still for pets.
        if self.settings.bots.may_walk {
            self.run_pets(cycles, &mut moved);
        }
        if self.pets_due.pass(cycles) {
            self.pets_due = Countdown::of(WRITE_DOWN_EVERY);
            self.write_down_pets();
        }
        self.wired.have_stepped();
        (moved, lines)
    }

    /// Tells everybody where some people are now. Wired may have moved them since they took a step, and then
    /// clients do not hear of that. What follows them goes along.
    fn tell_of_steps(&mut self, moved: &[Who]) {
        // They take them when the cycle begins, whatever wired has done in it since.
        let began = self.wired.cycle_began();
        let mut records = Vec::with_capacity(moved.len());
        for &who in moved {
            let unit = self.unit_of_mut(who);
            records.extend(unit.and_then(|unit| unit.report(began)));
        }
        let steps = (!records.is_empty()).then(|| packet::user_status(&records));
        self.have_all_follow(moved, steps);
    }

    /// Somebody wants to go.
    /// Remembers where somebody stands, who goes and comes right back.
    fn keep_place(&mut self, visit: VisitId) {
        let now = self.wired.seconds();
        let Some(visitor) = self.visitor(visit) else {
            return;
        };
        let kept = (visitor.profile.id, visitor.unit.position(), now);
        self.kept_places.retain(|&(user, _, since)| {
            user != kept.0 && now.saturating_sub(since) <= PLACE_IS_KEPT
        });
        self.kept_places.push(kept);
    }

    /// Where somebody comes in whose place was kept, if nothing has been put there. They look as from the door.
    fn kept_place(&mut self, user: i32) -> Option<Standpoint> {
        let now = self.wired.seconds();
        let index = self.kept_places.iter().position(|kept| kept.0 == user)?;
        let (_, at, since) = self.kept_places.swap_remove(index);
        let layout = &self.ground.layout;
        let tile = layout.tile(at).filter(|tile| tile.is_walkable())?;
        (now.saturating_sub(since) <= PLACE_IS_KEPT)
            .then(|| (at, tile.stack_height(), layout.door_direction()))
    }

    fn walk_out(&mut self, visit: VisitId) {
        self.show_out(Departure::Asked, |visitor| visitor.visit == visit);
    }

    /// Ends the visits of everybody `whom` is true of.
    fn show_out(&mut self, why: Departure, whom: impl Fn(&Visitor<C>) -> bool) {
        while let Some(index) = self.visitors.iter().position(&whom) {
            let Some(who) = self.visitors.get(index).map(|visitor| visitor.visit) else {
                return;
            };
            self.happen(Event::new(Cause::Left, Some(Who::Visitor(who))));
            let Some(index) = self.visitors.iter().position(|v| v.visit == who) else {
                continue;
            };
            self.dismount(who, false);
            let user = self.visitor(who).map(|visitor| visitor.profile.id);
            self.leave_chests(who, user.unwrap_or_default());
            let keeper = self.keeper_of(Who::Visitor(who));
            let visitor = self.visitors.remove(index);
            self.wired.part_with(who);
            self.end_speeches_of(visitor.unit.id());
            self.leave_variables(keeper);
            let last_at = visitor.unit.position();
            self.ground.occupied.remove(last_at);
            if let Some(item) = self
                .ground
                .arrangement
                .top(last_at, None)
                .map(|i| i.item.id)
            {
                self.lighten(item);
            }
            if let Some(packet) = self.sound(packet::user_removed(visitor.unit.id())) {
                self.broadcast(&packet);
            }
            self.leave_the_team(&visitor);
            if why.shows_hotel_view()
                && let Some(packet) = self.sound(packet::hotel_view())
            {
                visitor.client.send(&packet);
            }
            if why == Departure::Blown
                && let Some(packet) = self.sound(packet::blown_away())
            {
                visitor.client.send(&packet);
            }
            visitor.client.left(why);
            self.follow_home(visitor.profile.id);
        }
    }

    fn visitor(&self, visit: VisitId) -> Option<&Visitor<C>> {
        self.visitors.iter().find(|visitor| visitor.visit == visit)
    }

    /// Looks for whoever goes by a number, for somebody else.
    fn meet(&self, visit: VisitId, unit: i32) {
        let encounter = |visitor: &Visitor<C>| Encounter {
            visit: visitor.visit,
            unit: visitor.unit.id(),
            rights: visitor.rights,
        };
        let Some(by) = self.visitor(visit).map(encounter) else {
            return;
        };
        if by.unit != unit {
            let mut others = self.visitors.iter();
            let other = others.find(|visitor| visitor.unit.id() == unit);
            self.ledger.enter(Entry::Met(by, other.map(encounter)));
        }
    }

    /// Says who goes by a number, for whoever asks.
    fn identify(&self, visit: VisitId, unit: i32) {
        let mut visitors = self.visitors.iter();
        if let Some(them) = visitors.find(|visitor| visitor.unit.id() == unit) {
            let (user, figure) = (them.profile.id, them.profile.figure.clone());
            self.ledger
                .enter(Entry::Identified(visit, unit, user, figure));
        }
    }

    /// Has the clients see that somebody is trading, or not any more. Whoever walks is seen to begin
    /// it at their next step.
    fn show_trading(&mut self, visit: VisitId, is_trading: bool) {
        let now = self.wired.now();
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        visitor.is_trading = is_trading;
        let unit = &mut visitor.unit;
        if is_trading {
            unit.set_status(Status::Trading, "");
            if unit.is_walking() {
                return;
            }
        } else {
            unit.clear_status(Status::Trading);
        }
        if let Some(record) = unit.report(now) {
            self.tell(packet::user_status(&[record]));
        }
    }

    /// Writes down who is awake.
    fn count_awake(&self, number: u32) {
        let awake = self.visitors.iter().filter(|v| !v.idleness.is_asleep());
        let awake = awake.map(|visitor| visitor.profile.id).collect();
        self.ledger.enter(Entry::Awake(number, awake));
    }

    fn tell_idle(&self, unit: i32, asleep: bool) {
        if let Some(packet) = self.sound(packet::user_idle(unit, asleep)) {
            self.broadcast(&packet);
        }
    }

    /// Tells everybody.
    fn tell(&self, packet: Result<Packet, WriteError>) {
        if let Some(packet) = self.sound(packet) {
            self.broadcast(&packet);
        }
    }

    /// Tells one person.
    fn tell_one(&self, visit: VisitId, packet: Result<Packet, WriteError>) {
        if let Some(packet) = self.sound(packet)
            && let Some(visitor) = self.visitor(visit)
        {
            visitor.client.send(&packet);
        }
    }

    fn broadcast(&self, packet: &Packet) {
        for visitor in &self.visitors {
            visitor.client.send(packet);
        }
        self.show_outside(packet);
    }

    /// A packet, if it could be put together. One that could not is a fault of ours, and is
    /// reported; the room goes on without it.
    fn sound<T>(&self, packet: Result<T, WriteError>) -> Option<T> {
        packet
            .inspect_err(|error| error!(room = %self.id, %error, "a packet could not be written"))
            .ok()
    }
}

impl<C: Client> Room<C> {
    /// Sees to what may have come of anything that was asked of the room.
    fn follow_up(&mut self) {
        self.declare();
        self.show_gauges_early();
        self.tell_environment();
    }
}

impl<C: Client> Room<C> {
    /// Does what it is told to.
    #[expect(
        clippy::too_many_lines,
        reason = "it is a list of what can be asked, with a line for each"
    )]
    fn obey(&mut self, command: Command<C>) {
        match command {
            Command::Enter(arrival) => self.enter(*arrival),
            Command::Leave(visit) => self.walk_out(visit),
            Command::KeepPlace(visit) => self.keep_place(visit),
            Command::Mute(visit, until) => self.mute(visit, until),
            Command::Silence(visit, until) => self.silence(visit, until),
            Command::Hush(is_quiet) => self.settings.chat.is_quiet = is_quiet,
            Command::Walk(visit, to) => self.walk(visit, to),
            Command::Understand(visit, what) => self.understand(visit, what),
            Command::Look(visit, at) => self.look(visit, at),
            Command::Say(visit, line) => self.say(visit, *line),
            Command::SayNothing(visit) => self.say_nothing(visit),
            Command::Type(visit, is_typing) => self.type_away(visit, is_typing),
            Command::Hear(visit, ears) => self.hear(visit, *ears),
            Command::Notify(visit, text) => self.notify(visit, text),
            Command::NotifyIn(visit, text, bubble) => self.notify_in(visit, text, bubble),
            Command::Introduce(visit, news) => self.introduce(visit, *news),
            Command::Place(visit, item, at) => self.place(visit, &item, at),
            Command::Move(visit, item, to, rotation) => self.move_item(visit, item, to, rotation),
            Command::Build(visit, tool) => self.take_tool(visit, tool),
            Command::SetLevel(visit, tile, level) => self.set_level(visit, tile, level),
            Command::PutAt(visit, item, spot) => self.put_at(visit, item, spot),
            Command::Adorn(visit, item, adorning) => self.adorn(visit, item, adorning),
            Command::AskRent(visit, item, is_for_good) => self.ask_rent(visit, item, is_for_good),
            Command::Rent(item, seconds) => self.rent(item, seconds),
            Command::MoveOnWall(visit, item, place) => self.move_wall_item(visit, item, place),
            Command::PickUp(visit, item) => self.pick_up(visit, item),
            Command::TryPickUp(visit, item) => self.try_pick_up(visit, item),
            Command::PickUpMany(visit, items) => self.pick_up_many(visit, &items),
            Command::GiveUp(visit, item, purpose) => self.give_up(visit, item, purpose),
            Command::Unwrap(visit, item) => self.unwrap_gift(visit, item),
            Command::CountAwake(number) => self.count_awake(number),
            Command::Meet(visit, unit) => self.meet(visit, unit),
            Command::Trade(visit, is_trading) => self.show_trading(visit, is_trading),
            Command::Use(visit, item) => self.use_item(visit, item),
            Command::Click(visit, item) => self.click(visit, item),
            Command::Handle(visit, item, handling) => self.handle(visit, item, handling),
            Command::Dim(visit, dimming) => self.dim(visit, &dimming),
            Command::BreakUp(item, prize) => self.break_up(item, prize.map(|prize| *prize)),
            Command::UseUp(visit, item, end) => self.use_up(visit, item, end),
            Command::Unpack(item, unpacked) => self.unpack(item, *unpacked),
            Command::Endow(visit, endowment) => self.endow(visit, endowment),
            Command::Music(visit, order) => self.order_music(visit, order),
            Command::Screen(visit, screen, order) => self.order_screen(visit, screen, order),
            Command::Quiz(question, seconds) => self.ask_everybody(question, seconds),
            Command::Vote(visit, is_yes) => self.vote(visit, is_yes),
            Command::Press(visit, pad) => self.play_pad(visit, &pad),
            Command::LoadDiscs(jukebox, discs) => self.load_discs(jukebox, discs),
            Command::UseAt(visit, item, place) => self.use_at(visit, item, place),
            Command::Recolour(visit, item, reach, to) => self.recolour(visit, item, reach, to),
            Command::AtAltar(visit, item, craft) => self.at_altar(visit, item, craft),
            Command::AskSpace(visit, item) => self.ask_space(visit, item),
            Command::WantSpace(visit, item) => self.want_space(visit, item),
            Command::CancelSpace(visit, item) => self.cancel_space(visit, item),
            Command::Promise(item, engraving) => self.show_promise(item, &engraving),
            Command::LetSpace(item, lease) => self.let_space(item, lease),
            Command::Engrave(visit, item, text) => self.engrave(visit, item, text),
            Command::CancelMystery(visit) => self.cancel_mystery(visit),
            Command::Unlocked(pair, is_done) => self.unlocked(pair, is_done),
            Command::Spent(item, is_gone) => self.spent(item, is_gone),
            Command::Reveal(item, seen) => self.reveal(item, &seen),
            Command::Appear(visit, figure, gender) => self.appear(visit, figure, gender),
            Command::Identify(visit, unit) => self.identify(visit, unit),
            Command::Lead(visit, lead) => self.lead(visit, lead),
            Command::Relink(visit, one, other) => self.relink(visit, one, other),
            Command::Stick(visit, note, place) => self.stick(visit, &note, place),
            Command::WriteNote(visit, note, writing) => self.write_note(visit, note, *writing),
            Command::ReadNote(visit, note) => self.read_note(visit, note),
            Command::TearOff(visit, item) => self.tear_off(visit, item),
            Command::Link(visit, one, other) => self.link(visit, one, other),
            Command::Unlink(items) => self.unlink(&items),
            Command::BelongTo(group) => self.settings.group = group,
            Command::Wired(command) => self.see_to_wired(command),
            Command::Chests(command) => self.see_to_chests(command),
            Command::PickAll(visit) => self.pick_all(visit),
            Command::ReturnLoans(visit) => self.return_loans(visit),
            Command::EjectAll(visit) => self.eject_all(visit),
            Command::ReturnTo(user) => self.return_to(user),
            Command::Entitle(visit, rights, wired) => self.entitle(visit, rights, wired),
            Command::Wear(visit, group, is_told) => self.wear(visit, group.as_ref(), is_told),
            Command::Honour(visit, score, wears) => self.honour(visit, score, wears),
            Command::KnowGroup(group) => self.know_group(&group),
            Command::Dress(crest, is_told) => self.dress(&crest, is_told),
            Command::HandKeys(visit, keys, groups) => self.hand_keys(visit, keys, groups),
            Command::Enrol(visit, role, is_told) => self.enrol(visit, role, is_told),
            Command::Order(visit, order) => self.order(visit, order),
            Command::Gesture(visit, gesture) => self.gesture(visit, gesture),
            Command::ShowTags(visit, unit) => self.show_tags(visit, unit),
            Command::Shove(by, whom, shove) => self.shove(by, whom, *shove),
            Command::Reconnect(visit, client) => self.reconnect(visit, client),
            Command::Vanish(visit, is_unseen) => self.vanish(visit, is_unseen),
            Command::Crickey(visit, line) => self.turn_crocodile(visit, &line),
            Command::TakeShape(visit, shape) => self.take_shape(visit, shape),
            Command::LeadOn(visit, whom) => self.lead_on(visit, whom),
            Command::LookInto(visit, item, clicked) => self.examine(visit, item, clicked),
            Command::Seek(visit, item) => self.seek_treasure(visit, item),
            Command::HideWired(are_hidden) => self.hide_wired(are_hidden),
            Command::Survey(visit, question) => self.survey(visit, question),
            Command::AllowDiagonals(allowed) => self.ground.allow_diagonals(allowed),
            Command::SetRollerSpeed(speed) => self.settings.rollers.speed = speed,
            Command::Revise(revision) => self.revise(*revision),
            Command::PlaceBot(visit, bot, at, licence) => self.place_bot(visit, *bot, at, licence),
            Command::MoveBot(visit, bot, to, facing) => self.move_bot(visit, bot, to, facing),
            Command::TakeBot(visit, bot, licence) => self.take_bot(visit, bot, licence),
            Command::AskBot(visit, bot, skill) => self.show_bot_setting(visit, bot, skill),
            Command::Teach(visit, bot, lesson) => self.teach(visit, bot, *lesson),
            Command::Brief(briefing) => self.brief(*briefing),
            Command::Equip(gear) => self.settings.gear = gear,
            Command::RuleBots(rule) => self.settings.bots.follow(rule),
            Command::PlacePet(visit, pet, at, licence) => self.place_pet(visit, *pet, at, licence),
            Command::MovePet(visit, pet, to, facing) => self.move_pet(visit, pet, to, facing),
            Command::TakePet(visit, pet, licence) => self.take_pet(visit, pet, licence),
            Command::ScratchPet(visit, pet, may) => self.go_scratch(visit, pet, may),
            Command::PetScratched(pet, by) => self.scratch_pet(pet, by),
            Command::GivePet(visit, pet) => self.approach_pet(visit, pet, Act::HandOver(pet)),
            Command::Redraw(visit, redrawing) => self.redraw(visit, redrawing),
            Command::ShowSquaresTaken(visit) => self.show_squares_taken(visit),
            Command::BanWords(words) => self.settings.chat.banned_words = words,
            Command::PutAway(visit) => self.put_away(visit),
            Command::WantToRespect(visit, user) => self.want_to_respect(visit, user),
            Command::Respected(visit, user, received) => self.respected(visit, user, received),
            Command::HandTo(visit, user) => self.go_to_give(visit, user),
            Command::InspectPet(visit, pet, now) => self.inspect_pet(visit, pet, now),
            Command::AskPet(visit, pet) => self.show_tricks(visit, pet),
            Command::RenamePet(visit, pet, name) => self.rename_pet(visit, pet, &name),
            Command::Groom(visit, horse, grooming) => self.groom(visit, horse, grooming),
            Command::Garden(visit, plant, what) => self.garden(visit, plant, what),
            Command::Court(visit, plants, wish, seeds) => self.court(visit, plants, wish, seeds),
            Command::Nest(visit, nest, order) => self.order_nest(visit, nest, order),
            Command::Sprout(seed, plant) => self.sprout(seed, plant.map(|plant| *plant)),
            Command::Born(litter, young) => self.have_young(&litter, young.map(|young| *young)),
            Command::LeaveCompost(compost) => self.put_out(&compost),
            Command::NameTricks(visit, words) => self.name_tricks(visit, words),
            Command::KnowSpecies(species) => self.learn_species(&species),
            Command::Redefine(changed) => self.redefine(&changed),
            Command::Film(what) => self.be_filmed(what),
            Command::Load(command) => self.load_up(command),
            Command::CloseUp => self.empty_cycles = EMPTY_CYCLES,
            Command::WriteDown(_done) => {
                self.write_down_rolled();
                self.write_down_bots();
            }
        }
    }
}

impl<C: Client> octane_runtime::Room for Room<C> {
    type Command = Command<C>;

    fn id(&self) -> RoomId {
        self.id
    }

    fn reach(&mut self, into_cycle: Duration) {
        self.catch_up_with(into_cycle);
    }

    fn due(&self) -> Option<Duration> {
        self.due_in_cycle()
    }

    fn load(&self) -> Load {
        let things = &self.ground.arrangement;
        let (width, length) = (self.ground.layout.width(), self.ground.layout.length());
        Load {
            items: things
                .floor_items()
                .len()
                .saturating_add(things.wall_items().len()),
            squares: usize::from(width).saturating_mul(usize::from(length)),
        }
    }

    fn apply(&mut self, mut command: Self::Command) {
        self.wired.interrupt();
        self.know_loans(&mut command);
        self.begin_wired();
        let fetched = match &command {
            Command::TakePet(visit, ..) => Some(Entry::Fetched(*visit, Lodged::Pet)),
            Command::TakeBot(visit, ..) => Some(Entry::Fetched(*visit, Lodged::Bot)),
            _ => None,
        };
        if let Some(command) = self.hold_back(command) {
            self.obey(command);
        }
        if let Some(fetched) = fetched {
            self.ledger.enter(fetched);
        }
        self.follow_up();
    }

    fn tick(&mut self, tick: Tick) -> Next {
        let clock = self.load.clock();
        let next = self.run_cycle(tick);
        load::stop_clock(clock);
        next
    }
}

impl<C: Client> Room<C> {
    /// Everything the room does in a cycle.
    fn run_cycle(&mut self, tick: Tick) -> Next {
        // Dropped cycles took no steps, but the time they stood for went by.
        let cycles = tick.skipped.saturating_add(1);

        // Whatever wired makes of somebody's leaving counts from the cycle that begins now.
        self.wired.begin_cycle(tick.skipped);
        self.begin_wired();
        self.timetable.look_ahead(cycles);
        self.show_out(Departure::Door, |visitor| visitor.is_leaving);

        self.run_wired(cycles);
        self.tell_flashes();
        self.burst_gifts(cycles);
        self.run_cracks(cycles);
        self.run_chores(cycles);
        self.keep_time(cycles);
        self.run_snares(cycles);
        self.run_shots(cycles);
        self.run_mysteries(cycles);
        self.run_rents(cycles);
        self.run_signs(cycles);
        self.run_music();
        self.run_tally(cycles);
        self.run_passes(cycles);
        self.turn_boards_over();
        self.run_screens();
        self.tend_plants();
        self.run_courtships(cycles);
        self.run_nests(cycles);
        self.run_rollers(cycles);
        self.run_journeys(cycles);
        self.run_fences(cycles);
        let before = self.whereabouts_now();
        let (mut moved, lines) = self.take_turns(cycles);
        self.notice_steps(&before);
        self.have_bots_talk(cycles, lines);
        self.turn_rollers(&mut moved);
        if let Some(rules) = self.settings.idling {
            self.show_out(Departure::Idle, |visitor| {
                visitor.rights != Rights::Owner && visitor.idleness.has_outstayed(rules)
            });
        }
        self.show_out(Departure::Kicked, |visitor| {
            visitor.cycles_to_go == Some(0) && !visitor.is_leaving
        });
        self.tell_of_steps(&moved);
        for record in std::mem::take(&mut self.afterwards) {
            self.tell(packet::user_status(&[record]));
        }
        self.declare();
        self.tell_environment();

        if !self.visitors.is_empty() || self.film.is_on() || self.load.is_on() {
            return Next::Run;
        }
        self.empty_cycles = self.empty_cycles.saturating_add(cycles);
        if self.empty_cycles > EMPTY_CYCLES {
            self.write_down_music();
            self.put_clocks_back();
            Next::Close
        } else {
            Next::Run
        }
    }
}
