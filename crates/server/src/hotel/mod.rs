//! The hotel itself: who is in it, and where.
//!
//! One thread owns all of it and takes one [`Message`] at a time: what a client did, what the
//! database answered, whose visit to a room is over. So nothing in here is locked, and nothing in
//! here may wait. What takes long is done elsewhere and comes back as a message: the database
//! belongs to the [`Desk`], and the rooms to the runtime's workers.
//!
//! Between asking and being answered, anything may have happened. Whoever asked may be gone, or have
//! gone somewhere else. An answer is therefore only taken by somebody still waiting for it.

mod belongings;
mod bots;
mod chat;
mod command;
mod commons;
mod entrance;
mod estate;
mod furniture;
mod ledger;
mod links;
mod navigator;
mod pets;
mod regime;
mod rooms;
mod settings;
mod wired;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use commons::Commons;
use links::Switchboard;
use polaris_game::furniture::wired::Neighbour;
use polaris_game::room::bot::Serve;
use polaris_game::{Census, Command, Departure, Entry, ItemId, Loan, Needs, Room, VisitId};
use polaris_net::{ConnectionEvent, ConnectionId, Outbound, Source};
use polaris_protocol::Header;
use polaris_runtime::{ShardConfig, ShardConfigError, ShardPool};
use polaris_session::{ConnectionLimits, Visitor};

use crate::account::{Ban, Ranks};
use crate::bot::Visitor as Caller;
use crate::chat::Editor;
use crate::command::Vocabulary;
use crate::furniture::Catalogue;
use crate::furniture::drawing::Studio;
use crate::house::House;
use crate::knowledge::{Knowledge, Lesson, Subject, Texts};
use crate::link::{Granted, Networks};
use crate::navigator::{Directory, Results, Saved};
use crate::pet::{Fauna, Whereabouts};
use crate::room::door::PasswordTries;
use crate::room::estate::Founding;
use crate::room::occupant::Occupant;
use crate::room::regime::Named;
use crate::session::{Guest, Latency, Request, Session, packet};
use crate::store::{Desk, Login, Store, StoreError};
pub use belongings::Belongings;
pub use estate::Cleared;
pub use regime::{Decree, Roll};
pub use rooms::{Finding, Found, Interior, Lookup};
use rooms::{OpenRoom, Visit};
pub use settings::Change;

/// How many threads ask the database. What waits there waits for the network, not for a processor.
const CLERKS: usize = 8;

/// Something the hotel has to know.
#[derive(Debug)]
pub enum Message {
    /// Something happened on a connection.
    Connection(ConnectionEvent),
    /// The ticket on a connection has been looked up.
    TicketChecked {
        /// Which connection.
        id: ConnectionId,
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
        belongings: Result<Belongings, StoreError>,
    },
    /// What somebody wanted with a Link has been seen to.
    WishGranted {
        /// Which connection.
        id: ConnectionId,
        /// Who wanted it.
        user: i32,
        /// The room they were in.
        room: i32,
        /// The Link.
        link: ItemId,
        /// What has become of it.
        granted: Result<Box<Granted>, StoreError>,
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
        /// What became of it.
        founding: Result<Founding, StoreError>,
        /// How many rooms they may have.
        most: i32,
    },
    /// A room has been deleted, if it could be, and what was in it is back with its owners.
    RoomDeleted {
        /// Which room it was.
        room: i32,
        /// What came of it.
        cleared: Result<Cleared, StoreError>,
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
    /// Something the hotel knows has been read again.
    Learnt {
        /// The connection of whoever asked for it.
        id: ConnectionId,
        /// What.
        subject: Subject,
        /// What it says now.
        lesson: Result<Lesson, StoreError>,
    },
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

/// The hotel. See the [module](self) for how it works.
#[derive(Debug)]
pub struct Hotel {
    house: House,
    catalogue: Arc<Catalogue>,
    editor: Editor,
    texts: Texts,
    /// By which words people type what.
    vocabulary: Vocabulary,
    ranks: Ranks,
    /// What barkeepers have.
    menu: Arc<[Serve]>,
    /// The animals there are.
    fauna: Fauna,
    /// How it sorts its rooms.
    directory: Arc<Directory>,
    /// How many people there are, and how many rooms are open; for its wired.
    census: Arc<Census>,
    desk: Desk,
    studio: Studio,
    /// Where messages to the hotel go; for the occupants of its rooms.
    inbox: Sender<Message>,
    limits: ConnectionLimits,
    sessions: HashMap<ConnectionId, Session>,
    /// Which connection a user is on. Nobody is in twice.
    connections: HashMap<i32, ConnectionId>,
    /// The same by their names, in small letters.
    names: HashMap<String, ConnectionId>,
    rooms: ShardPool<Room<Occupant>>,
    /// Whose visits there are, and to which room.
    visits: HashMap<VisitId, Visit>,
    /// The rooms that are open. One without any visits is forgotten, and opened again from the
    /// database for the next to come in.
    open: HashMap<i32, OpenRoom>,
    /// The rooms whose furniture is being looked up, and who waits to be let in.
    openings: HashMap<i32, Vec<ConnectionId>>,
    /// The rooms that are being deleted or have been. Nobody gets into one, whatever was known of it
    /// before.
    deleted: HashSet<i32>,
    /// When rooms were last closed and opened again because somebody wanted that.
    reloads: HashMap<i32, Instant>,
    tries: PasswordTries,
    switchboard: Switchboard,
    /// What rooms let each other go by.
    commons: Commons,
    next_visit: u64,
    next_lookup: u64,
    opened_at: Instant,
    /// When it closes by itself, if somebody has said that it is to.
    closes_at: Option<Instant>,
}

impl Hotel {
    /// Opens a hotel that knows this much and takes in what is sent to `inbox`.
    ///
    /// # Errors
    ///
    /// [`OpenError`] when its threads cannot be started.
    pub fn open(
        house: House,
        knowledge: Knowledge,
        store: &Arc<dyn Store>,
        inbox: Sender<Message>,
    ) -> Result<Self, OpenError> {
        Ok(Self {
            limits: ConnectionLimits::new(house.limits),
            desk: Desk::open(CLERKS, store, inbox.clone())?,
            studio: Studio::open(house.drawings.clone())?,
            rooms: ShardPool::spawn(ShardConfig::default())?,
            editor: Editor::new(&house.chat, knowledge.words, knowledge.bubbles),
            vocabulary: Vocabulary::new(&knowledge.texts),
            texts: knowledge.texts,
            ranks: knowledge.ranks,
            menu: knowledge.menu,
            fauna: knowledge.fauna,
            directory: Arc::new(
                knowledge
                    .directory
                    .with_picks_under(house.navigator.staff_picks),
            ),
            census: Arc::default(),
            catalogue: Arc::new(knowledge.catalogue),
            house,
            inbox,
            sessions: HashMap::new(),
            connections: HashMap::new(),
            names: HashMap::new(),
            visits: HashMap::new(),
            open: HashMap::new(),
            openings: HashMap::new(),
            deleted: HashSet::new(),
            reloads: HashMap::new(),
            tries: PasswordTries::default(),
            switchboard: Switchboard::default(),
            commons: Commons::default(),
            next_visit: 0,
            next_lookup: 0,
            opened_at: Instant::now(),
            closes_at: None,
        })
    }

    /// Runs the hotel until it is told to close or the time for it has come, and closes it: everybody is written down as gone,
    /// the rooms stop, and the clients are left to try again.
    pub fn run(mut self, messages: &Receiver<Message>) {
        while let Some(message) = self.next(messages) {
            self.handle(message, Moment::now());
        }

        let ids: Vec<ConnectionId> = self.connections.values().copied().collect();
        for id in ids {
            self.check_out(id, Moment::now());
        }
        self.sessions.clear();
        // The rooms hold on to their clients as well.
        let panicked = self.rooms.shutdown();
        if panicked > 0 {
            tracing::error!(panicked, "some rooms' workers had panicked");
        }
        // What was done in them up to the end counts.
        for message in messages.try_iter() {
            match message {
                Message::Entered { room, entry } => ledger::write_down(&self.desk, room, &entry),
                Message::VisitEnded { visit, .. } => {
                    if let Some(visit) = self.visits.remove(&visit) {
                        rooms::write_down_exit(&self.desk, visit, Moment::now());
                    }
                }
                _ => {}
            }
        }
        // The desk goes last, and only when everything it was given has been written down.
    }

    /// The next message to handle, or `None` when the hotel is to close.
    fn next(&self, messages: &Receiver<Message>) -> Option<Message> {
        let message = match self.closes_at {
            None => messages.recv().ok(),
            Some(at) => {
                let left = at.checked_duration_since(Instant::now());
                match left.map(|left| messages.recv_timeout(left)) {
                    Some(Ok(message)) => Some(message),
                    None | Some(Err(RecvTimeoutError::Timeout)) => {
                        tracing::info!("the hotel closes, as was announced");
                        None
                    }
                    Some(Err(RecvTimeoutError::Disconnected)) => None,
                }
            }
        };
        message.filter(|message| !matches!(message, Message::Close))
    }

    fn handle(&mut self, message: Message, now: Moment) {
        match message {
            Message::Connection(event) => self.connection(event, now),
            Message::TicketChecked { id, login } => self.ticket_checked(id, login, now),
            Message::MachineChecked { id, ban } => self.machine_checked(id, ban, now),
            Message::RoomFound { id, lookup, found } => self.room_found(id, lookup, found, now),
            Message::RoomFurnished { room, interior } => self.room_furnished(room, interior, now),
            Message::BelongingsRead { id, belongings } => self.belongings_read(id, belongings),
            Message::WishGranted {
                id,
                user,
                room,
                link,
                granted,
            } => self.wish_granted(id, user, (room, link), granted),
            Message::NetworksRead { user, networks } => self.networks_read(user, networks),
            Message::LoanFound { room, asked, loan } => self.loan_found(room, &asked, loan, now),
            Message::NeighboursFound { room, neighbours } => {
                self.neighbours_found(room, neighbours, now);
            }
            Message::CallersFound { room, callers } => self.callers_found(room, callers),
            Message::PetsFound { id, pets } => self.pets_found(id, pets),
            Message::Browsed { id, results } => self.browsed(id, results, now),
            Message::SearchKept { id, search } => self.search_kept(id, search),
            Message::MeetingPlaceFound { id, room } => self.meeting_place_found(id, room),
            Message::RoomsCounted { id, count, most } => self.rooms_counted(id, count, most),
            Message::RoomFounded { id, founding, most } => self.room_founded(id, founding, most),
            Message::RoomDeleted { room, cleared } => self.room_deleted(room, cleared),
            Message::RoomChanged {
                id,
                change,
                written,
            } => self.room_changed(id, change, written),
            Message::RollRead {
                id,
                room,
                roll,
                people,
            } => self.roll_read(id, room, roll, people),
            Message::Decreed { room, decree } => self.decreed(room, decree, now),
            Message::Entered { room, entry } => self.entered(room, entry, now),
            Message::VisitEnded { visit, why } => self.visit_ended(visit, why, now),
            Message::Learnt {
                id,
                subject,
                lesson,
            } => self.learnt(id, subject, lesson, now),
            // Taken before it gets here.
            Message::Close => {}
        }
    }

    fn connection(&mut self, event: ConnectionEvent, now: Moment) {
        match event {
            ConnectionEvent::Opened {
                id,
                source,
                outbound,
            } => self.opened(id, source, outbound),
            ConnectionEvent::Packet { id, header, body } => self.packet(id, header, &body, now),
            ConnectionEvent::Latency { id, round_trip } => {
                if let Some(session) = self.sessions.get_mut(&id) {
                    session.latency = Some(Latency::after(session.latency, round_trip));
                }
            }
            ConnectionEvent::Closed { id, reason } => {
                tracing::debug!(connection = id.get(), ?reason, "closed");
                self.check_out(id, now);
                if let Some(session) = self.sessions.remove(&id)
                    && session.is_counted
                {
                    self.limits.close(session.visitor);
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

    fn packet(&mut self, id: ConnectionId, header: Header, body: &[u8], now: Moment) {
        let may_ask = self
            .sessions
            .get_mut(&id)
            .is_some_and(|session| session.may_ask(header, now.instant));
        if !may_ask {
            return;
        }
        let request = match Request::read(header, body) {
            Ok(Some(request)) => request,
            Ok(None) => {
                tracing::trace!(connection = id.get(), header = header.get(), "unknown");
                return;
            }
            Err(error) => {
                tracing::debug!(connection = id.get(), header = header.get(), %error, "cut short");
                return;
            }
        };

        match request {
            Request::Release(release) => {
                if let Some(session) = self.sessions.get_mut(&id) {
                    session.release = release;
                }
            }
            Request::Echo(number) => {
                if let Some(session) = self.sessions.get(&id) {
                    session.send(packet::echo(number));
                }
            }
            Request::Disconnect => {
                self.check_out(id, now);
                if let Some(session) = self.sessions.get_mut(&id) {
                    session.dismiss();
                }
            }
            Request::Machine(machine) => self.machine(id, machine, now),
            Request::LogIn(ticket) => self.log_in(id, &ticket, now),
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
            Request::PickUp(item) => self.act(id, |visit| Command::PickUp(visit, item)),
            Request::Use(item) => self.act(id, |visit| Command::Use(visit, item)),
            Request::Click(item) => self.act(id, |visit| Command::Click(visit, item)),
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
            Request::Pets => self.list_pets(id, now),
            Request::PlacePet(pet, at) => self.place_pet(id, pet, at),
            Request::MovePet(pet, to, facing) => {
                self.act(id, |visit| Command::MovePet(visit, pet, to, facing));
            }
            Request::PickUpPet(pet) => self.pick_up_pet(id, pet),
            Request::ScratchPet(pet) => self.scratch_pet(id, pet, now),
            Request::GivePet(pet) => self.act(id, |visit| Command::GivePet(visit, pet)),
            Request::InspectPet(pet) => {
                self.act(id, |visit| Command::InspectPet(visit, pet, now.seconds()));
            }
            Request::AskPet(pet) => self.act(id, |visit| Command::AskPet(visit, pet)),
            Request::NameTricks(words) => self.name_tricks(id, words),
            Request::RenamePet(pet, name) => self.rename_pet(id, pet, &name),
            Request::LetPetGo(pet) => self.let_pet_go(id, pet),
            Request::FindPets => self.find_pets(id),
            Request::Say(said) => self.say(id, said, now),
            Request::Type(is_typing) => self.act(id, |visit| Command::Type(visit, is_typing)),
            Request::IgnoredUsers => self.list_ignored(id),
            Request::Ignore(user) => self.ignore(id, user),
            Request::StopIgnoring(user) => self.stop_ignoring(id, user),
            Request::ChooseBubble(bubble, size) => self.choose_bubble(id, bubble, size, now),
            Request::LeaveRoom => self.leave_room(id),
            Request::Estate(request) => self.see_to_rooms(id, request, now),
            Request::Regime(request) => self.keep_order(id, request, now),
            Request::Wired(request) => self.see_to_wired(id, request, now),
            Request::Navigator(request) => self.navigate(id, request, now),
        }
    }
}
