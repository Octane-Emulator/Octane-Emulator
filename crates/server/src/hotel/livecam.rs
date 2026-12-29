//! The hotel's livecam: which room is on, and who watches it from outside.
//!
//! Whoever watches is on a connection of their own and is nobody in the hotel. A room is only opened for it while there is
//! somebody to see it.

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use polaris_game::{Command, Filming, Lens};
use polaris_net::ConnectionId;
use polaris_protocol::{Header, Packet, PacketReader, WriteError};
use polaris_session::Visitor;

use super::{Hotel, Moment};
use crate::livecam::packet::OnAir;
use crate::livecam::records::LivecamRecords;
use crate::livecam::{Tickets, packet};
use crate::rcon::Reply;
use crate::room::{Access, RoomRecord, packet as room_packet};
use crate::session::packet as session_packet;
use crate::session::{FIRST_FLOOR, LOAD_ROOM, PONG, ROOM_FLOOR, Stage};

/// The clerk who looks up what is on next.
const ROOMS: u64 = u64::MAX - 9;

/// How often it is looked whether the room may still be shown.
const LOOKS_EVERY: Duration = Duration::from_secs(1);
/// How often whoever has not come to see the room yet is told once more which it is, in milliseconds.
const TELLS_EVERY: i64 = 5000;
/// How much somebody may ask for in one turn besides the room.
const MOST_ASKED: u32 = 300;

/// Somebody who watches.
#[derive(Debug)]
struct Viewer {
    visitor: Option<Visitor>,
    since: i64,
    told_at: i64,
    /// Which room they have come to see, and whether they do.
    room: i32,
    sees: bool,
    asked: u32,
}

/// The room that is on.
#[derive(Debug)]
struct Turn {
    room: i32,
    until: i64,
    /// Whether it has been open all the time.
    is_whole: bool,
}

/// The rooms that can be next, by their places in the list.
#[derive(Debug)]
struct Search {
    left: VecDeque<(usize, i32)>,
    /// The one that is being opened.
    opens: Option<(usize, Box<RoomRecord>)>,
}

/// All that has to do with it.
#[derive(Debug, Default)]
pub(super) struct Livecam {
    tickets: Tickets,
    viewers: HashMap<ConnectionId, Viewer>,
    on: Option<Turn>,
    /// Where in the list the last one was.
    last: Option<usize>,
    search: Option<Search>,
    looks_at: Option<Instant>,
}

impl Livecam {
    pub(super) const fn wakes_at(&self) -> Option<Instant> {
        self.looks_at
    }

    /// The room that is to be opened for it, if it is this one.
    pub(super) fn waits_for(&self, room: i32) -> Option<&RoomRecord> {
        let (_, record) = self.search.as_ref()?.opens.as_ref()?;
        (record.id == room).then_some(&**record)
    }

    /// A room has closed. If it opens again it is another one to those who watch.
    pub(super) fn has_closed(&mut self, room: i32) {
        if let Some(on) = self.on.as_mut().filter(|on| on.room == room) {
            on.is_whole = false;
        }
    }

    fn is_on(&self, room: i32) -> bool {
        self.on.as_ref().is_some_and(|on| on.room == room)
    }
}

/// Whether a room may be shown to everybody.
fn may_be_shown(room: &RoomRecord) -> bool {
    match room.access {
        Access::Password => false,
        Access::Open => true,
        _ => room.is_public,
    }
}

impl Hotel {
    /// The website wants a ticket for somebody who is on it.
    pub(super) fn hand_livecam_ticket(&mut self, user: i32, now: Moment) -> Reply {
        let care = self.house.livecam;
        let ticket = care
            .is_on
            .then(|| {
                self.livecam
                    .tickets
                    .hand_out(user, now.millis, care.ticket_lasts)
            })
            .flatten();
        match ticket {
            Some(ticket) => Reply::new(
                crate::rcon::Outcome::Done,
                format!(r#"{{"ticket":"{ticket}"}}"#),
            ),
            None => Reply::refused("The livecam is off or too many tickets are waiting"),
        }
    }

    /// Somebody has come with a ticket to the livecam.
    pub(super) fn let_watch(&mut self, id: ConnectionId, ticket: &str, now: Moment) {
        let care = self.house.livecam;
        let user = self.livecam.tickets.take(ticket, now.millis);
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let visitor = session.visitor;
        let viewers = self.livecam.viewers.values();
        let from_there = viewers.filter(|viewer| visitor.is_some() && viewer.visitor == visitor);
        let why = if !care.is_on {
            Some("it is off")
        } else if user.is_none() {
            self.limits.record_failed_login(visitor, now.instant);
            Some("the ticket is not good")
        } else if self.livecam.viewers.len() >= care.viewers {
            Some("too many watch")
        } else if from_there.count() >= care.viewers_each {
            Some("too many watch from there")
        } else {
            None
        };
        if let Some(why) = why {
            tracing::info!(address = %session.caller.address, why, "may not watch the livecam");
            session.dismiss();
            return;
        }
        session.stage = Stage::Watching;
        session.send(session_packet::logged_in(None, ""));
        let viewer = Viewer {
            visitor,
            since: now.millis,
            told_at: now.millis,
            room: 0,
            sees: false,
            asked: 0,
        };
        self.livecam.viewers.insert(id, viewer);
        if self.livecam.looks_at.is_none() {
            self.livecam.looks_at = now.instant.checked_add(LOOKS_EVERY);
        }
        if self.may_go_on(now) {
            self.tell(id, self.what_is_on(now));
        } else {
            self.show_the_next();
        }
    }

    /// Whoever watches asks for something. Says whether they do watch.
    pub(super) fn has_viewer_ask(
        &mut self,
        id: ConnectionId,
        header: Header,
        body: &[u8],
        now: Moment,
    ) -> bool {
        let Some(viewer) = self.livecam.viewers.get_mut(&id) else {
            return false;
        };
        let on = self.livecam.on.as_ref().map_or(0, |on| on.room);
        match header {
            PONG => {}
            LOAD_ROOM => {
                let room = PacketReader::new(body).read_i32().unwrap_or_default();
                if on != 0 && room == on && viewer.room != on {
                    (viewer.room, viewer.sees) = (on, false);
                    self.open_the_view(id, on);
                }
            }
            ROOM_FLOOR | FIRST_FLOOR => {
                if on != 0 && viewer.room == on && !viewer.sees {
                    viewer.sees = true;
                    self.fill_the_view(id, on);
                }
            }
            _ => {
                viewer.asked = viewer.asked.saturating_add(1);
                if viewer.asked > MOST_ASKED {
                    self.send_viewer_away(id, now);
                }
            }
        }
        true
    }

    /// The room as it looks from the door.
    fn open_the_view(&self, id: ConnectionId, room: i32) {
        let Some(open) = self.open.get(&room) else {
            return;
        };
        let record = &open.record;
        self.tell(id, room_packet::opened());
        self.tell(id, room_packet::model(record));
        for paper in room_packet::papers(&record.papers) {
            self.tell(id, paper);
        }
        self.tell(id, room_packet::score_of(record, false));
    }

    /// What is in the room, and from then on what happens in it.
    fn fill_the_view(&self, id: ConnectionId, room: i32) {
        let outbound = self
            .sessions
            .get(&id)
            .and_then(|session| session.outbound());
        let (Some(open), Some(outbound)) = (self.open.get(&room), outbound.cloned()) else {
            return;
        };
        let panes = [
            room_packet::pane(&open.record, polaris_game::Rights::None),
            room_packet::thickness(&open.record),
        ];
        let lens = Lens {
            id: id.get(),
            show: Box::new(move |packet| {
                // One that cannot be written to is closing, and the hotel hears of that by itself.
                let _ = outbound.send(packet);
            }),
        };
        let panes = panes.into_iter().filter_map(Result::ok).collect();
        self.tell_room(room, Command::Film(Filming::Begin(lens, panes)));
    }

    /// Tells those who watch a room what the hotel tells everybody in it.
    pub(super) fn show_viewers(&self, room: i32, packet: &Result<Packet, WriteError>) {
        if self.livecam.is_on(room)
            && let Ok(packet) = packet
        {
            self.tell_room(room, Command::Film(Filming::Show(packet.clone())));
        }
    }

    /// Somebody watches no more, if they did.
    pub(super) fn forget_viewer(&mut self, id: ConnectionId) {
        let viewer = self.livecam.viewers.remove(&id);
        if let Some(viewer) = viewer.filter(|viewer| viewer.sees) {
            self.tell_room(viewer.room, Command::Film(Filming::End(id.get())));
        }
    }

    fn send_viewer_away(&mut self, id: ConnectionId, now: Moment) {
        self.line_dropped(id, false, now);
    }

    /// Sees to it that what is on may be, that nobody watches for ever, and that everybody knows what to look at.
    pub(super) fn tend_livecam(&mut self, now: Moment) {
        if self.livecam.looks_at.is_none_or(|at| now.instant < at) {
            return;
        }
        let care = self.house.livecam;
        let lasts = i64::from(care.watch_lasts).saturating_mul(60_000);
        let viewers = self.livecam.viewers.iter();
        let done = viewers
            .filter(|(_, viewer)| !care.is_on || now.millis.saturating_sub(viewer.since) >= lasts);
        for id in done.map(|(id, _)| *id).collect::<Vec<_>>() {
            self.send_viewer_away(id, now);
        }
        if self.livecam.viewers.is_empty() {
            self.take_off_air();
            // A room may be about to open for those who have gone.
            let next = now.instant.checked_add(LOOKS_EVERY);
            self.livecam.looks_at = next.filter(|_| self.livecam.search.is_some());
            return;
        }
        self.livecam.looks_at = now.instant.checked_add(LOOKS_EVERY);
        if !self.may_go_on(now) {
            self.show_the_next();
            return;
        }
        let on = self.livecam.on.as_ref().map_or(0, |on| on.room);
        let mut lost = Vec::new();
        for (id, viewer) in &mut self.livecam.viewers {
            if viewer.room != on && now.millis.saturating_sub(viewer.told_at) >= TELLS_EVERY {
                viewer.told_at = now.millis;
                lost.push(*id);
            }
        }
        for id in lost {
            self.tell(id, self.what_is_on(now));
        }
    }

    /// Whether the room that is on may be, and its time is not over.
    fn may_go_on(&self, now: Moment) -> bool {
        self.livecam
            .on
            .as_ref()
            .is_some_and(|on| now.millis < on.until)
            && self.is_showable()
    }

    fn is_showable(&self) -> bool {
        let on = self.livecam.on.as_ref().filter(|on| on.is_whole);
        let open = on.and_then(|on| self.open.get(&on.room));
        open.is_some_and(|open| open.closing.is_none() && may_be_shown(&open.record))
    }

    fn take_off_air(&mut self) {
        if let Some(on) = self.livecam.on.take() {
            self.tell_room(on.room, Command::Film(Filming::Goes(false)));
        }
    }

    /// Looks for the room that is on next.
    fn show_the_next(&mut self) {
        if self.livecam.search.is_some() {
            return;
        }
        self.livecam.search = Some(Search {
            left: VecDeque::new(),
            opens: None,
        });
        self.ask_then(ROOMS, LivecamRecords::filmed_rooms, |hotel, rooms, now| {
            let rooms = rooms.unwrap_or_else(|error| {
                tracing::warn!(%error, "the rooms for the livecam cannot be read");
                Vec::new()
            });
            let first = hotel.livecam.last.map_or(0, |last| last.saturating_add(1));
            let mut left: VecDeque<_> = rooms.into_iter().enumerate().collect();
            if let Some(first) = first.checked_rem(left.len()) {
                left.rotate_left(first);
            }
            if let Some(search) = &mut hotel.livecam.search {
                search.left = left;
                hotel.try_the_next(now);
            }
        });
    }

    fn try_the_next(&mut self, now: Moment) {
        while let Some(search) = &mut self.livecam.search {
            let Some((at, room)) = search.left.pop_front() else {
                self.go_on_air(None, now);
                return;
            };
            if self.deleted.contains(&room) {
                continue;
            }
            match self.open.get(&room) {
                Some(open) if !may_be_shown(&open.record) => {}
                Some(open) if open.closing.is_none() => {
                    self.go_on_air(Some((at, room)), now);
                    return;
                }
                // It is opened again when it has closed.
                Some(open) => {
                    search.opens = Some((at, Box::new(open.record.clone())));
                    return;
                }
                None => {
                    self.look_up_for_film(at, room);
                    return;
                }
            }
        }
    }

    /// Looks up a room that nobody is in.
    fn look_up_for_film(&self, at: usize, room: i32) {
        self.ask_then(
            ROOMS,
            move |store| store.room(room, 0, Moment::now().seconds()),
            move |hotel, found, now| {
                let found = found.unwrap_or_else(|error| {
                    tracing::error!(room, %error, "it could not be looked up for the livecam");
                    None
                });
                let Some(search) = &mut hotel.livecam.search else {
                    return;
                };
                if hotel.open.contains_key(&room) {
                    // Somebody has gone in meanwhile.
                    search.left.push_front((at, room));
                } else if let Some((record, _)) = found.filter(|(room, _)| may_be_shown(room)) {
                    search.opens = Some((at, Box::new(record)));
                    hotel.open_for_film(room, now);
                    return;
                }
                hotel.try_the_next(now);
            },
        );
    }

    /// The room that was to be opened is open, or cannot be.
    pub(super) fn has_opened_for_film(&mut self, room: i32, now: Moment) {
        if self.livecam.waits_for(room).is_none() {
            return;
        }
        let opened = self
            .livecam
            .search
            .as_mut()
            .and_then(|search| search.opens.take());
        let is_open = self.open.get(&room);
        let is_shown = is_open.is_some_and(|open| may_be_shown(&open.record));
        match opened.filter(|_| is_shown) {
            Some((at, _)) => self.go_on_air(Some((at, room)), now),
            None => self.try_the_next(now),
        }
    }

    /// This is on from now on, and everybody who watches is told.
    fn go_on_air(&mut self, what: Option<(usize, i32)>, now: Moment) {
        self.livecam.search = None;
        let room = what.map(|(_, room)| room);
        let goes_on = room.is_some_and(|room| self.livecam.is_on(room)) && self.is_showable();
        if !goes_on {
            self.take_off_air();
            for viewer in self.livecam.viewers.values_mut() {
                (viewer.room, viewer.sees) = (0, false);
            }
        }
        if let Some((at, room)) = what {
            self.livecam.last = Some(at);
            let turn = i64::from(self.house.livecam.turn).saturating_mul(1000);
            self.livecam.on = Some(Turn {
                room,
                until: now.millis.saturating_add(turn),
                is_whole: true,
            });
            self.tell_room(room, Command::Film(Filming::Goes(true)));
        }
        for viewer in self.livecam.viewers.values_mut() {
            (viewer.asked, viewer.told_at) = (0, now.millis);
        }
        let ids: Vec<_> = self.livecam.viewers.keys().copied().collect();
        for id in ids {
            self.tell(id, self.what_is_on(now));
        }
    }

    fn what_is_on(&self, now: Moment) -> Result<Packet, WriteError> {
        let turn = self.house.livecam.turn;
        let on = self.livecam.on.as_ref();
        let Some((on, open)) = on.and_then(|on| Some((on, self.open.get(&on.room)?))) else {
            return packet::on_air(&OnAir {
                turn,
                ..OnAir::default()
            });
        };
        let left = on.until.saturating_sub(now.millis).saturating_add(999);
        let people = self.people_in(on.room).into_iter();
        let seen = people.filter(|&id| {
            let stay = self.guest(id).and_then(|guest| guest.stay());
            stay.is_some_and(|stay| !stay.spell.is_unseen)
        });
        packet::on_air(&OnAir {
            room: on.room,
            name: open.record.name.clone(),
            owner: open.record.owner_name.clone(),
            left: i32::try_from(left.div_euclid(1000)).unwrap_or(i32::MAX),
            turn,
            people: i32::try_from(seen.count()).unwrap_or(i32::MAX),
        })
    }
}
