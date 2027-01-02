//! Going to rooms and being in them.
//!
//! It takes three steps, because the client puts the room up between the last two. It asks for the
//! room ([`Hotel::load_room`]), the room is looked up and the door decides ([`Hotel::room_found`]),
//! and once it has walls to show somebody in, it asks to enter ([`Hotel::enter_room`]). Whoever is
//! the first in has to wait until its furniture has been looked up ([`Hotel::room_furnished`]).

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use octane_game::furniture::chest::Refusal as ChestRefusal;
use octane_game::furniture::wired::Setup;
use octane_game::furniture::{Lights, Owner};
use octane_game::room::bot::{BotRules, Lodger};
use octane_game::room::packet::hotel_view;
use octane_game::room::pet::{Lodging, PetRules};
use octane_game::{
    Arrangement, Arrival, ChatRules, Command, Departure, Entrance, Fitted, Gear, ItemId, Jukebox,
    Layout, Loan, Needs, Pace, Plant, Rights, RollerRules, Room, Rules, Settings, Step, VisitId,
    WiredRules,
};
use octane_net::{ConnectionId, Outbound};
use octane_protocol::{Packet, WriteError};
use octane_runtime::RoomId;

use super::entrance::key;
use super::furniture::may_build_high;
use super::ledger::{Books, MOVABLES};
use super::music::{discs, jukebox_in};
use super::progress::headway;
use super::regime::{Amendment, Roll};
use super::{Hotel, Message, Moment};
use crate::account::Account;
use crate::chat::{self, packet as chat_packet};
use crate::cinema::Cinema;
use crate::command::packet::forward;
use crate::commons;
use crate::date;
use crate::effect::packet::follow;
use crate::house::House;
use crate::knowledge::Texts;
use crate::link::{self, Networks};
use crate::looks::Fitting;
use crate::newcomer::pointer;
use crate::picnic::Show;
use crate::raid::Guard;
use crate::raid::packet::may_protect;
use crate::room::door::{self, Turned};
use crate::room::occupant::Occupant;
use crate::room::packet::{self, Occasion, Refusal};
use crate::room::regime::{self, Named};
use crate::room::settings::SettingsForm;
use crate::room::{RoomRecord, Standing};
use crate::session::{Guest, Invitation, Place, Session, Spell, Stage, Stay};
use crate::soundboard::Soundboard;
use crate::store::{Desk, StoreError};
use crate::wired::{self, Remembered, RememberedTable};

/// Whoever holds this owns every room.
const OWNS_ANY_ROOM: &str = "acc_anyroomowner";

/// Asking for the same room again this soon is the client stuttering.
const STUTTER: Duration = Duration::from_secs(1);

/// How long the door of a room lets somebody in who was told to come. Their client asks at once.
pub(super) const INVITED_FOR: Duration = Duration::from_secs(30);

/// What a room is looked up for.
#[derive(Debug)]
pub enum Lookup {
    /// To go there.
    Visit {
        /// Which lookup, so that somebody who has asked for another room since does not end up here.
        number: u64,
        /// What was typed at the door.
        password: String,
    },
    /// To tell a client about it.
    Describe {
        /// Whether the client is going there.
        entering: bool,
    },
    /// To delete it.
    Delete,
    /// To list it like this.
    Classify {
        /// Under which category.
        category: i32,
        /// Who may trade in it.
        trade_mode: i32,
    },
    /// To show how it is set.
    Settings,
    /// To set it like this.
    Set(Box<SettingsForm>),
    /// To make it one of somebody's favourites, or no longer.
    Favourite,
    /// To change what an event in it is called and what is said of that.
    ChangeEvent(String, String),
    /// To show what nobody says in it.
    BannedWords,
    /// To have nobody say this word in it, or let people.
    BanWord(String, bool),
    /// To have it be one of those that staff pick, or no longer.
    Pick,
    /// To show who has rights in it, or is banned from it.
    Roll(Roll),
}

/// A room that has been looked up.
#[derive(Debug)]
pub struct Finding {
    /// The room.
    pub room: RoomRecord,
    /// What the one who asked is to it.
    pub standing: Standing,
    /// Who has rights in it, for an owner who is going there.
    pub right_holders: Option<Vec<Named>>,
    /// How it is protected and when it was last raided, for somebody who is going there.
    pub guard: Option<(Guard, i32)>,
}

/// What came of looking a room up. `None` is none.
pub type Found = Result<Option<Box<Finding>>, StoreError>;

/// What a room is opened with, besides what is known of it at its door.
#[derive(Debug)]
pub struct Interior {
    /// The furniture in it.
    pub arrangement: Arrangement,
    /// What its wired boxes are set to.
    pub setups: HashMap<ItemId, Setup>,
    /// The variables that whoever and whatever has them has for good.
    pub variables: Vec<Remembered>,
    /// The same of variables that are tables.
    pub tables: Vec<RememberedTable>,
    /// The bots in it.
    pub bots: Vec<Lodger>,
    /// The pets in it.
    pub pets: Vec<Lodging>,
    /// How far the plants in it are.
    pub plants: HashMap<ItemId, Plant>,
    /// The jukebox in it, if there is one.
    pub jukebox: Option<Jukebox>,
    /// How it is lit.
    pub lights: Lights,
    /// The words it does not allow.
    pub banned_words: Vec<String>,
    /// The networks and Links of everybody a Link of whom is in it.
    pub networks: Vec<(i32, Networks)>,
    /// What it goes by that other rooms have.
    pub needs: Needs,
    /// What that is.
    pub loan: Loan,
}

/// Who waits for rooms to open.
#[derive(Debug, Default)]
pub(super) struct Openings {
    /// Who is to be let in, by the room.
    people: HashMap<i32, Vec<ConnectionId>>,
    /// What programs want there, and what is known of the room.
    calls: HashMap<i32, (Box<RoomRecord>, Vec<Command<Occupant>>)>,
    /// How many times any room has been opened.
    count: u64,
    /// When it is looked whether somebody has come into which room, by the number it was opened under. Soonest first.
    looks: VecDeque<(Instant, i32, u64)>,
}

impl Openings {
    /// When there is something to look at next.
    pub(super) fn wakes_at(&self) -> Option<Instant> {
        self.looks.front().map(|&(at, ..)| at)
    }
}

/// Somebody's visit to a room, for as long as it lasts.
#[derive(Debug, Clone, Copy)]
pub(super) struct Visit {
    /// The connection they are on.
    pub(super) id: ConnectionId,
    /// Who they are.
    pub(super) user: i32,
    /// Which room.
    pub(super) room: i32,
    /// When they came, in seconds since 1970.
    since: i64,
    /// Whether they are in a team of a game there.
    pub(super) plays: bool,
    /// Whether they may say nothing there now, as wired shows their view around.
    pub(super) is_gagged: bool,
    /// How many pets and bots they have asked for there that the room has not seen to yet.
    pub(super) fetching: Fetching,
}

/// Pets and bots that somebody wants to take out of a room, from when they ask until the room has seen to it. Until then
/// they count as if they had them already, or they could ask for more at once than they may keep.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Fetching {
    pub(super) pets: usize,
    pub(super) bots: usize,
}

/// A room people are in, as far as the hotel has to know of it.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a thing of its own that somebody turns on or off"
)]
pub(super) struct OpenRoom {
    /// Which opening of any room this was, so that it is not taken for one that was open before.
    number: u64,
    /// How many visits it has.
    pub(super) crowd: i32,
    /// Who has rung its bell and is not answered yet.
    pub(super) ringers: Vec<i32>,
    /// How it is set, and how many have liked it.
    pub(super) record: RoomRecord,
    /// Whether people walk diagonally.
    pub(super) allows_diagonals: bool,
    /// Whether its bots and pets may walk.
    pub(super) lets_bots_walk: bool,
    /// Whether only those with rights may say something.
    pub(super) is_muted: bool,
    /// What nobody says in it.
    pub(super) banned_words: Vec<String>,
    /// Whether nobody may take photos in it for now.
    pub(super) forbids_photos: bool,
    /// The colour behind it on photos.
    pub(super) background: [u8; 3],
    /// Who may show people out for now, whatever the room says.
    pub(super) kicks_by: Option<i32>,
    /// Until when who may say nothing in it, in seconds since 1970.
    pub(super) mutes: HashMap<i32, i64>,
    /// What has become of people since it opened.
    pub(super) amendments: HashMap<i32, Amendment>,
    /// The video that is on, and who is watching.
    pub(super) cinema: Cinema,
    /// The picnic show that somebody has had played last.
    pub(super) picnic: Option<Show>,
    /// Which place among what is on loan in it the next thing has.
    pub(super) next_loan: u16,
    /// How it is being closed, if it is. Nobody gets in any more.
    pub(super) closing: Option<Closing>,
}

/// How a room is being closed.
#[derive(Debug)]
pub(super) enum Closing {
    /// Its people stay out.
    ForGood,
    /// They are asked back once all of them are out: these are so far.
    ToOpenAgain(Vec<ConnectionId>),
}

impl Hotel {
    /// A client wants to hear about a room.
    pub(super) fn describe_room(
        &mut self,
        id: ConnectionId,
        room: i32,
        entering: bool,
        now: Moment,
    ) {
        self.look_up(id, room, Lookup::Describe { entering }, now);
    }

    /// A client wants to go to a room. Wherever they were, they are not there any more.
    pub(super) fn load_room(&mut self, id: ConnectionId, room: i32, password: String, now: Moment) {
        let Some(guest) = self.sessions.get_mut(&id).and_then(Session::guest) else {
            return;
        };
        let stutters = guest.last_asked.is_some_and(|(last, at)| {
            last == room && now.instant.saturating_duration_since(at) < STUTTER
        });
        if stutters {
            return;
        }
        guest.last_asked = Some((room, now.instant));

        // Whoever asks for the room they are in comes back to where they are.
        if let Some((_, visit)) = self.whereabouts(id).filter(|(inside, _)| *inside == room) {
            self.tell_room(room, Command::KeepPlace(visit));
        }
        self.step_out(id);
        self.next_lookup = self.next_lookup.wrapping_add(1);
        let number = self.next_lookup;
        if let Some(guest) = self.sessions.get_mut(&id).and_then(Session::guest) {
            guest.place = Place::OnTheWay { lookup: number };
        }
        self.look_up(id, room, Lookup::Visit { number, password }, now);
    }

    pub(super) fn look_up(&mut self, id: ConnectionId, room: i32, lookup: Lookup, now: Moment) {
        let Some(guest) = self.sessions.get_mut(&id).and_then(Session::guest) else {
            return;
        };
        let user = guest.account.id;
        let is_visit = matches!(lookup, Lookup::Visit { .. });
        let owns_any = guest.account.rank.holds(OWNS_ANY_ROOM);
        let looks_out = is_visit && self.house.raids.is_on;
        self.desk.ask(
            key(user),
            move |store| {
                let Some((record, standing)) = store.room(room, user, now.seconds())? else {
                    return Ok(None);
                };
                let is_owners_visit = is_visit && (standing.is_owner || owns_any);
                Ok(Some(Box::new(Finding {
                    room: record,
                    standing,
                    right_holders: is_owners_visit
                        .then(|| store.right_holders(room))
                        .transpose()?,
                    guard: looks_out.then(|| store.guard_of(room)).transpose()?,
                })))
            },
            move |found| Message::RoomFound { id, lookup, found },
        );
    }

    /// A room has been looked up.
    pub(super) fn room_found(
        &mut self,
        id: ConnectionId,
        lookup: Lookup,
        found: Found,
        now: Moment,
    ) {
        let found = found.unwrap_or_else(|error| {
            tracing::error!(%error, "a room could not be looked up");
            None
        });
        // It may have been deleted since, or somebody may have liked it.
        let mut found = found.filter(|found| !self.deleted.contains(&found.room.id));
        if let Some(found) = &mut found
            && let Some(open) = self.open.get(&found.room.id)
            && let Some(guest) = self.guest(id)
        {
            found.room.score = open.record.score;
            found.room.event.clone_from(&open.record.event);
            found.room.wired = open.record.wired;
            found.room.timezone.clone_from(&open.record.timezone);
            open.amend(guest.account.id, &mut found.standing, now.seconds());
        }
        let lookup = match lookup {
            Lookup::Visit { number, password } => {
                self.at_the_door(id, number, &password, found, now);
                return;
            }
            lookup => lookup,
        };
        let Some(found) = found else {
            return;
        };
        let Finding { room, standing, .. } = *found;
        match lookup {
            Lookup::Describe { entering } => self.tell_of_room(id, &room, standing, entering, now),
            Lookup::Delete => self.delete_room(id, &room, standing, now),
            Lookup::Classify {
                category,
                trade_mode,
            } => self.classify_room(id, (&room, standing), category, trade_mode),
            Lookup::Settings => self.show_settings(id, &room, standing),
            Lookup::Set(form) => self.set_room(id, (&room, standing), &form, now),
            Lookup::ChangeEvent(title, text) => {
                self.change_event(id, (&room, standing), (&title, &text), now);
            }
            Lookup::BannedWords => self.list_banned_words(id, &room, standing),
            Lookup::BanWord(word, is_banned) => {
                self.ban_word(id, (&room, standing), (word, is_banned), now);
            }
            Lookup::Pick => self.room_picked(id, (room, standing), now),
            Lookup::Favourite => self.toggle_favourite(id, room.id),
            Lookup::Roll(roll) => self.show_roll(id, (&room, standing), roll, now),
            // Seen to above.
            Lookup::Visit { .. } => {}
        }
    }

    /// Tells somebody about the room they are in once more.
    pub(super) fn tell_of_own_room(&self, id: ConnectionId, now: Moment) {
        let Some(stay) = self.guest(id).and_then(|guest| guest.stay()) else {
            return;
        };
        if let Some(open) = self.open.get(&stay.room) {
            self.tell_of_room(id, &open.record, stay.standing, false, now);
        }
    }

    pub(super) fn tell_of_room(
        &self,
        id: ConnectionId,
        room: &RoomRecord,
        standing: Standing,
        entering: bool,
        now: Moment,
    ) {
        if let Some(session) = self.sessions.get(&id)
            && let Stage::In(guest) = &session.stage
        {
            session.send(packet::room_data(
                room,
                &Occasion {
                    entering,
                    asked: true,
                    people: self.crowd(room.id),
                    is_muted: self.open.get(&room.id).is_some_and(|open| open.is_muted),
                    kicks_by: self.open.get(&room.id).and_then(|open| open.kicks_by),
                    standing,
                    rights: standing.rights(room, &guest.account.rank),
                    timezone: &self.house.timezone,
                    now: now.millis,
                    max_furniture: self.house.furniture.total,
                },
            ));
        }
    }

    /// Somebody stands at the door of the room they asked for.
    fn at_the_door(
        &mut self,
        id: ConnectionId,
        number: u64,
        password: &str,
        found: Option<Box<Finding>>,
        now: Moment,
    ) {
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let Some(guest) = session.guest() else {
            return;
        };
        // They have asked for another room since, or gone back to the front.
        if !matches!(guest.place, Place::OnTheWay { lookup } if lookup == number) {
            return;
        }
        guest.place = Place::Front;
        let invitation = guest.invitation.take();
        let comes_by = guest.comes_by.take();
        let Some(found) = found else {
            session.send(hotel_view());
            return;
        };
        let Finding {
            room,
            standing,
            right_holders,
            guard,
        } = *found;
        let is_invited = invitation.is_some_and(|to| to.room == room.id && now.instant < to.until);

        let caller = door::Caller {
            rank: &guest.account.rank,
            standing,
        };
        let user = guest.account.id;
        let admitted = door::admit(&room, &caller, || {
            self.tries.check(user, &room, password, now.instant)
        });
        let squeezes_in = door::squeezes_in(&guest.account.rank, standing);
        if admitted.is_err() {
            // Only a client that has been let in stutters when it asks again at once.
            guest.last_asked = None;
        }
        // Whoever is asked to come gets past the door, but not past the owner.
        if let Err(turned @ (Turned::Banned | Turned::Blocked)) = admitted {
            turn_away(session, turned);
            return;
        }
        if !is_invited && self.is_kept_from_loans(id, &room) {
            self.tell(id, hotel_view());
            return;
        }
        self.wait_no_longer_elsewhere(id, room.id);
        if let Err(turned) = admitted
            && !is_invited
        {
            match (turned, self.sessions.get(&id)) {
                (Turned::HasToRing, _) => self.ring(id, room.id),
                (turned, Some(session)) => turn_away(session, turned),
                (_, None) => {}
            }
            return;
        }

        // Those inside hear once more that somebody they have let in does not ring any more.
        let is_by_bell = is_invited && invitation.is_some_and(|to| to.is_by_bell);
        if is_by_bell {
            self.leave_bell(id, room.id);
        }
        self.wait_no_longer(id, room.id, now);
        self.tell(id, packet::doorbell_done(room.id, ""));
        if !self.is_no_raider(id, (&room, standing), guard, now) {
            return;
        }
        if !self.finds_place(id, &room, squeezes_in, now) {
            // The emulator forgets for what they wait, so that they can only do so to the end.
            if is_by_bell && let Some(guest) = self.guest_mut(id) {
                guest.waits_at = None;
            }
            return;
        }

        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let Some(guest) = session.guest() else {
            return;
        };
        let rights = standing.rights(&room, &guest.account.rank);
        let may_build = may_build_high(&guest.account, rights);
        let shown = guest.account.shown_rights(rights);
        guest.comes_by = comes_by;
        guest.place = Place::AtDoor(Box::new((room.clone(), standing)));
        session.send(packet::opened());
        session.send(packet::model(&room));
        for paper in packet::papers(&room.papers) {
            session.send(paper);
        }
        if rights == Rights::Owner {
            session.send(packet::is_owner());
        }
        session.send(packet::rights(shown));
        session.send(packet::build_height(may_build, self.house.building));
        if let Some(people) = right_holders {
            session.send(regime::packet::right_holders(room.id, &people));
        }
        session.send(packet::score(&room, standing));
        session.send(crate::event::packet::whatever_is_on(&room, now.seconds()));
    }

    /// The client has the walls up. Somebody goes in, once the room is open.
    pub(super) fn enter_room(&mut self, id: ConnectionId, now: Moment) {
        self.look_up_decorated(now);
        let Some(guest) = self.sessions.get_mut(&id).and_then(Session::guest) else {
            return;
        };
        let at = match std::mem::replace(&mut guest.place, Place::Front) {
            Place::AtDoor(at) => at,
            elsewhere => {
                guest.place = elsewhere;
                return;
            }
        };
        let room = at.0.id;
        if self.deleted.contains(&room) {
            if let Some(session) = self.sessions.get(&id) {
                session.send(hotel_view());
            }
            return;
        }
        let open = self.open.get(&room);
        if open.is_some_and(|open| open.closing.is_none()) {
            self.go_in(id, *at, now);
            return;
        }

        // What is in a room that is closing is known once it has closed.
        let is_closing = open.is_some();
        guest.place = Place::AtOpening(at);
        let is_called = self.openings.calls.contains_key(&room);
        let waiting = self.openings.people.entry(room).or_default();
        waiting.push(id);
        let is_filmed = self.livecam.waits_for(room).is_some();
        if waiting.len() == 1 && !is_closing && !is_called && !is_filmed {
            self.look_inside(room, now);
        }
    }

    /// Opens a room that nobody is in, for whoever watches from outside.
    pub(super) fn open_for_film(&mut self, room: i32, now: Moment) {
        // Somebody may be waiting for the same already.
        if !self.is_awaited(room) {
            self.look_inside(room, now);
        }
    }

    /// Whether somebody waits for a room to open, to go in or to do something there from outside.
    fn is_awaited(&self, room: i32) -> bool {
        self.openings.people.contains_key(&room) || self.openings.calls.contains_key(&room)
    }

    /// Opens a room for a program that wants something there, though nobody goes in. It [closes](Self::close_lonely) again.
    pub(super) fn open_for(&mut self, record: RoomRecord, call: Command<Occupant>, now: Moment) {
        let room = record.id;
        if self.deleted.contains(&room) {
            return;
        }
        let open = self.open.get(&room);
        if open.is_some_and(|open| open.closing.is_none()) {
            return self.tell_room(room, call);
        }
        let is_closing = open.is_some();
        let is_awaited = self.is_awaited(room) || self.livecam.waits_for(room).is_some();
        let calling = self.openings.calls.entry(room);
        let (_, calls) = calling.or_insert_with(|| (Box::new(record), Vec::new()));
        calls.push(call);
        if !is_closing && !is_awaited {
            self.look_inside(room, now);
        }
    }

    /// Has it looked up what is in a room that is to open. There may still be one that everybody has left a moment ago,
    /// and what happened in that from now on would be lost.
    fn look_inside(&mut self, room: i32, now: Moment) {
        self.stop_room(room);
        self.commons.expect(room);
        let (catalogue, fauna) = (Arc::clone(&self.catalogue), self.fauna.clone());
        let songs = Arc::clone(&self.songs);
        let limits = self.house.wired.limits;
        self.desk.ask(
            MOVABLES,
            move |store| {
                store.end_loose_loans(room)?;
                let stored = store.furniture_in(room)?;
                let texts = wired::texts(&stored);
                let arrangement = catalogue.arrange(stored, now.seconds());
                let jukebox = jukebox_in(store, room, &arrangement, |stored| {
                    discs(stored, &catalogue, &songs, now)
                })?;
                let owners = link::owners(&arrangement);
                let networks = owners.into_iter();
                let networks = networks.map(|user| Ok((user, store.networks_of(user)?)));
                // What was set where boxes could give more gives no more here either.
                let setups = wired::setups(&texts, &arrangement).into_iter();
                let setups = setups.map(|(id, setup)| (id, setup.within(&limits)));
                let setups: HashMap<_, _> = setups.collect();
                let needs = Needs::of(room, setups.values());
                let variables = store.variables_in(room)?.into_iter();
                let variables = variables.map(|(keeper, id, held)| {
                    (keeper, id, wired::dated(keeper, held, now.seconds()))
                });
                Ok(Box::new(Interior {
                    networks: networks.collect::<Result<_, StoreError>>()?,
                    loan: commons::loan(store, &catalogue, &needs, now.seconds())?,
                    needs,
                    setups,
                    variables: variables.collect(),
                    tables: store.tables_in(room, None)?,
                    arrangement,
                    jukebox,
                    plants: store.plants_in(room)?,
                    bots: store.bots_in(room)?,
                    pets: store.pets_in(room, &fauna)?,
                    lights: store.lights(room)?,
                    banned_words: store.banned_words(room)?,
                }))
            },
            move |interior| Message::RoomFurnished { room, interior },
        );
    }

    /// The furniture of a room has been looked up: it opens for whoever is still waiting.
    pub(super) fn room_furnished(
        &mut self,
        room: i32,
        interior: Result<Box<Interior>, StoreError>,
        now: Moment,
    ) {
        let mut is_open = false;
        let mut interior = interior
            .inspect_err(|error| tracing::error!(room, %error, "what is in it is not known"))
            .ok()
            .filter(|_| !self.deleted.contains(&room));
        if let Some(interior) = &interior {
            let furniture = interior.arrangement.floor_items();
            self.studio
                .show(furniture.map(|item| &item.item.definition));
        }
        if let Some(record) = self.livecam.waits_for(room).cloned()
            && let Some(interior) = interior.take()
        {
            is_open = self.open_room(&record, *interior, now);
        }
        for id in self.openings.people.remove(&room).unwrap_or_default() {
            let Some(session) = self.sessions.get_mut(&id) else {
                continue;
            };
            let Some(guest) = session.guest() else {
                continue;
            };
            // Others have gone somewhere else since, or have been let in: who came back is on the
            // list twice.
            let at = match std::mem::replace(&mut guest.place, Place::Front) {
                Place::AtOpening(at) if at.0.id == room => at,
                elsewhere => {
                    guest.place = elsewhere;
                    continue;
                }
            };
            if let Some(interior) = interior.take() {
                is_open = self.open_room(&at.0, *interior, now);
            }
            if is_open {
                self.go_in(id, *at, now);
            } else if let Some(session) = self.sessions.get(&id) {
                session.send(hotel_view());
            }
        }
        if let Some((record, calls)) = self.openings.calls.remove(&room) {
            if let Some(interior) = interior.take() {
                is_open = self.open_room(&record, *interior, now);
            }
            for call in calls.into_iter().filter(|_| is_open) {
                self.tell_room(room, call);
            }
        }
        if !is_open {
            self.commons.give_up(room);
        }
        self.has_opened_for_film(room, now);
    }

    /// Somebody goes into a room that is open.
    #[expect(
        clippy::too_many_lines,
        reason = "it is one check after the other, in the order that decides what somebody hears"
    )]
    fn go_in(
        &mut self,
        id: ConnectionId,
        (mut room, mut standing): (RoomRecord, Standing),
        now: Moment,
    ) {
        // Boxes may ask what they have.
        self.read_belongings_again(id, now);
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let Some(outbound) = session.outbound().cloned() else {
            return;
        };
        let (Some(guest), Some(open)) = (session.guest(), self.open.get_mut(&room.id)) else {
            return;
        };
        // Something may have become of them while their client put the room up.
        let expected = standing.rights(&room, &guest.account.rank);
        room.group.clone_from(&open.record.group);
        open.amend(guest.account.id, &mut standing, now.seconds());
        if door::is_barred(&guest.account.rank, standing) {
            turn_away(session, Turned::Banned);
            return;
        }
        // Everybody who came to the door while there was one place left is here by now.
        let squeezes_in = door::squeezes_in(&guest.account.rank, standing);
        if !self.finds_place(id, &room, squeezes_in, now) {
            return;
        }
        let Some(guest) = self.sessions.get_mut(&id).and_then(Session::guest) else {
            return;
        };
        let Some(open) = self.open.get_mut(&room.id) else {
            return;
        };
        let rights = standing.rights(&room, &guest.account.rank);
        if rights != expected {
            tell_rights(&outbound, &guest.account, rights, self.house.building);
        }
        self.next_visit = self.next_visit.wrapping_add(1);
        let visit = VisitId::new(self.next_visit);
        guest.place = Place::Inside(Stay {
            room: room.id,
            visit,
            standing,
            rights,
            may_like: standing.may_like(),
            protection: room.chat.protection,
            spell: Spell::default(),
            rides: false,
            walks_fast: false,
        });
        let (place, user, came_at) = (room.id, guest.account.id, now.seconds());
        guest.account.badge_rank = self.decorated.place(user);
        self.visits.insert(
            visit,
            Visit {
                id,
                user,
                room: room.id,
                since: came_at,
                plays: false,
                is_gagged: false,
                fetching: Fetching::default(),
            },
        );
        if self.house.habits.logs_visits {
            write_down_entry(&self.desk, place, user, came_at);
        }
        open.crowd = open.crowd.saturating_add(1);
        write_down_crowd(&self.desk, place, open.crowd);

        let is_new_to_them = guest.is_first_visit && room.owner_id != user;

        let by = guest.comes_by.take().filter(|(to, _)| *to == room.id);
        let sent = sent_to(guest, room.id, now);
        // What they have on by a command goes before what they have.
        let worn = guest.closet.worn().filter(|_| guest.effect == 0);
        let arrival = Arrival {
            visit,
            by: by.map(|(_, teleporter)| teleporter),
            profile: guest.account.profile(standing.group_role()),
            rights,
            presence: chat::presence(&guest.account, &self.house.chat),
            ears: chat::ears(&guest.account),
            words: guest.words.clone(),
            keys: guest.account.keys(standing.has_rights, now.seconds()),
            wired: self.house.wired.pass(&room, standing, &guest.account),
            understands: guest.understands,
            pocket: guest.pocket(&self.house, &self.handouts),
            headway: headway(&guest.account, now),
            effect: worn.map_or(guest.effect, |worn| worn.effect),
            effect_for: worn.map_or(0, |worn| worn.left(now.seconds())),
            muted_until: open.mutes.get(&user).copied().unwrap_or_default(),
            silenced_until: guest.account.chat.muted_until,
            pace: Pace::Walk,
            sent,
            welcome: welcome(&room, standing, &guest.account, &self.house, open, now),
            poll: super::polls::offer(&self.polls, open, &room, standing),
            afterword: afterword(
                &self.soundboard,
                &self.texts,
                &mut guest.account,
                (open, self.house.raids.is_on),
                rights,
                now,
            ),
            client: Occupant::new(visit, outbound, self.inbox.clone()),
        };
        self.tell_room(room.id, Command::Enter(Box::new(arrival)));
        self.tell_owner_of_visitors(room.id, now);
        self.tell_friends(id);
        self.write_tour_of(id);
        if is_new_to_them {
            self.achieve(user, "RoomEntry", Step::By(1));
        }
    }

    /// Opens a room with this in it.
    fn open_room(&mut self, room: &RoomRecord, mut interior: Interior, now: Moment) -> bool {
        let model = &room.model;
        let layout = Layout::parse(
            &model.squares,
            model.door_x,
            model.door_y,
            model.door_direction,
        );
        let layout = match layout {
            Ok(layout) => layout,
            Err(error) => {
                tracing::error!(room = room.id, %error, "the room's floor plan cannot be used");
                return false;
            }
        };
        interior.arrangement.allow_underpass(room.allows_underpass);
        let next_loan = interior.arrangement.loans();
        let banned_words = interior.banned_words.clone();
        self.openings.count = self.openings.count.wrapping_add(1);
        let number = self.openings.count;
        let running = Room::new(
            RoomId::new(room.id),
            layout,
            Settings {
                bots: self.bot_rules(),
                pets: self.pet_rules(room),
                wired: self.wired_rules(room),
                lights: interior.lights,
                seed: seed(room.id, now),
                ..settings(room, interior.banned_words, &self.house, self.gear())
            },
            interior.arrangement,
            Books::new((room.id, number), self.inbox.clone()),
        )
        .with_bots(interior.bots)
        .with_pets(interior.pets)
        .with_wired(interior.setups, Arc::clone(&self.census))
        .with_plants(&interior.plants)
        .with_music(interior.jukebox)
        .with_variables(interior.variables, now.millis)
        .with_tables(interior.tables)
        .with_loan(interior.loan)
        .with_stopwatch(gone_by);
        if let Err(error) = self.rooms.insert(running) {
            tracing::error!(room = room.id, %error, "it cannot be opened");
            return false;
        }
        self.open.insert(
            room.id,
            OpenRoom {
                number,
                crowd: 0,
                ringers: Vec::new(),
                record: room.clone(),
                allows_diagonals: room.allows_diagonals,
                lets_bots_walk: true,
                is_muted: false,
                banned_words,
                forbids_photos: false,
                background: [0; 3],
                kicks_by: None,
                mutes: HashMap::new(),
                amendments: HashMap::new(),
                cinema: Cinema::default(),
                picnic: None,
                next_loan,
                closing: None,
            },
        );
        if let Some(event) = &room.event {
            self.watch_event(event.until, now);
        }
        if let Some(at) = now.instant.checked_add(self.house.stays_open_for) {
            self.openings.looks.push_back((at, room.id, number));
        }
        if self.office.mutes.contains_key(&room.id) {
            self.quieten(room.id, true);
        }
        self.census.count_rooms(self.open.len());
        for (user, networks) in interior.networks {
            self.know_networks(user, networks);
        }
        self.connect_room(room.id);
        self.has_opened_knowing(room.id, &interior.needs);
        true
    }

    /// Closes a room with everybody in it, and opens it again for them if `to_open_again`. All that
    /// was not written down is read again then.
    pub(super) fn close_room(&mut self, room: i32, to_open_again: bool) {
        let Some(open) = self.open.get_mut(&room) else {
            return;
        };
        let is_closing = open.closing.is_some();
        open.closing = Some(if to_open_again {
            Closing::ToOpenAgain(Vec::new())
        } else {
            Closing::ForGood
        });
        if is_closing {
            return;
        }
        self.stop_room(room);
    }

    /// Has nothing more happen in a room, be it that there is one or not.
    pub(super) fn stop_room(&self, room: i32) {
        if let Err(error) = self.rooms.remove(RoomId::new(room)) {
            tracing::error!(room, %error, "it cannot be closed");
        }
    }

    /// Closes the rooms that nobody has come into since they were opened.
    ///
    /// They would close by themselves a moment later. But then whatever is sent there meanwhile would be lost, where it
    /// waits for the room to open again if the hotel knows that it is closing.
    pub(super) fn close_lonely(&mut self, now: Moment) {
        while let Some(&(at, room, number)) = self.openings.looks.front()
            && at <= now.instant
        {
            self.openings.looks.pop_front();
            if let Some(open) = self.open.get_mut(&room)
                && open.number == number
                && open.crowd <= 0
                && open.closing.is_none()
                && !self.stress.hold(room)
            {
                open.closing = Some(Closing::ForGood);
                self.tell_room(room, Command::CloseUp);
            }
        }
    }

    /// There is no more of a room, whatever has ended it. If there are people in it as far as the hotel knows, it
    /// [hears](Self::visit_ended) of each of them as well.
    pub(super) fn room_gone(&mut self, (room, number): (i32, u64), now: Moment) {
        let is_it = |open: &OpenRoom| open.number == number && open.crowd <= 0;
        if self.open.get(&room).is_some_and(is_it) {
            self.closed(room, now);
        }
    }

    /// Everybody is out of a room.
    fn closed(&mut self, room: i32, now: Moment) {
        let Some(open) = self.open.remove(&room) else {
            return;
        };
        self.livecam.has_closed(room);
        self.census.count_rooms(self.open.len());
        self.watch_no_longer(room, now);
        self.commons.empty(room, now);
        self.commons
            .forget_tables(|room| self.open.contains_key(&room));
        self.office.mutes.remove(&room);
        if self.deleted.contains(&room) {
            self.clear_away(room, now);
            self.openings.calls.remove(&room);
            for id in self.openings.people.remove(&room).unwrap_or_default() {
                self.turn_back(id, room);
            }
            self.has_opened_for_film(room, now);
            return;
        }
        // Whoever has come to the door while it was closing.
        let is_awaited = self.openings.people.get(&room).is_some_and(|ids| {
            ids.iter().any(|&id| {
                let guest = self.guest(id);
                guest.is_some_and(
                    |guest| matches!(&guest.place, Place::AtOpening(at) if at.0.id == room),
                )
            })
        });
        if is_awaited
            || self.openings.calls.contains_key(&room)
            || self.livecam.waits_for(room).is_some()
        {
            self.look_inside(room, now);
        } else {
            self.openings.people.remove(&room);
        }
        if let Some(Closing::ToOpenAgain(people)) = open.closing {
            // Whoever was there goes before those in line, who get what is left a while later.
            self.look_after_place(room, now);
            for id in people {
                // Unless they have gone somewhere else meanwhile.
                if self
                    .guest(id)
                    .is_some_and(|guest| matches!(guest.place, Place::Front))
                {
                    self.send_to(id, room, now);
                }
            }
        }
    }

    /// Whoever waits for a room to open does so in vain.
    fn turn_back(&mut self, id: ConnectionId, room: i32) {
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        if let Some(guest) = session.guest()
            && matches!(&guest.place, Place::AtOpening(at) if at.0.id == room)
        {
            guest.place = Place::Front;
            session.send(hotel_view());
        }
    }

    /// Whether a room is open, be it only for a program.
    pub(super) fn is_open(&self, room: i32) -> bool {
        self.open.contains_key(&room)
    }

    /// Whether a room is open and hears what it is told. One that is closing hears nothing any more.
    pub(super) fn hears(&self, room: i32) -> bool {
        let open = self.open.get(&room);
        open.is_some_and(|open| open.closing.is_none())
    }

    /// Whether a room is about to open or to close, so that nobody can say for sure what is in it.
    pub(super) fn is_between(&self, room: i32) -> bool {
        let closes = |open: &OpenRoom| open.closing.is_some();
        self.is_awaited(room) || self.open.get(&room).is_some_and(closes)
    }

    /// Notes what a room is listed under now and who may trade in it, for those in it and those at its door.
    pub(super) fn reclassify(&mut self, room: i32, category: i32, trade_mode: i32) {
        let open = self.open.get_mut(&room).map(|open| &mut open.record);
        let guests = self.sessions.values_mut().filter_map(Session::guest);
        let at_door = guests.filter_map(|guest| guest.place.record_mut());
        let records = open.into_iter().chain(at_door);
        for record in records.filter(|record| record.id == room) {
            (record.category, record.trade_mode) = (category, trade_mode);
        }
    }

    /// Notes how an open room is set now. Says whether it is one.
    pub(super) fn revise_open(&mut self, room: &RoomRecord) -> bool {
        let Some(open) = self.open.get_mut(&room.id) else {
            return false;
        };
        open.record.revise(room);
        open.closing.is_none()
    }

    /// Notes that one more likes an open room, and says how many do.
    pub(super) fn count_like(&mut self, room: i32) -> Option<i32> {
        let open = self.open.get_mut(&room)?;
        open.record.score = open.record.score.saturating_add(1);
        Some(open.record.score)
    }

    /// Has somebody's client go to a room, whose door lets them in.
    pub(super) fn send_to(&mut self, id: ConnectionId, room: i32, now: Moment) {
        self.step_out(id);
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let Some(guest) = session.guest() else {
            return;
        };
        guest.invitation = now
            .instant
            .checked_add(INVITED_FOR)
            .map(|until| Invitation {
                room,
                until,
                is_by_bell: false,
            });
        guest.last_asked = None;
        session.send(forward(room));
    }

    /// A client went back to the front of the hotel, and knows that it did.
    pub(super) fn leave_room(&mut self, id: ConnectionId, now: Moment) {
        self.step_out(id);
        self.give_up_waiting(id, now);
    }

    /// Wherever somebody was, they are at the front of the hotel now. Their client is not told.
    pub(super) fn step_out(&mut self, id: ConnectionId) {
        self.stop_trading(id);
        let inside = self.whereabouts(id);
        if let Some((room, _)) = inside {
            self.stop_watching(id, room);
        }
        if let Some(guest) = self.sessions.get_mut(&id).and_then(Session::guest) {
            guest.place = Place::Front;
            guest.comes_by = None;
            guest.bound_for = None;
            // They may be in the next room before this one has their kit back.
            if let Some(own) = guest.own_figure.take() {
                guest.account.figure = own;
            }
        }
        if let Some((room, visit)) = inside {
            self.tell_room(room, Command::Leave(visit));
            self.tell_friends(id);
        }
        // Triggers that hear of it find them gone.
        self.close_counter(id, ChestRefusal::CalledOff);
    }

    /// A visit is over, for whatever reason: every one that began ends here, once.
    pub(super) fn visit_ended(&mut self, visit: VisitId, why: Option<Departure>, now: Moment) {
        let Some(ended) = self.visits.remove(&visit) else {
            return;
        };
        write_down_exit(&self.desk, ended, now);
        let Visit { id, room, .. } = ended;
        if self.whereabouts(id).is_some_and(|(_, now)| now == visit) {
            self.stop_trading(id);
            self.stop_watching(id, room);
            self.close_counter(id, ChestRefusal::CalledOff);
        }
        let was_there = self.see_out(id, visit, why);
        if was_there {
            self.tell_friends(id);
        }
        let Some(open) = self.open.get_mut(&room) else {
            return;
        };
        if was_there && let Some(Closing::ToOpenAgain(people)) = &mut open.closing {
            people.push(id);
        }
        open.crowd = open.crowd.saturating_sub(1);
        write_down_crowd(&self.desk, room, open.crowd);
        let is_empty = open.crowd <= 0;
        self.tell_owner_of_visitors(room, now);
        self.watch_bell(room);
        self.take_turn(room, now);
        if is_empty {
            self.closed(room, now);
        }
    }

    /// Whoever is on a connection is out of a room. Says whether they were still there as far as the
    /// hotel knew, and had not left of their own accord.
    fn see_out(&mut self, id: ConnectionId, visit: VisitId, why: Option<Departure>) -> bool {
        let Some(session) = self.sessions.get_mut(&id) else {
            return false;
        };
        let Some(guest) = session.guest() else {
            return false;
        };
        guest.furniture.keep_all(visit);
        guest.bots.keep_all(visit);
        guest.pets.keep_all(visit);
        // Otherwise they may be somewhere else by now.
        if guest.stay().is_none_or(|stay| stay.visit != visit) {
            return false;
        }
        guest.place = Place::Front;
        // They may come straight back.
        guest.last_asked = None;
        if !why.is_some_and(Departure::shows_hotel_view) {
            session.send(hotel_view());
        }
        true
    }

    /// The room somebody is in, and as what it knows them.
    pub(super) fn whereabouts(&self, id: ConnectionId) -> Option<(i32, VisitId)> {
        let stay = self.guest(id)?.stay()?;
        Some((stay.room, stay.visit))
    }

    /// The rooms with people in them, and how many there are in each.
    pub(super) fn crowds(&self) -> impl Iterator<Item = (i32, &OpenRoom, i32)> {
        let rooms = self.open.iter();
        rooms.filter_map(|(&id, room)| (room.crowd > 0).then_some((id, room, room.crowd)))
    }

    pub(super) fn crowd(&self, room: i32) -> i32 {
        self.open.get(&room).map_or(0, |open| open.crowd)
    }

    pub(super) fn tell_room(&self, room: i32, command: Command<Occupant>) {
        if self.is_over {
            return;
        }
        // Somebody on their way in is dropped with the command, which ends their visit.
        if let Err(error) = self.rooms.send(RoomId::new(room), command) {
            tracing::error!(%error, "a room cannot be reached");
        }
    }
}

/// Tells somebody that they do not get in, as far as they are told.
fn turn_away(session: &Session, why: Turned) {
    let refused = |why| session.send(packet::refused(why));
    match why {
        Turned::Banned => refused(Refusal::Banned),
        Turned::Blocked => refused(Refusal::Blocked),
        // Whoever has to ring is not turned away.
        Turned::HasToRing | Turned::Hidden => {}
        Turned::WrongPassword => session.send(packet::wrong_password()),
        Turned::NoFriend => refused(Refusal::FriendsOnly),
    }
    session.send(hotel_view());
}

/// How somebody comes into a room if a box has sent them there a moment ago.
fn sent_to(guest: &mut Guest, room: i32, now: Moment) -> Option<Entrance> {
    let expected = guest.expected.take();
    let sent = expected.filter(|sent| sent.room == room && now.instant <= sent.until);
    sent.map(|sent| sent.by)
}

/// Has the database take down that somebody is out of a room.
pub(super) fn write_down_exit(desk: &Desk, visit: Visit, now: Moment) {
    desk.note(key(visit.room), "who left a room", move |store| {
        store.left(visit.room, visit.user, visit.since, now.seconds())
    });
}

/// Has the database take down who has come to which room.
fn write_down_entry(desk: &Desk, room: i32, user: i32, at: i64) {
    desk.note(key(room), "who came to a room", move |store| {
        store.entered(room, user, at)
    });
}

/// How long it has been since this was asked first.
fn gone_by() -> Duration {
    static BEGAN: LazyLock<Instant> = LazyLock::new(Instant::now);
    BEGAN.elapsed()
}

/// Tells a client that has the room up already what its user may do there after all.
fn tell_rights(outbound: &Outbound, account: &Account, rights: Rights, heights: (i32, i32)) {
    let news = [
        packet::rights(account.shown_rights(rights)),
        packet::build_height(may_build_high(account, rights), heights),
    ];
    for packet in news.into_iter().flatten() {
        // One that cannot be written to is closing, and says so by itself.
        let _ = outbound.send(&packet);
    }
}

/// Has the database take down how many people are in a room.
fn write_down_crowd(desk: &Desk, room: i32, people: i32) {
    desk.note(key(room), "how many are in a room", move |store| {
        store.count_people(room, people)
    });
}

/// Where the luck of a room starts: somewhere else each time it opens.
fn seed(room: i32, now: Moment) -> u64 {
    key(room).rotate_left(32) ^ now.millis.unsigned_abs()
}

/// How a room runs, by its own settings and the hotel's.
fn settings(
    room: &RoomRecord,
    banned_words: Vec<String>,
    house: &House,
    gear: Arc<Gear>,
) -> Settings {
    Settings {
        gear,
        walking: Rules {
            max_step_height: house.max_step_height,
            allow_falling: house.allows_falling,
            diagonals: room.allows_diagonals,
            retro_diagonals: house.allows_tight_corners,
            // The room knows where its door is.
            door: None,
            allow_walkthrough: room.allows_walkthrough,
            approach_occupied: house.approaches_the_taken,
        },
        leave_by_door: house.lets_out_by_door(room),
        idling: house.idling_in(room),
        wall_height: room.wall_height,
        furniture: house.furniture,
        rollers: RollerRules {
            speed: room.roller_speed,
            carries: house.rollers_carry,
        },
        pyramids_wait: house.pyramids_wait,
        tells: house.tells,
        music: house.music,
        plants: house.plants,
        banzai: house.banzai,
        freeze: house.freeze,
        kits_keep_clothes: house.kits_keep_clothes,
        fitted: Fitted {
            mannequins: house.looks.fits(Fitting::Mannequin),
            kits: house.looks.fits(Fitting::Kit),
        },
        // It comes with what is in it.
        lights: Lights::default(),
        chat: ChatRules {
            distance: room.chat.distance,
            banned_words,
            mask: house.chat.mask.clone(),
            whispers_pass_silence: house.chat.whispers_pass_silence,
            // It is told of that once it is open.
            is_quiet: false,
        },
        // A room goes through two cycles a second.
        hold_for: (house.hold_for > 0).then(|| house.hold_for.saturating_mul(2)),
        is_public: room.is_public,
        name: room.name.clone(),
        group: room.group.as_ref().map_or(0, |group| group.id),
        owner: Owner {
            id: room.owner_id,
            name: room.owner_name.as_str().into(),
        },
        // They come with the hotel's.
        bots: BotRules::default(),
        pets: PetRules::default(),
        wired: WiredRules::default(),
        zone: date::zone(&house.timezone),
        seed: 0,
    }
}

/// What somebody is sent once they know the rest of a room.
fn afterword(
    soundboard: &Soundboard,
    texts: &Texts,
    account: &mut Account,
    (open, looks_out): (&OpenRoom, bool),
    rights: Rights,
    now: Moment,
) -> Vec<Packet> {
    let pads = soundboard.settings_for(&account.rank, open.record.soundboard);
    // The tour is where it is quiet.
    let has_tour = rights == Rights::Owner || open.record.is_public;
    let next = has_tour.then(|| account.tour.take_up()).flatten();
    let sight = next.and_then(|(sight, step)| {
        let words = texts.say(&format!("nux.step.{step}"), "");
        follow(&pointer(sight, &words)).ok()
    });
    let room = open.record.id;
    let button = looks_out.then(|| may_protect(room, rights == Rights::Owner));
    let button = button.and_then(Result::ok);
    let picnic = open.picnic.as_ref();
    let picnic = picnic.and_then(|show| show.for_latecomers(room, now.instant));
    super::cinema::on_entry(open)
        .chain(picnic.and_then(Result::ok))
        .chain(pads.ok())
        .chain(button)
        .chain(sight)
        .collect()
}

/// What somebody is told once the room has been described to them.
fn welcome(
    room: &RoomRecord,
    standing: Standing,
    account: &Account,
    house: &House,
    open: &OpenRoom,
    now: Moment,
) -> Vec<Packet> {
    let rights = standing.rights(room, &account.rank);
    let occasion = Occasion {
        entering: true,
        asked: false,
        people: open.crowd,
        is_muted: open.is_muted,
        kicks_by: open.kicks_by,
        standing,
        rights,
        timezone: &house.timezone,
        now: now.millis,
        max_furniture: house.furniture.total,
    };
    let description = [
        packet::pane(room, rights),
        packet::thickness(room),
        packet::room_data(room, &occasion),
    ];
    // Their client forgets that they are muted when it goes from room to room.
    let mute = Some(account.chat.mute_left(now.seconds())).filter(|&left| left > 0);
    let muted = mute.map(|left| [chat_packet::silenced(left), chat_packet::muted(left)]);
    let packets: Result<Vec<Packet>, WriteError> = description
        .into_iter()
        .chain(muted.into_iter().flatten())
        .collect();
    packets.unwrap_or_else(|error| {
        tracing::error!(room = room.id, %error, "a room cannot be described");
        Vec::new()
    })
}
