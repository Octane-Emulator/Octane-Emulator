//! The hotel itself: who is in it, and where.
//!
//! One thread owns all of it and takes one [`Message`] at a time: what a client did, what the
//! database answered, whose visit to a room is over. So nothing in here is locked, and nothing in
//! here may wait. What takes long is done elsewhere and comes back as a message: the database
//! belongs to the [`Desk`], and the rooms to the runtime's workers.
//!
//! Between asking and being answered, anything may have happened. Whoever asked may be gone, or have
//! gone somewhere else. An answer is therefore only taken by somebody still waiting for it.

mod achievements;
mod adorning;
mod arcade;
mod badges;
mod belongings;
mod blueprints;
mod bots;
mod bundles;
mod buying;
mod calendar;
mod camera;
mod chat;
mod chests;
mod cinema;
mod clothing;
mod club;
mod collectibles;
mod command;
mod commons;
mod composer;
mod contest;
mod contracts;
mod cracking;
mod crafting;
mod creator;
mod deals;
mod dictation;
mod discarding;
mod door;
mod drawing;
mod earnings;
mod effects;
mod enrolling;
mod entrance;
mod estate;
mod events;
mod finery;
mod forums;
mod friends;
mod front;
mod furniture;
mod gestures;
mod gifts;
mod goals;
mod guide;
mod guilds;
mod habbicons;
mod habits;
mod handouts;
mod horses;
mod housekeeping;
mod insignia;
mod invitations;
mod ledger;
mod lending;
mod letters;
mod letting;
mod links;
mod livecam;
mod looks;
mod market;
mod member;
mod mentions;
mod moderation;
mod money;
mod music;
mod mystery;
mod naming;
mod navigator;
mod newcomers;
mod notes;
mod nursery;
mod papers;
mod parcels;
mod permissions;
mod pets;
mod picnic;
mod polls;
mod prizes;
mod profile;
mod progress;
mod promises;
mod provisions;
mod quests;
mod raid;
mod rcon;
mod reception;
mod recycler;
mod refit;
mod regime;
mod renting;
mod returning;
mod rooms;
mod sanctions;
mod screens;
mod settings;
mod shop;
mod soundboard;
mod stress;
mod studio;
mod sundry;
mod talents;
mod tasks;
mod teleporters;
mod tickets;
mod tracks;
mod trade;
mod translation;
mod treasure;
mod voucher;
mod wheel;
mod wired;
mod words;

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use commons::Commons;
pub use links::LinkAsker;
use links::Switchboard;
use octane_game::furniture::wired::Neighbour;
use octane_game::room::bot::{Manners, Serve};
use octane_game::{
    Census, Command, Departure, Disc, Entry, Face, ItemId, Loan, Needs, Playlists, Room, Stock,
    VisitId,
};
use octane_net::{ConnectionEvent, ConnectionId, Outbound, Source};
use octane_protocol::{Header, Spelled};
use octane_runtime::{ShardConfig, ShardConfigError, ShardPool};
use octane_session::{ConnectionLimits, Visitor};
use tracing::{Span, error_span};

use crate::account::{Ban, Ranks};
use crate::achievement::Achievements;
use crate::bot::Visitor as Caller;
use crate::camera::Takes;
use crate::camera::darkroom::Darkroom;
use crate::chat::Editor;
use crate::chest::counter::Counter;
use crate::clothing::Clothing;
use crate::command::Vocabulary;
use crate::craft::Workshop;
use crate::date::zone;
use crate::friend::{Accepted, Asker, Person, Prospect};
use crate::furniture::drawing::Studio;
use crate::furniture::{Catalogue, StoredItem};
use crate::gauges::Waits;
use crate::guild::badge::Parts;
use crate::guild::invitation::Throttle;
use crate::guild::painter::Painter;
use crate::house::House;
use crate::knowledge::{Knowledge, Lesson, Subject, Texts};
use crate::link::{Granted, Networks};
use crate::looks::figures::Figures;
use crate::market::Shelf;
use crate::moderation::Handbook;
use crate::music::Songs;
use crate::navigator::{Directory, Results, Saved};
use crate::pet::{Fauna, Whereabouts};
use crate::poll::Polls;
use crate::purse::Verdict;
use crate::quest::Quests;
use crate::reception::Enquiry;
use crate::recycler::Prizes;
use crate::room::RoomRecord;
use crate::room::door::PasswordTries;
use crate::room::estate::Founding;
use crate::room::line::Lines;
use crate::room::occupant::Occupant;
use crate::room::regime::Named;
use crate::session::{Guest, Latency, Request, Session, Window, packet};
use crate::session::{LOAD_ROOM, LOG_IN, SET_ROOM};
use crate::shop::{Assortment, Shop};
use crate::soundboard::Soundboard;
use crate::store::{Desk, Login, Store, StoreError};
use crate::talent::Talents;
use crate::task::Tasks;
use crate::track::Tracks;
use crate::trade::{Ending, Trade};
use crate::translation::Translator;
use crate::voucher::Tries;
use crate::wheel::Wheel;
pub use belongings::Belongings;
pub use command::Trader;
pub use creator::Regulations;
pub use estate::Cleared;
use friends::Searches;
pub(crate) use handouts::Handouts;
use housekeeping::Office;
pub use housekeeping::Rest;
pub use letters::Answer;
use letters::{BETWEEN_CLEANINGS, BroughtAlong};
use moderation::Watch;
pub use money::{News, Remark, Sequel};
use money::{Payday, paydays};
use progress::Gains;
pub(crate) use provisions::Expected;
pub use regime::{Decree, Roll};
pub use rooms::{Finding, Found, Interior, Lookup};
use rooms::{OpenRoom, Visit};
pub use settings::Change;
pub use teleporters::Way;

/// How many threads ask the database. What waits there waits for the network, not for a processor.
const CLERKS: usize = 9;

/// Something the hotel has to know.
#[derive(Debug)]
pub enum Message {
    /// Something that came of what was going on then, which is reported with it.
    About(Span, Box<Message>),
    /// Something happened on a connection.
    Connection(ConnectionEvent),
    /// The reception has to know something, for a web page.
    Asked(Enquiry),
    /// The hotel's website wants something done, and waits for an answer.
    Ordered(Box<crate::rcon::Order>, crate::rcon::Waiting),
    /// It has been looked up where a way out leads that somebody has come to.
    LeadsOut {
        /// The visit they are on.
        visit: VisitId,
        /// The room, with what they are to it. `None` is nowhere.
        to: Result<Option<Box<(RoomRecord, crate::room::Standing)>>, StoreError>,
    },
    /// It has been looked up where a teleporter leads that somebody is in.
    TeleporterLeads {
        /// The visit they are on.
        visit: VisitId,
        /// The other one and its room, with what they are to that. `None` is nowhere.
        to: Result<Option<Way>, StoreError>,
    },
    /// Two teleporters have been written down as leading to each other.
    TeleportersLinked {
        /// The visit of whoever has asked.
        visit: VisitId,
        /// Which two.
        pair: (ItemId, ItemId),
        /// Which ones led to either until now.
        left: Result<Vec<ItemId>, StoreError>,
    },
    /// The ticket on a connection has been looked up.
    TicketChecked {
        /// On which connection, and which ticket.
        offered: (ConnectionId, octane_session::Ticket),
        /// Whose it is.
        login: Result<Login, StoreError>,
    },
    /// Somebody turned out to be on another machine, and the bans have been looked up again.
    MachineChecked {
        /// Which connection.
        id: ConnectionId,
        /// The ban on them, if there is one.
        ban: Result<Option<Ban>, StoreError>,
    },
    /// A room has been looked up.
    RoomFound {
        /// Which connection.
        id: ConnectionId,
        /// What for.
        lookup: Lookup,
        /// The room, and what they are to it.
        found: Found,
    },
    /// What is in a room that is to open has been looked up.
    RoomFurnished {
        /// Which room.
        room: i32,
        /// What is in it.
        interior: Result<Box<Interior>, StoreError>,
    },
    /// What somebody has that is in no room has been looked up.
    BelongingsRead {
        /// Which connection.
        id: ConnectionId,
        /// What they have.
        belongings: Result<Box<Belongings>, StoreError>,
    },
    /// What somebody wanted with a Link has been seen to.
    WishGranted(LinkAsker, Result<Box<Granted>, StoreError>),
    /// Furniture that a box wants in a room has been made, if it could be.
    Made {
        /// Which room.
        room: i32,
        /// What it wants.
        stock: Stock,
        /// What there is of it now.
        made: Result<Vec<StoredItem>, StoreError>,
    },
    /// The networks and Links of somebody have been looked up again.
    NetworksRead {
        /// Whose.
        user: i32,
        /// What they are.
        networks: Result<Networks, StoreError>,
    },
    /// What others have that a room goes by has been looked up.
    LoanFound {
        /// Which room.
        room: i32,
        /// What was looked up.
        asked: Needs,
        /// What they have.
        loan: Result<Loan, StoreError>,
    },
    /// Who some people are has been looked up, for a room they are not in.
    FacesFound {
        /// The room.
        room: i32,
        /// Whom it has asked for.
        asked: Vec<i32>,
        /// Who they are, as far as there are such users.
        faces: Result<Vec<Face>, StoreError>,
    },
    /// What the other rooms of an owner offer has been looked up, for somebody who opens a box or sets it.
    NeighboursFound {
        /// The room that is in.
        room: i32,
        /// What the others offer.
        neighbours: Result<Vec<Neighbour>, StoreError>,
    },
    /// Who has called while the owner of a room was away has been looked up, for its doormen.
    CallersFound {
        /// Which room.
        room: i32,
        /// Who.
        callers: Result<Vec<Caller>, StoreError>,
    },
    /// Where somebody's pets are that are in rooms has been looked up.
    PetsFound {
        /// Which connection.
        id: ConnectionId,
        /// Where.
        pets: Result<Vec<Whereabouts>, StoreError>,
    },
    /// What there is in a tab of the navigator has been looked up.
    Browsed {
        /// Which connection.
        id: ConnectionId,
        /// What there is, or `None` when there is no such tab.
        results: Result<Option<Results>, StoreError>,
    },
    /// A search has been written down that somebody wants to keep.
    SearchKept {
        /// Which connection.
        id: ConnectionId,
        /// The search.
        search: Result<Saved, StoreError>,
    },
    /// A room to meet people in has been looked for.
    MeetingPlaceFound {
        /// Which connection.
        id: ConnectionId,
        /// Whether they are told as well that there is one.
        is_told: bool,
        /// The room, if there is one.
        room: Result<Option<i32>, StoreError>,
    },
    /// Somebody's rooms have been counted, who wants to know whether they may have another.
    RoomsCounted {
        /// Which connection.
        id: ConnectionId,
        /// How many they have.
        count: Result<i32, StoreError>,
        /// How many they may have.
        most: i32,
    },
    /// A room has been made, if it could be.
    RoomFounded {
        /// The connection of whoever wants it.
        id: ConnectionId,
        /// What became of it, and how many rooms they may have.
        founding: (Result<Founding, StoreError>, i32),
    },
    /// A room has been deleted, if it could be, and what was in it is back with its owners.
    RoomDeleted {
        /// Which room it was.
        room: i32,
        /// What came of it.
        cleared: Box<Result<Cleared, StoreError>>,
    },
    /// A change to a room has been written down, if it could be.
    RoomChanged {
        /// The connection of whoever changed it.
        id: ConnectionId,
        /// What is different.
        change: Change,
        /// Whether it is written down.
        written: Result<(), StoreError>,
    },
    /// Who has rights in a room, or is banned from it, has been looked up.
    RollRead {
        /// Which connection.
        id: ConnectionId,
        /// Which room.
        room: i32,
        /// Which of the two.
        roll: Roll,
        /// Who.
        people: Result<Vec<Named>, StoreError>,
    },
    /// Something about who may do what in a room has been written down, if it could be. `None` when
    /// nothing came of it.
    Decreed {
        /// Which room.
        room: i32,
        /// What.
        decree: Result<Option<Decree>, StoreError>,
    },
    /// Who would like to be a friend of somebody's has been looked up.
    AskersFound {
        /// Which connection.
        id: ConnectionId,
        /// Who.
        askers: Result<Vec<Asker>, StoreError>,
    },
    /// Whoever somebody would like to be a friend of has been looked up.
    ProspectFound {
        /// Which connection.
        id: ConnectionId,
        /// Who that is, or `None` when there is nobody.
        them: Result<Option<Prospect>, StoreError>,
    },
    /// Somebody has said yes to others who would like to be friends.
    Befriended {
        /// Which user.
        user: i32,
        /// What came of it.
        accepted: Result<Accepted, StoreError>,
    },
    /// People have been looked for by the beginning of their names.
    PeopleFound {
        /// Which connection.
        id: ConnectionId,
        /// What was looked for.
        name: String,
        /// Who was found.
        people: Result<Vec<Person>, StoreError>,
    },
    /// A heading for somebody's friends has been written down.
    HeadingAdded {
        /// Which connection.
        id: ConnectionId,
        /// What it says.
        name: String,
        /// Its number.
        heading: Result<i32, StoreError>,
    },
    /// Conversations were made of what somebody has in the log.
    BroughtAlong {
        /// Which user.
        user: i32,
        /// Whether that worked.
        done: Result<(), StoreError>,
    },
    /// A line for a friend is in the conversation of the two.
    Written {
        /// Who wrote it.
        from: i32,
        /// To whom.
        to: i32,
        /// What.
        text: String,
        /// When.
        at: i64,
        /// Whether it could be put there.
        kept: Result<(), StoreError>,
    },
    /// Something about what somebody has written or reads is known.
    Corresponded {
        /// Which user.
        user: i32,
        /// What.
        answer: Answer,
    },
    /// Something has become of money.
    Money(News),
    /// Somebody has got further with an achievement.
    Achieved(Box<achievements::News>),
    /// Something has become of what somebody buys.
    Buying(Box<buying::News>),
    /// Something of the shop has been looked up for whoever is on a connection.
    ShopBrowsed(ConnectionId, shop::Browse),
    /// Somebody who is not in the hotel, and is to be let trade or not, has been looked up: which user
    /// they are, and of which rank.
    TraderFound(Trader, Result<Option<(i32, i32)>, StoreError>),
    /// The database is done with a trade.
    Traded {
        /// Which.
        trade: Box<Trade>,
        /// What came of it.
        verdict: Result<Verdict, StoreError>,
    },
    /// Somebody has rented something for longer, or has it for good.
    Renewed(Box<renting::Renewal>),
    /// Something has become of what somebody gives somebody.
    Gift(Box<gifts::News>),
    /// Something has become of what somebody has broken.
    Broken(Box<cracking::News>),
    /// A box with a pet in it is open, or not.
    Unpacked(Box<parcels::News>),
    /// Somebody has clothing in their wardrobe that came as furniture, or not.
    Redeemed(clothing::Redeeming, Result<bool, StoreError>),
    /// Somebody has an effect, or not.
    Endowed(effects::Endowing),
    /// The database has something to say of a space that is rented.
    Letting(letting::News),
    /// Something has become known of the playlists for screens.
    Screening(screens::Screening),
    /// Somebody was to have a saddle back.
    Unsaddled(horses::Unsaddled),
    /// Which discs are in a jukebox that has come into this room.
    DiscsFound {
        /// The room.
        room: i32,
        /// The jukebox.
        jukebox: ItemId,
        /// The discs.
        discs: Result<Vec<Disc>, StoreError>,
    },
    /// The database is done with a box that two people have opened.
    Mystery(mystery::News),
    /// Something has become of somebody's membership of a club.
    Club(Box<club::News>),
    /// The database has something to say of what the club gives.
    Member(member::News),
    /// Something has become of a code somebody has handed in.
    Voucher(voucher::News),
    /// Something has become of somebody's badges.
    Badges(badges::News),
    /// Something has become of what a box gives.
    Handout(Box<handouts::News>),
    /// Something has become of what goes into a chest or comes out of one.
    Chest(Box<chests::News>),
    /// Something has become of a room that is sold.
    Bundle(Box<bundles::News>),
    /// Something has come of what somebody asked about groups, if anything has.
    Guild(ConnectionId, Box<guilds::Answer>),
    /// Something has become of what somebody asked who looks after the hotel, or who needs them.
    Moderation(ConnectionId, Box<moderation::News>),
    /// The database has answered something that was asked in the staff's own window.
    Housekeeping(Rest),
    /// Something has become of a photo somebody has taken.
    Camera(ConnectionId, Box<camera::News>),
    /// Something has come of what this user asked about the marketplace.
    Market(i32, Box<market::News>),
    /// Something has become of a deal.
    Deal(Box<deals::News>),
    /// Something has become of the furniture in a room, or of its bots or pets.
    Entered {
        /// Which room.
        room: i32,
        /// What.
        entry: Entry,
    },
    /// Somebody is no longer in a room.
    VisitEnded {
        /// Whose visit.
        visit: VisitId,
        /// Why, or `None` when the room could not say.
        why: Option<Departure>,
    },
    /// There is no more of a room, and nothing comes of what is sent to it.
    RoomGone {
        /// Which room.
        room: i32,
        /// Which opening of any room it was.
        number: u64,
    },
    /// Everything that was on its way to the database when somebody asked for this is there.
    Settled,
    /// Something the hotel knows has been read again, as somebody asked: what, and what it says now.
    Learnt(ConnectionId, Subject, Result<Lesson, StoreError>),
    /// A paper was to be put up or taken off.
    Papered(Box<papers::Papering>, Result<bool, StoreError>),
    /// The hotel is to close.
    Close,
}

impl From<ConnectionEvent> for Message {
    fn from(event: ConnectionEvent) -> Self {
        Self::Connection(event)
    }
}

/// Why the hotel cannot open.
#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    /// Its rooms cannot be run like this.
    #[error("the rooms cannot be run: {0}")]
    Rooms(#[from] ShardConfigError),
    /// There are no threads for it.
    #[error("a thread could not be started: {0}")]
    Thread(#[from] std::io::Error),
}

/// The time a message is handled at.
#[derive(Debug, Clone, Copy)]
struct Moment {
    /// For measuring how long ago something was.
    instant: Instant,
    /// For the database and the clients, in milliseconds since 1970.
    millis: i64,
}

impl Moment {
    fn now() -> Self {
        let since_1970 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        Self {
            instant: Instant::now(),
            millis: i64::try_from(since_1970.as_millis()).unwrap_or(i64::MAX),
        }
    }

    const fn seconds(self) -> i64 {
        self.millis.div_euclid(1000)
    }
}

/// When so much time from now has gone by.
fn after(time: Duration) -> Instant {
    let now = Instant::now();
    now.checked_add(time).unwrap_or(now)
}

/// What the hotel is to do next.
enum Next {
    /// To see to this.
    Message(Message),
    /// To look whether those came for whom a place was held, and whether anything is too old.
    Turn,
    /// To close.
    Close,
}

/// The hotel. See the [module](self) for how it works.
#[derive(Debug)]
pub struct Hotel {
    house: House,
    catalogue: Arc<Catalogue>,
    shop: Shop,
    /// The editions that lots are to be drawn for, by their offers.
    raffles: HashMap<i32, buying::Raffle>,
    /// What there is to achieve.
    achievements: Achievements,
    /// What people become by that.
    talents: Talents,
    /// The quests there are.
    quests: Arc<Quests>,
    /// The tasks of the day.
    tasks: Tasks,
    /// The reward tracks.
    tracks: Tracks,
    /// What was last shown of the marketplace.
    shelf: Shelf,
    /// How people have used the camera.
    takes: HashMap<i32, Takes>,
    /// For how many seconds people have skated since that last counted for this.
    skated: HashMap<(i32, &'static str), i32>,
    /// When it is next counted how long everybody has been here.
    counts_time_at: Instant,
    /// When it is next looked who is out of the club.
    clubs_at: Option<Instant>,
    /// When the next event in a room is over.
    events_at: Option<Instant>,
    /// When it is next looked whether everybody has their day's worth of respects again. `None` while it is asked.
    day_ends_at: Option<Instant>,
    /// Whether the database is busy with the club's payday.
    is_payday: bool,
    /// Whether its rooms have stopped for good.
    is_over: bool,
    /// Who has tried which codes, by their numbers.
    codes_tried: HashMap<i32, Tries>,
    /// The deal that is held out to everybody, or 0.
    deal: i32,
    /// When the shop was last read again.
    restocked_at: Option<Instant>,
    /// What those who look after the hotel go by, and have to see to.
    watch: Watch,
    /// What staff have changed about how it is run.
    office: Office,
    editor: Editor,
    texts: Texts,
    /// By which words people type what.
    vocabulary: Vocabulary,
    ranks: Ranks,
    /// What barkeepers have.
    menu: Arc<[Serve]>,
    manners: Arc<Manners>,
    /// The animals there are.
    fauna: Fauna,
    /// The guides and guardians on duty.
    duty: guide::Duty,
    /// The songs that may be on a disc.
    songs: Arc<Songs>,
    /// The playlists for screens, as far as they are known.
    playlists: Arc<Playlists>,
    /// How it sorts its rooms.
    directory: Arc<Directory>,
    /// How many people there are, and how many rooms are open; for its wired.
    census: Arc<Census>,
    desk: Desk,
    studio: Studio,
    /// What clients know of furniture.
    archive: refit::Archive,
    /// Where photos are made.
    darkroom: Darkroom,
    painter: Painter,
    /// Where messages to the hotel go; for the occupants of its rooms.
    inbox: Sender<Message>,
    limits: ConnectionLimits,
    sessions: HashMap<ConnectionId, Session>,
    /// Which connection a user is on. Nobody is in twice.
    connections: HashMap<i32, ConnectionId>,
    /// The same by their names, in small letters.
    names: HashMap<String, ConnectionId>,
    /// When people have last named somebody.
    callers: mentions::Callers,
    /// What people see who are in no room.
    lobby: front::Lobby,
    /// What is hidden in the rooms.
    treasure: crate::treasure::Map,
    /// Who may come back.
    returning: returning::Returning,
    /// The livecam, and who watches it.
    livecam: livecam::Livecam,
    sundry: sundry::Sundry,
    /// The rooms that programs have had filled.
    stress: stress::StressRuns,
    ceremonies: habits::Ceremonies,
    raids: raid::Raids,
    /// Who has lines of chat translated.
    translator: Translator,
    rooms: ShardPool<Room<Occupant>>,
    /// Whose visits there are, and to which room.
    visits: HashMap<VisitId, Visit>,
    /// The rooms that are open. One that everybody has left is forgotten, and opened again from the
    /// database for the next to come in.
    open: HashMap<i32, OpenRoom>,
    /// The rooms whose furniture is being looked up, and who waits for that.
    openings: rooms::Openings,
    /// The rooms that are being deleted or have been. Nobody gets into one, whatever was known of it
    /// before.
    deleted: HashSet<i32>,
    /// When rooms were last closed and opened again because somebody wanted that.
    reloads: HashMap<i32, Instant>,
    /// What the badges of groups can be made of.
    guild_parts: Parts,
    /// The clothing that is sold as furniture.
    clothing: Clothing,
    /// How everybody stands by the badges they have.
    decorated: insignia::Decorated,
    /// Which parts of figures are free, and which are for the club.
    figures: Arc<Figures>,
    /// What can be made out of furniture.
    workshop: Workshop,
    /// What there is to win from the recycler.
    prizes: Prizes,
    /// The wheel of fortune.
    wheel: Wheel,
    /// The polls there are.
    polls: Polls,
    /// The pads of the soundboard, and who has to wait before they press another.
    soundboard: Soundboard,
    /// When who can use that again, in seconds since 1970.
    recycles_at: HashMap<i32, i64>,
    /// Who was asked of late to join which group.
    throttle: Throttle,
    /// When a group was last given another badge, or, where that is said, a forum or none.
    guild_changes: HashMap<(i32, bool), Instant>,
    tries: PasswordTries,
    searches: Searches,
    brought_along: BroughtAlong,
    /// What boxes are giving people.
    handouts: Handouts,
    /// What they have got people further with.
    gains: Gains,
    /// Who waits for a place in which room.
    lines: Lines,
    /// When it is looked in which rooms whether those came for whom a place was held, soonest first.
    turns: VecDeque<(Instant, i32)>,
    switchboard: Switchboard,
    /// What rooms let each other go by.
    commons: Commons,
    next_visit: u64,
    next_lookup: u64,
    opened_at: Instant,
    /// When what is too old is thrown away.
    cleans_at: Instant,
    /// When it is next looked what of all that people have with them is not rented any more.
    rents_at: Instant,
    /// When the next effect of somebody is over.
    effects_at: Option<Instant>,
    /// When something is to be done about what people may do whatever their rank says.
    owning: permissions::Owning,
    /// Everybody who trades.
    trades: Vec<Trade>,
    /// How long packets have waited since somebody last asked.
    waits: Waits,
    /// Everybody who puts something in a chest.
    counters: Vec<Counter>,
    /// Those who stopped dealing for something else that is to come, and until when their clients wait for it.
    replaced: Vec<(Instant, i32)>,
    /// Those whose counters the database is busy with.
    settling: Vec<contracts::Settling>,
    /// What went into a chest last, or came out of several, by its number.
    last_batch: i64,
    /// When everybody is next given what for.
    paydays: Vec<Payday>,
    /// When it closes by itself, if somebody has said that it is to.
    closes_at: Option<Instant>,
}

/// The navigator with the rooms the staff have picked where the settings want them.
fn with_picks(directory: Directory, house: &House) -> Arc<Directory> {
    Arc::new(directory.with_picks_under(house.navigator.staff_picks))
}

impl Hotel {
    /// Opens a hotel that knows this much and takes in what is sent to `inbox`.
    ///
    /// # Errors
    ///
    /// [`OpenError`] when its threads cannot be started.
    #[expect(
        clippy::too_many_lines,
        reason = "it is a list of what a hotel consists of"
    )]
    pub fn open(
        house: House,
        knowledge: Knowledge,
        store: &Arc<dyn Store>,
        inbox: Sender<Message>,
    ) -> Result<Self, OpenError> {
        let mut hotel = Self {
            shop: open_shop(knowledge.assortment, &knowledge.catalogue, &house),
            deal: house.shop.deal,
            restocked_at: None,
            limits: ConnectionLimits::new(house.limits),
            desk: Desk::open(CLERKS, store, inbox.clone())?,
            decorated: insignia::Decorated::default(),
            figures: Figures::open(&house.looks),
            archive: refit::Archive::open(knowledge.gamedata, &house, &inbox)?,
            studio: Studio::open(house.drawings.clone())?,
            painter: Painter::open(&house.camera.painter, &knowledge.guild_parts)?,
            darkroom: Darkroom::open(&house.camera.darkroom, knowledge.guild_parts.clone())?,
            rooms: ShardPool::spawn(ShardConfig {
                slow_cycle: house.slow_cycle,
                ..ShardConfig::default()
            })?,
            watch: Watch::new(Handbook::new(knowledge.manual), knowledge.tickets),
            editor: Editor::new(&house.chat, knowledge.words, knowledge.bubbles),
            vocabulary: Vocabulary::new(&knowledge.texts),
            texts: knowledge.texts,
            ranks: knowledge.ranks,
            menu: knowledge.menu,
            manners: knowledge.manners,
            fauna: knowledge.fauna,
            directory: with_picks(knowledge.directory, &house),
            census: Arc::default(),
            talents: Talents::new(
                &knowledge.talents,
                &knowledge.achievements,
                &knowledge.catalogue,
            ),
            gains: Gains::of(&knowledge.quests, &knowledge.tasks),
            quests: Arc::new(knowledge.quests),
            tasks: knowledge.tasks,
            tracks: knowledge.tracks,
            workshop: Workshop::new(knowledge.recipes, &knowledge.catalogue),
            prizes: Prizes::new(knowledge.prizes, &knowledge.catalogue),
            wheel: knowledge.wheel,
            polls: knowledge.polls,
            soundboard: Soundboard::new(knowledge.sounds),
            recycles_at: HashMap::new(),
            catalogue: Arc::new(
                knowledge
                    .catalogue
                    .with_chests(house.chests)
                    .with_zone(zone(&house.timezone)),
            ),
            songs: Arc::new(knowledge.songs),
            duty: guide::Duty::new(crate::guide::Guides::new(house.guides), Moment::now()),
            playlists: Arc::default(),
            clothing: knowledge.clothing,
            achievements: knowledge.achievements,
            shelf: Shelf::default(),
            takes: HashMap::new(),
            skated: HashMap::new(),
            counts_time_at: achievements::next_count(Instant::now()),
            lines: Lines::new(house.holds_places_for),
            trades: Vec::new(),
            waits: Waits::default(),
            counters: Vec::new(),
            replaced: Vec::new(),
            settling: Vec::new(),
            last_batch: 0,
            paydays: paydays(&house.money.payouts, Instant::now()),
            office: Office::new(&house, Instant::now()),
            translator: Translator::new(house.translation.clone()),
            house,
            inbox,
            sessions: HashMap::new(),
            connections: HashMap::new(),
            names: HashMap::new(),
            callers: mentions::Callers::default(),
            sundry: sundry::Sundry::default(),
            stress: stress::StressRuns::default(),
            ceremonies: habits::Ceremonies::default(),
            raids: raid::Raids::default(),
            lobby: front::Lobby::new(knowledge.front, knowledge.goal, knowledge.calendars),
            treasure: knowledge.hunts.into(),
            returning: returning::Returning::default(),
            livecam: livecam::Livecam::default(),
            visits: HashMap::new(),
            open: HashMap::new(),
            openings: rooms::Openings::default(),
            deleted: HashSet::new(),
            reloads: HashMap::new(),
            guild_parts: knowledge.guild_parts,
            guild_changes: HashMap::new(),
            throttle: Throttle::default(),
            tries: PasswordTries::default(),
            searches: Searches::new(),
            brought_along: BroughtAlong::new(),
            handouts: Handouts::default(),
            turns: VecDeque::new(),
            switchboard: Switchboard::default(),
            commons: Commons::default(),
            next_visit: 0,
            next_lookup: 0,
            opened_at: Instant::now(),
            cleans_at: after(BETWEEN_CLEANINGS),
            effects_at: None,
            owning: permissions::Owning::new(Instant::now()),
            rents_at: after(renting::BETWEEN_LOOKS),
            closes_at: None,
            raffles: HashMap::new(),
            clubs_at: None,
            events_at: None,
            day_ends_at: Some(Instant::now()),
            is_payday: false,
            is_over: false,
            codes_tried: HashMap::new(),
        };
        hotel.clubs_at = hotel.looks_at_clubs(Instant::now());
        Ok(hotel)
    }

    /// Runs the hotel until it is told to close or the time for it has come, and closes it: everybody is written down as gone,
    /// the rooms stop, and the clients are left to try again.
    pub fn run(mut self, messages: &Receiver<Message>) {
        self.read_playlists();
        self.fill_in_badges();
        self.mix_colours();
        loop {
            match self.next(messages) {
                Next::Message(message) => self.handle(message, Moment::now()),
                Next::Turn => {
                    self.take_turns(Moment::now());
                    self.close_lonely(Moment::now());
                    self.clean_up(Moment::now());
                    self.collect_rents(Moment::now());
                    self.end_effects(Moment::now());
                    self.tend_permissions(Moment::now());
                    self.pay_out(Moment::now());
                    self.draw_lots(Moment::now());
                    self.close_clubs(Moment::now());
                    self.close_events(Moment::now());
                    self.begin_day(Moment::now());
                    self.answer_calls(Moment::now());
                    self.tend_guides(Moment::now());
                    self.tend_front(Moment::now());
                    self.keep_time(Moment::now());
                    self.close_counters(Moment::now());
                    self.end_waiting_for_deals(Moment::now());
                    self.count_time(Moment::now());
                    self.tend_returning(Moment::now());
                    self.hold_ceremonies(Moment::now());
                    self.tend_livecam(Moment::now());
                }
                Next::Close => break,
            }
        }

        self.honour_tokens(Moment::now());
        self.void_tickets();
        let ids: Vec<ConnectionId> = self.connections.values().copied().collect();
        for id in ids {
            self.check_out(id, Moment::now());
        }
        self.sessions.clear();
        // The rooms hold on to their clients as well.
        let panicked = self.rooms.shutdown();
        self.is_over = true;
        if panicked > 0 {
            tracing::error!(panicked, "some rooms' workers had panicked");
        }
        // What was done in them up to the end counts, and so does what the clerks are about to say of it.
        self.desk
            .ask(ledger::MOVABLES, |_| Ok(()), |_| Message::Settled);
        while let Ok(message) = messages.recv() {
            match message.bare() {
                Message::Settled => break,
                Message::Chest(news) => self.chest_moved(*news, Moment::now()),
                // There is no room any more to put it in.
                Message::Made { room, stock, made } => {
                    self.put_out(room, stock, made, Moment::now());
                }
                Message::Entered {
                    entry: Entry::Granted(visit, boon),
                    ..
                } => {
                    if let Some(visit) = self.visits.get(&visit) {
                        let meant = self.gift_money();
                        self.handouts.give_last(&self.desk, visit.user, boon, meant);
                    }
                }
                Message::Entered {
                    room,
                    entry: Entry::ChestGave(visit, gift),
                } => {
                    if let Some(user) = self.visits.get(&visit).map(|visit| visit.user) {
                        self.chest_gave_last(room, user, *gift, Moment::now());
                    }
                }
                Message::Entered { room, entry } => {
                    ledger::write_down(&self.desk, &mut self.commons.written, room, &entry);
                }
                Message::VisitEnded { visit, .. } => {
                    if let Some(visit) = self.visits.remove(&visit) {
                        rooms::write_down_exit(&self.desk, visit, Moment::now());
                    }
                }
                _ => {}
            }
        }
        self.handouts.write_rest(&self.desk);
        // The desk goes last, and only when everything it was given has been written down.
    }

    /// Waits for the next thing to do.
    fn next(&self, messages: &Receiver<Message>) -> Next {
        let turn = self.turns.front().map(|&(at, _)| at);
        let wakes_at = turn
            .into_iter()
            .chain(self.closes_at)
            .chain(self.openings.wakes_at())
            .chain(self.raffles.values().map(|raffle| raffle.drawn_at))
            .chain([self.cleans_at, self.rents_at, self.counts_time_at])
            .chain([self.lobby.wakes_at()])
            .chain(self.returning.wakes_at())
            .chain(self.ceremonies.wakes_at())
            .chain(self.effects_at)
            .chain(self.owning.wakes_at())
            .chain(self.clubs_at)
            .chain(self.livecam.wakes_at())
            .chain(self.events_at)
            .chain(self.day_ends_at)
            .chain(self.office.wakes_at(Moment::now()))
            .chain(self.duty.wakes_at(Moment::now()))
            .chain(self.watch.answers.front().map(|answer| answer.at))
            .chain(self.paydays.iter().map(|&(at, _)| at))
            .chain(self.counters.iter().filter_map(|counter| counter.lapses_at))
            .chain(self.replaced.iter().map(|&(until, _)| until))
            .min();
        let message = match wakes_at {
            None => messages.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(at) => match at.checked_duration_since(Instant::now()) {
                Some(left) => messages.recv_timeout(left),
                None => Err(RecvTimeoutError::Timeout),
            },
        };
        match message {
            Ok(Message::Close) | Err(RecvTimeoutError::Disconnected) => Next::Close,
            Ok(message) => Next::Message(message),
            Err(RecvTimeoutError::Timeout) if wakes_at == self.closes_at => {
                tracing::info!("the hotel closes, as was announced");
                Next::Close
            }
            Err(RecvTimeoutError::Timeout) => Next::Turn,
        }
    }

    fn handle(&mut self, message: Message, now: Moment) {
        match message {
            Message::About(what, message) => what.in_scope(|| self.handle(*message, now)),
            Message::Ordered(order, by) => {
                error_span!("rcon").in_scope(|| self.do_for_site(*order, by, now));
            }
            message => self.hear(message, now),
        }
    }

    fn hear(&mut self, message: Message, now: Moment) {
        match message {
            Message::Connection(event) => self.connection(event, now),
            Message::TicketChecked { offered, login } => self.ticket_checked(offered, login, now),
            Message::MachineChecked { id, ban } => self.machine_checked(id, ban, now),
            Message::LeadsOut { visit, to } => self.leads_out(visit, to, now),
            Message::TeleporterLeads { visit, to } => self.teleporter_leads(visit, to, now),
            Message::TeleportersLinked { visit, pair, left } => {
                self.teleporters_linked(visit, pair, left);
            }
            Message::RoomFound { id, lookup, found } => self.room_found(id, lookup, found, now),
            Message::RoomFurnished { room, interior } => self.room_furnished(room, interior, now),
            Message::BelongingsRead { id, belongings } => self.belongings_read(id, belongings),
            Message::WishGranted(by, granted) => self.wish_granted(by, granted),
            Message::NetworksRead { user, networks } => self.networks_read(user, networks),
            Message::LoanFound { room, asked, loan } => self.loan_found(room, &asked, loan, now),
            Message::FacesFound { room, asked, faces } => self.faces_found(room, &asked, faces),
            Message::NeighboursFound { room, neighbours } => {
                self.neighbours_found(room, neighbours, now);
            }
            Message::CallersFound { room, callers } => self.callers_found(room, callers),
            Message::PetsFound { id, pets } => self.pets_found(id, pets),
            Message::Browsed { id, results } => self.browsed(id, results, now),
            Message::SearchKept { id, search } => self.search_kept(id, search),
            Message::MeetingPlaceFound { id, is_told, room } => {
                self.meeting_place_found(id, is_told, room);
            }
            Message::RoomsCounted { id, count, most } => self.rooms_counted(id, count, most),
            Message::RoomFounded { id, founding } => self.room_founded(id, founding, now),
            Message::RoomDeleted { room, cleared } => self.room_deleted(room, *cleared, now),
            Message::RoomChanged {
                id,
                change,
                written,
            } => self.room_changed(id, change, written, now),
            Message::RollRead {
                id,
                room,
                roll,
                people,
            } => self.roll_read(id, room, roll, people),
            Message::Decreed { room, decree } => self.decreed(room, decree, now),
            Message::AskersFound { id, askers } => self.askers_found(id, askers),
            Message::ProspectFound { id, them } => self.prospect_found(id, them, now),
            Message::Befriended { user, accepted } => self.befriended(user, accepted),
            Message::PeopleFound { id, name, people } => self.people_found(id, name, people, now),
            Message::HeadingAdded { id, name, heading } => self.heading_added(id, &name, heading),
            Message::BroughtAlong { user, done } => self.brought_along(user, done),
            Message::Written {
                from,
                to,
                text,
                at,
                kept,
            } => self.written((from, to), text, at, kept),
            Message::Corresponded { user, answer } => self.corresponded(user, answer, now),
            Message::Money(news) => self.money_moved(news),
            Message::Achieved(news) => self.achievements_moved(*news, now),
            Message::Buying(news) => self.buying_moved(*news, now),
            Message::Renewed(renewal) => self.renewed(*renewal, now),
            Message::Broken(news) => self.cracking_moved(*news, now),
            Message::Unpacked(news) => self.parcel_opened(*news, now),
            Message::Endowed(endowing) => self.endowed(endowing, now),
            Message::Letting(news) => self.letting_moved(news, now),
            Message::Screening(news) => self.screening(news),
            Message::Unsaddled(news) => self.unsaddled(news, now),
            Message::DiscsFound {
                room,
                jukebox,
                discs,
            } => self.discs_found(room, jukebox, discs),
            Message::Mystery(news) => self.mystery_moved(news, now),
            Message::Papered(what, done) => self.papered(*what, done),
            Message::Redeemed(what, done) => self.clothing_redeemed(&what, done),
            Message::Gift(news) => self.gift_moved(*news, now),
            Message::Club(news) => self.club_moved(*news, now),
            Message::Member(news) => self.member_moved(news, now),
            Message::Guild(id, answer) => self.guild_moved(id, *answer, now),
            Message::Moderation(id, news) => self.moderation_moved(id, *news, now),
            Message::Housekeeping(rest) => self.go_on(rest, now),
            Message::Made { room, stock, made } => self.put_out(room, stock, made, now),
            Message::Bundle(news) => self.bundle_moved(*news, now),
            Message::Market(user, news) => self.market_moved(user, *news, now),
            Message::Camera(id, news) => self.camera_moved(id, *news, now),
            Message::Deal(news) => self.deal_moved(*news, now),
            Message::Voucher(news) => self.voucher_moved(news, now),
            Message::Badges(news) => self.badges_moved(news),
            Message::Handout(news) => self.prize_moved(*news, now),
            Message::Chest(news) => self.chest_moved(*news, now),
            Message::ShopBrowsed(id, browse) => self.browsed_shop(id, browse, now),
            Message::TraderFound(trader, them) => self.trader_found(&trader, them),
            Message::Traded { trade, verdict } => self.traded(&trade, verdict),
            Message::Entered { room, entry } => self.entered(room, entry, now),
            Message::VisitEnded { visit, why } => self.visit_ended(visit, why, now),
            Message::RoomGone { room, number } => self.room_gone((room, number), now),
            Message::Learnt(id, subject, lesson) => self.learnt(id, subject, lesson, now),
            // Taken before it gets here.
            Message::Asked(enquiry) => self.asked_at_reception(enquiry, now),
            // The first two are done by now.
            Message::About(..) | Message::Ordered(..) | Message::Settled | Message::Close => {}
        }
    }

    fn connection(&mut self, event: ConnectionEvent, now: Moment) {
        match event {
            ConnectionEvent::Opened {
                id,
                source,
                outbound,
            } => self.opened(id, source, outbound),
            ConnectionEvent::Packet {
                id,
                header,
                body,
                at,
            } => {
                self.waits.note(at.elapsed());
                if let Some(id) = self.returning.known_as(id)
                    && !self.has_viewer_ask(id, header, &body, now)
                {
                    self.packet(id, header, &body, now);
                }
            }
            ConnectionEvent::Latency { id, round_trip } => {
                let known_as = self.returning.known_as(id);
                if let Some(session) = known_as.and_then(|id| self.sessions.get_mut(&id)) {
                    session.latency = Some(Latency::after(session.latency, round_trip));
                    if let Some(guest) = session.guest() {
                        let heard = |ended: &mut Ending| ended.is_heard(now.instant, round_trip);
                        guest.trade_ended.take_if(heard);
                    }
                }
            }
            ConnectionEvent::Closed { id, reason } => {
                tracing::debug!(connection = id.get(), ?reason, "closed");
                if let Some(id) = self.returning.was_known_as(id) {
                    self.line_dropped(id, true, now);
                }
            }
        }
    }

    /// Whoever is on a connection, if somebody is.
    fn guest(&self, id: ConnectionId) -> Option<&Guest> {
        self.sessions.get(&id)?.who()
    }

    /// Whoever is on a connection, to change something about them.
    fn guest_mut(&mut self, id: ConnectionId) -> Option<&mut Guest> {
        self.sessions.get_mut(&id)?.guest()
    }

    fn opened(&mut self, id: ConnectionId, source: Source, outbound: Outbound) {
        let address = source.passed_on.unwrap_or_else(|| source.peer.ip());
        let visitor = Visitor::identify(source.passed_on, source.peer.ip(), source.is_proxy);

        let mut session = Session::new(visitor, address, outbound);
        session.is_counted = self.limits.try_open(visitor);
        if !session.is_counted {
            tracing::warn!(%address, "too many connections from one address");
            session.dismiss();
        }
        self.sessions.insert(id, session);
    }

    fn is_of_release(&mut self, id: ConnectionId, release: String) {
        if let Some(session) = self.sessions.get_mut(&id) {
            session.release = release;
        }
    }

    /// Somebody wants to be gone.
    fn say_goodbye(&mut self, id: ConnectionId, now: Moment) {
        self.check_out(id, now);
        if let Some(session) = self.sessions.get_mut(&id) {
            session.dismiss();
        }
    }

    /// What a client asks, if it may ask that again by now.
    fn asked(
        &mut self,
        id: ConnectionId,
        header: Header,
        body: &[u8],
        now: Moment,
    ) -> Option<Request> {
        self.report(id, header, body);
        let may_ask = self.sessions.get_mut(&id)?.may_ask(header, now.instant);
        may_ask.then(|| understand(id, header, body)).flatten()
    }

    fn packet(&mut self, id: ConnectionId, header: Header, body: &[u8], now: Moment) {
        let Some(request) = self.asked(id, header, body, now) else {
            return;
        };
        let user = self.guest(id).map(|guest| guest.account.id);
        let _about =
            error_span!("packet", header = header.get(), connection = id.get(), user).entered();
        self.do_as_asked(id, request, now);
    }

    fn do_as_asked(&mut self, id: ConnectionId, request: Request, now: Moment) {
        match request {
            Request::Release(release) => self.is_of_release(id, release),
            Request::Echo(number) => self.tell(id, packet::echo(number)),
            Request::Disconnect => self.say_goodbye(id, now),
            Request::Machine(machine) => self.machine(id, machine, now),
            Request::LogIn(ticket, token) => self.log_in(id, (&ticket, &token), now),
            Request::WhoAmI => self.introduce(id),
            Request::RoomData { room, entering } => self.describe_room(id, room, entering, now),
            Request::LoadRoom { room, password } => self.load_room(id, room, password, now),
            Request::EnterRoom => self.enter_room(id, now),
            Request::Walk(Some(to)) => self.act(id, |visit| Command::Walk(visit, to)),
            Request::Look(Some(at)) => self.act(id, |visit| Command::Look(visit, at)),
            Request::Inventory => self.list_furniture(id, now),
            Request::Place(item, at) => self.place(id, item, at),
            Request::Move(item, to, facing) => {
                self.act(id, |visit| Command::Move(visit, item, to, facing));
            }
            Request::MoveOnWall(item, Some(to)) => {
                self.act(id, |visit| Command::MoveOnWall(visit, item, to));
            }
            Request::PickUp(item, is_meant) => self.pick_up(id, item, is_meant),
            Request::PickUpMany(items) => self.act(id, |visit| Command::PickUpMany(visit, items)),
            Request::Use(item, at) => self.touch(id, item, at),
            Request::Achievements => self.list_achievements(id),
            Request::Did(names) => self.has_seen(id, &names),
            Request::Music(request) => self.with_music(id, request),
            Request::Effect(request) => self.with_effect(id, request, now),
            Request::Horse(horse, request) => self.with_horse(id, horse, request),
            Request::Screen(screen, request) => self.with_screen(id, screen, request),
            Request::Furniture(request) => self.with_furniture(id, request, now),
            Request::Click(item) => self.click_furniture(id, item),
            Request::Unwrap(item) => self.act(id, |visit| Command::Unwrap(visit, item)),
            // Nowhere there is.
            Request::Walk(None)
            | Request::Look(None)
            | Request::MoveOnWall(_, None)
            | Request::PlaceBot(_, None)
            | Request::MoveBot(_, None, _) => {}
            Request::Bots => self.list_bots(id, now),
            Request::PlaceBot(bot, Some(at)) => self.place_bot(id, bot, at),
            Request::MoveBot(bot, Some(to), facing) => {
                self.act(id, |visit| Command::MoveBot(visit, bot, to, facing));
            }
            Request::PickUpBot(bot) => self.pick_up_bot(id, bot),
            Request::BotSetting(bot, skill) => {
                self.act(id, |visit| Command::AskBot(visit, bot, skill));
            }
            Request::TeachBot(bot, skill, text) => self.teach_bot(id, bot, skill, &text),
            Request::Pet(request) => self.with_pets(id, request, now),
            Request::Say(said) => self.say(id, said, now),
            Request::Type(is_typing) => self.act(id, |visit| Command::Type(visit, is_typing)),
            Request::IgnoredUsers => self.list_ignored(id),
            Request::Ignore(user, is_in_room) => self.ignore(id, user, is_in_room),
            Request::StopIgnoring(user) => self.stop_ignoring(id, user),
            Request::ChooseBubble(bubble, size) => self.choose_bubble(id, bubble, size, now),
            Request::LeaveRoom => self.leave_room(id, now),
            Request::Estate(request) => self.see_to_rooms(id, request, now),
            Request::Door(request) => self.at_door(id, request, now),
            Request::Guild(request) => self.see_to_guilds(id, request, now),
            Request::Forum(request) => self.see_to_forums(id, request, now),
            Request::Talent(request) => self.see_to_talents(id, &request, now),
            Request::Promise(item, wish) => self.want_promise(id, item, wish),
            Request::Quest(request) => self.see_to_quests(id, &request, now),
            Request::Collectible(request) => self.see_to_collectibles(id, request, now),
            Request::Looks(request) => self.change_looks(id, request, now),
            Request::Naming(request) => self.name_anew(id, request, now),
            Request::Habbicon(request) => self.use_habbicons(id, request, now),
            Request::Mention(request) => self.look_up_mentions(id, request, now),
            Request::Front(request) => self.attend_front(id, request, now),
            Request::Window(request) => self.attend_window(id, request, now),
            Request::Newcomer(request) => self.help_newcomer(id, request, now),
            Request::Profile(request) => self.look_at(id, request),
            Request::Finery(request) => self.dress_name(id, request),
            Request::Insignia(request) => self.see_to_insignia(id, request),
            Request::Drawing(request) => self.draw(id, request, now),
            Request::Words(request) => self.filter_words(id, request, now),
            Request::Gesture(request) => self.gesture(id, request, now),
            Request::Event(request) => self.see_to_events(id, request, now),
            Request::Wheel(request) => self.use_wheel(id, request, now),
            Request::Poll(request) => self.use_polls(id, request),
            Request::Sound(request) => self.use_soundboard(id, request, now),
            Request::Market(request) => self.use_market(id, request, now),
            Request::Camera(request) => self.use_camera(id, request, now),
            Request::Track(request) => self.see_to_tracks(id, request, now),
            Request::Invitation(request) => self.see_to_invitations(id, request, now),
            Request::Moderation(request) => self.look_after(id, request, now),
            Request::Housekeeping(request) => self.keep_house(id, request, now),
            Request::Regime(request) => self.keep_order(id, request, now),
            Request::Wired(request) => self.see_to_wired(id, request, now),
            Request::Chest(request) => self.see_to_chests(id, request, now),
            Request::Friends(request) => self.befriend(id, request, now),
            Request::Letters(request) => self.correspond(id, request, now),
            Request::Club(request) => self.see_to_club(id, &request, now),
            Request::Shop(request) => self.serve_shop(id, request, now),
            Request::Trade(request) => self.see_to_trade(id, request, now),
            Request::Money(request) => self.see_to_money(id, request),
            Request::Navigator(request) => self.navigate(id, request, now),
        }
    }

    /// Reports a packet to whoever looks for a fault, if the settings say so.
    fn report(&self, id: ConnectionId, header: Header, body: &[u8]) {
        let shown = Spelled(shown(header, body));
        tracing::trace!(target: "packets", from = id.get(), header = header.get(), body = %shown, "came");
        let headers = &self.house.reports.headers;
        if headers.contains(&i32::from(header.get()))
            && let Some(guest) = self.guest(id)
        {
            let user = guest.account.name.as_str();
            tracing::info!(user, header = header.get(), body = %shown, "a player has sent this");
        }
    }

    fn attend_window(&mut self, id: ConnectionId, asked: Window, now: Moment) {
        match asked {
            Window::Calendar(request) => self.attend_calendar(id, request, now),
            Window::Earnings(request) => self.attend_earnings(id, request, now),
            Window::Cinema(request) => self.attend_cinema(id, &request),
            Window::Picnic(request) => self.play_picnic(id, &request, now),
            Window::Translation(request) => self.attend_translation(id, request),
            Window::Arcade(request) => self.attend_arcade(id, request),
            Window::Composer(request) => self.attend_composer(id, request, now),
            Window::Guide(request) => self.attend_guide(id, request, now),
            Window::Contest(question) => self.attend_contest(id, question, now),
            Window::Raid(request) => self.attend_raid(id, &request, now),
            Window::Lending(request) => self.attend_lending(id, request, now),
            Window::Studio(request) => self.attend_studio(id, *request),
            Window::Refit(request) => self.attend_refit(id, request, now),
            Window::Sundry(request) => self.attend_sundry(id, request, now),
        }
    }
}

fn open_shop(assortment: Assortment, catalogue: &Catalogue, house: &House) -> Shop {
    let shop = Shop::new(assortment, catalogue, &house.shop);
    tracing::info!(
        pages = shop.pages(),
        offers = shop.len(),
        "the shop is open"
    );
    shop
}

impl Message {
    /// This, as something that came of what is going on, if anybody is to hear of that.
    pub(crate) fn about(self, what: &Span) -> Self {
        if what.is_none() {
            self
        } else {
            Self::About(what.clone(), Box::new(self))
        }
    }

    /// The message itself.
    fn bare(self) -> Self {
        match self {
            Self::About(_, message) => message.bare(),
            message => message,
        }
    }
}

/// What is reported of a packet of a client: all of it, unless there is a ticket or a password in it.
const fn shown(header: Header, body: &[u8]) -> &[u8] {
    match header {
        LOG_IN | LOAD_ROOM | SET_ROOM => b"<a secret>",
        _ => body,
    }
}

/// What a client asks for, if it is anything the hotel knows.
fn understand(id: ConnectionId, header: Header, body: &[u8]) -> Option<Request> {
    match Request::read(header, body) {
        Ok(Some(request)) => Some(request),
        Ok(None) => {
            let shown = Spelled(body);
            tracing::trace!(target: "packets::unknown", from = id.get(), header = header.get(), body = %shown, "unknown");
            None
        }
        Err(error) => {
            tracing::debug!(connection = id.get(), header = header.get(), %error, "cut short");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{LOAD_ROOM, LOG_IN, SET_ROOM, shown};
    use octane_protocol::Header;

    #[test]
    fn a_ticket_or_a_password_is_not_reported() {
        for header in [LOG_IN, LOAD_ROOM, SET_ROOM] {
            assert_eq!(shown(header, b"sesame"), b"<a secret>");
        }
        assert_eq!(shown(Header::new(1314), b"hello"), b"hello");
    }
}
