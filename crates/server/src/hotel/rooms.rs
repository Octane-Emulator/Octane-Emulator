//! Going to rooms and being in them.
//!
//! It takes three steps, because the client puts the room up between the last two. It asks for the
//! room ([`Hotel::load_room`]), the room is looked up and the door decides ([`Hotel::room_found`]),
//! and once it has walls to show somebody in, it asks to enter ([`Hotel::enter_room`]). Whoever is
//! the first in has to wait until its furniture has been looked up ([`Hotel::room_furnished`]).

use std::sync::Arc;
use std::time::Duration;

use polaris_game::room::packet::hotel_view;
use polaris_game::{
    Arrangement, Arrival, ChatRules, Command, Departure, Layout, Room, Rules, Settings, VisitId,
};
use polaris_net::ConnectionId;
use polaris_protocol::{Packet, WriteError};
use polaris_runtime::RoomId;

use super::entrance::key;
use super::furniture::{Books, FURNITURE};
use super::{Hotel, Message, Moment};
use crate::account::Account;
use crate::chat::{self, packet as chat_packet};
use crate::house::House;
use crate::room::door::{self, Turned};
use crate::room::occupant::Occupant;
use crate::room::packet::{self, Occasion, Refusal};
use crate::room::{RoomRecord, Standing};
use crate::session::{Place, Session, Stage};
use crate::store::StoreError;

/// Asking for the same room again this soon is the client stuttering.
const STUTTER: Duration = Duration::from_secs(1);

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
}

/// What came of it: the room, and what the one who asked is to it.
pub type Found = Result<Option<Box<(RoomRecord, Standing)>>, StoreError>;

/// What a room is opened with, besides what is known of it at its door.
#[derive(Debug)]
pub struct Interior {
    /// The furniture in it.
    pub arrangement: Arrangement,
    /// The words it does not allow.
    pub banned_words: Vec<String>,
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

        self.step_out(id);
        self.next_lookup = self.next_lookup.wrapping_add(1);
        let number = self.next_lookup;
        if let Some(guest) = self.sessions.get_mut(&id).and_then(Session::guest) {
            guest.place = Place::OnTheWay { lookup: number };
        }
        self.look_up(id, room, Lookup::Visit { number, password }, now);
    }

    fn look_up(&mut self, id: ConnectionId, room: i32, lookup: Lookup, now: Moment) {
        let Some(guest) = self.sessions.get_mut(&id).and_then(Session::guest) else {
            return;
        };
        let user = guest.account.id;
        self.desk.ask(
            key(user),
            move |store| Ok(store.room(room, user, now.seconds())?.map(Box::new)),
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
        match lookup {
            Lookup::Describe { entering } => {
                if let Some((room, standing)) = found.map(|found| *found) {
                    self.tell_of_room(id, &room, standing, entering, now);
                }
            }
            Lookup::Visit { number, password } => {
                self.at_the_door(id, number, &password, found, now);
            }
        }
    }

    fn tell_of_room(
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
        found: Option<Box<(RoomRecord, Standing)>>,
        now: Moment,
    ) {
        let crowd = found.as_ref().map_or(0, |found| self.crowd(found.0.id));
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
        let Some((room, standing)) = found.map(|found| *found) else {
            session.send(hotel_view());
            return;
        };

        let caller = door::Caller {
            rank: &guest.account.rank,
            standing,
            crowd,
        };
        let user = guest.account.id;
        let admitted = door::admit(&room, &caller, || {
            self.tries.check(user, &room, password, now.instant)
        });
        if let Err(turned) = admitted {
            turn_away(session, &room, turned);
            return;
        }

        let rights = standing.rights(&room, &guest.account.rank);
        guest.place = Place::AtDoor(Box::new((room.clone(), standing)));
        session.send(packet::doorbell_done(room.id));
        session.send(packet::opened());
        session.send(packet::model(&room));
        for paper in packet::papers(&room.papers) {
            session.send(paper);
        }
        if rights == polaris_game::Rights::Owner {
            session.send(packet::is_owner());
        }
        session.send(packet::rights(rights));
        session.send(packet::score(&room, standing));
        session.send(packet::no_event());
    }

    /// The client has the walls up. Somebody goes in, once the room is open.
    pub(super) fn enter_room(&mut self, id: ConnectionId, now: Moment) {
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
        let (room, allows_underpass) = (at.0.id, at.0.allows_underpass);
        if self.crowds.contains_key(&room) {
            self.go_in(id, *at, now);
            return;
        }

        guest.place = Place::AtOpening(at);
        let waiting = self.openings.entry(room).or_default();
        waiting.push(id);
        if waiting.len() == 1 {
            let catalogue = Arc::clone(&self.catalogue);
            self.desk.ask(
                FURNITURE,
                move |store| {
                    let stored = store.furniture_in(room)?;
                    Ok(Box::new(Interior {
                        arrangement: catalogue.arrange(stored, allows_underpass, now.seconds()),
                        banned_words: store.banned_words(room)?,
                    }))
                },
                move |interior| Message::RoomFurnished { room, interior },
            );
        }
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
            .ok();
        for id in self.openings.remove(&room).unwrap_or_default() {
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
                is_open = self.open_room(&at.0, *interior);
            }
            if is_open {
                self.go_in(id, *at, now);
            } else if let Some(session) = self.sessions.get(&id) {
                session.send(hotel_view());
            }
        }
    }

    /// Somebody goes into a room that is open.
    fn go_in(&mut self, id: ConnectionId, (room, standing): (RoomRecord, Standing), now: Moment) {
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let Some(outbound) = session.outbound().cloned() else {
            return;
        };
        let Some(guest) = session.guest() else {
            return;
        };
        self.next_visit = self.next_visit.wrapping_add(1);
        let visit = VisitId::new(self.next_visit);
        let rights = standing.rights(&room, &guest.account.rank);
        guest.place = Place::Inside {
            room: room.id,
            visit,
            rights,
            protection: room.chat.protection,
        };
        self.visits.insert(visit, (id, room.id));
        let crowd = self.crowds.entry(room.id).or_default();
        *crowd = crowd.saturating_add(1);

        let arrival = Arrival {
            visit,
            profile: guest.account.profile(standing.group_role()),
            rights,
            presence: chat::presence(&guest.account, &self.house.chat),
            ears: chat::ears(&guest.account),
            welcome: welcome(&room, standing, &guest.account, &self.house, *crowd, now),
            client: Occupant::new(visit, outbound, self.inbox.clone()),
        };
        self.tell_room(room.id, Command::Enter(Box::new(arrival)));
    }

    /// Opens a room with this in it.
    fn open_room(&self, room: &RoomRecord, interior: Interior) -> bool {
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
        let running = Room::new(
            RoomId::new(room.id),
            layout,
            settings(room, interior.banned_words, &self.house),
            interior.arrangement,
            Books::new(room.id, self.inbox.clone()),
        );
        self.rooms
            .insert(running)
            .inspect_err(|error| tracing::error!(room = room.id, %error, "it cannot be opened"))
            .is_ok()
    }

    /// A client went back to the front of the hotel, and knows that it did.
    pub(super) fn leave_room(&mut self, id: ConnectionId) {
        self.step_out(id);
    }

    /// Wherever somebody was, they are at the front of the hotel now. Their client is not told.
    pub(super) fn step_out(&mut self, id: ConnectionId) {
        let inside = self.whereabouts(id);
        if let Some(guest) = self.sessions.get_mut(&id).and_then(Session::guest) {
            guest.place = Place::Front;
        }
        if let Some((room, visit)) = inside {
            self.tell_room(room, Command::Leave(visit));
        }
    }

    /// A visit is over, for whatever reason: every one that began ends here, once.
    pub(super) fn visit_ended(&mut self, visit: VisitId, why: Option<Departure>) {
        let Some((id, room)) = self.visits.remove(&visit) else {
            return;
        };
        if let Some(crowd) = self.crowds.get_mut(&room) {
            *crowd = crowd.saturating_sub(1);
            if *crowd <= 0 {
                self.crowds.remove(&room);
            }
        }

        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let Some(guest) = session.guest() else {
            return;
        };
        guest.inventory.keep_all(visit);
        // Otherwise they had left of their own accord, and may be somewhere else by now.
        if !matches!(guest.place, Place::Inside { visit: current, .. } if current == visit) {
            return;
        }
        guest.place = Place::Front;
        // They may come straight back.
        guest.last_asked = None;
        if !why.is_some_and(Departure::shows_hotel_view) {
            session.send(hotel_view());
        }
    }

    /// The room somebody is in, and as what it knows them.
    pub(super) fn whereabouts(&self, id: ConnectionId) -> Option<(i32, VisitId)> {
        match &self.sessions.get(&id)?.stage {
            Stage::In(guest) => match guest.place {
                Place::Inside { room, visit, .. } => Some((room, visit)),
                Place::Front | Place::OnTheWay { .. } | Place::AtDoor(_) | Place::AtOpening(_) => {
                    None
                }
            },
            Stage::Greeting | Stage::Checking | Stage::Over => None,
        }
    }

    fn crowd(&self, room: i32) -> i32 {
        self.crowds.get(&room).copied().unwrap_or(0)
    }

    pub(super) fn tell_room(&self, room: i32, command: Command<Occupant>) {
        // Somebody on their way in is dropped with the command, which ends their visit.
        if let Err(error) = self.rooms.send(RoomId::new(room), command) {
            tracing::error!(%error, "a room cannot be reached");
        }
    }
}

/// Tells somebody that they do not get in, as far as they are told.
fn turn_away(session: &Session, room: &RoomRecord, why: Turned) {
    let refused = |why| session.send(packet::refused(why));
    match why {
        Turned::Banned => refused(Refusal::Banned),
        Turned::Blocked => refused(Refusal::Blocked),
        Turned::Unanswered => session.send(packet::nobody_answered(room.id)),
        Turned::WrongPassword => session.send(packet::wrong_password()),
        Turned::NoFriend => refused(Refusal::FriendsOnly),
        Turned::Hidden => {}
        Turned::Full => refused(Refusal::Full),
    }
    session.send(hotel_view());
}

/// How a room runs, by its own settings and the hotel's.
fn settings(room: &RoomRecord, banned_words: Vec<String>, house: &House) -> Settings {
    Settings {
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
        leave_by_door: room.leaves_by_door,
        idling: Some(house.idling.with_choice(room.idling)),
        wall_height: room.wall_height,
        furniture: house.furniture,
        chat: ChatRules {
            distance: room.chat.distance,
            banned_words,
            mask: house.chat.mask.clone(),
        },
    }
}

/// What somebody is told once the room has been described to them.
fn welcome(
    room: &RoomRecord,
    standing: Standing,
    account: &Account,
    house: &House,
    people: i32,
    now: Moment,
) -> Vec<Packet> {
    let rights = standing.rights(room, &account.rank);
    let occasion = Occasion {
        entering: true,
        asked: false,
        people,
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
