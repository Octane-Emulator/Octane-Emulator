//! Those who look after the hotel, and what they look up.

use std::collections::{HashMap, HashSet, VecDeque};

use octane_game::Order;
use octane_net::ConnectionId;
use octane_protocol::{Packet, WriteError};

use super::command::Typist;
use super::command::banning::Sentence;
use super::entrance::key;
use super::sanctions::Case;
use super::tickets::Answering;
use super::{Hotel, Message, Moment};
use crate::moderation::packet::{self, Clock, Scene};
use crate::moderation::permits;
use crate::moderation::records::{Log, Sanction};
use crate::moderation::{
    Dossier, Drawer, Handbook, Kind, Line, Measure, Outcome, Portrait, Record, Ticket, Visit,
    highlight,
};
use crate::room::regime::{AMBASSADOR, UNKICKABLE};
use crate::room::{Access, RoomRecord};
use crate::session::ModerationRequest;
use crate::store::{Store, StoreError};

/// Whoever holds this looks after the hotel.
pub(super) const SUPPORT: &str = "acc_supporttool";
/// The mail of whoever holds this is nobody's business.
const HIDES_MAIL: &str = "acc_hide_mail";

/// For how long somebody is new, in seconds.
const NEW_FOR: i64 = 7 * 24 * 60 * 60;
/// Of how many people it is said who they are.
const MOST_CLASSED: usize = 500;

/// What the database is asked about calls for help, one after the other.
pub(super) const WATCH: u64 = u64::MAX - 2;

/// What those who look after the hotel go by, and have to see to.
#[derive(Debug, Default)]
pub(super) struct Watch {
    /// What they go by.
    pub(super) book: Handbook,
    /// The calls for help nobody is done with, by their numbers.
    pub(super) tickets: HashMap<i32, Ticket>,
    /// Whose call for help is being written down. They cannot make another meanwhile.
    pub(super) calling: HashSet<i32>,
    /// The calls that are answered by themselves, the soonest first.
    pub(super) answers: VecDeque<Answering>,
}

impl Watch {
    /// One that goes by this, with these calls to see to.
    pub(super) fn new(book: Handbook, tickets: Vec<Ticket>) -> Self {
        let tickets = tickets.into_iter().map(|ticket| (ticket.id, ticket));
        Self {
            book,
            tickets: tickets.collect(),
            ..Self::default()
        }
    }
}

/// Something that has been looked up for somebody.
#[derive(Debug)]
pub enum Sight {
    /// What there is to know of somebody.
    Dossier(Box<Dossier>),
    /// The records on somebody, and how many more there are.
    Records(i32, Drawer, i32, Vec<Record>),
    /// What there is to know of a room.
    Room(Box<RoomRecord>),
    /// What was said in a room.
    RoomLog(i32, String, Vec<Line>),
    /// What somebody said.
    UserLog(i32, String, Vec<Visit>),
    /// Where somebody was.
    Visits(i32, String, Vec<Visit>),
    /// What was said when somebody called for help, and where.
    Evidence(Box<Evidence>),
    /// What is due to somebody, for a ticket or a user, for something, after what was done to them.
    Due {
        /// The ticket, as the client has it.
        ticket: i32,
        /// The user, as the client has it.
        user: i32,
        /// What it is about.
        topic: i32,
        /// Where they are on the steps, if the hotel has any.
        level: Option<i32>,
    },
    /// What was done to whoever asks.
    Standing(Vec<Sanction>),
    /// What has become of the calls of whoever asks.
    Calls(Vec<Outcome>),
    /// The same, after they said that they do not agree about this one.
    Appealed(Box<Ticket>, Vec<Outcome>),
}

/// What was said when somebody called for help.
#[derive(Debug)]
pub struct Evidence {
    ticket: Ticket,
    lines: Vec<Line>,
    room_name: String,
    room_guild: i32,
    place: Option<i32>,
}

/// A room moderators do something about.
#[derive(Debug)]
pub struct Raid {
    room: RoomRecord,
    /// The rank of whoever owns it, if there is such a one.
    owner: Option<i32>,
    locks: bool,
    renames: bool,
    clears: bool,
}

/// Something has become of what somebody asked who looks after the hotel, or who needs them.
#[derive(Debug)]
pub enum News {
    /// It has been looked up, if there is such a thing.
    Seen(Result<Option<Sight>, StoreError>),
    /// A room something is to be done about has been looked up.
    Raided(Result<Option<Box<Raid>>, StoreError>),
    /// Whoever something is to be done to has been looked up.
    Brought(Box<Case>),
    /// Whoever is to be banned by a command has been looked up.
    Condemned(Box<Sentence>),
    /// The bans of somebody have been lifted by a command, if there were any.
    Lifted(Typist, String, Result<bool, StoreError>),
    /// Somebody has been looked up who was asked about by a command.
    Portrayed(Typist, String, Result<Option<Box<Portrait>>, StoreError>),
    /// A call for help has been written down.
    Filed(Box<super::tickets::Filed>),
}

/// How a ticket that is looked into hangs together with what was said.
fn evidence(store: &dyn Store, ticket: Ticket, now: i64) -> Result<Sight, StoreError> {
    let mut place = None;
    let lines = match ticket.kind {
        Kind::LETTERS => store.log_around(
            Log::Letters(ticket.reported.0, ticket.sender.0),
            ticket.made,
        )?,
        Kind::FORUM => {
            let posts = store.posts(ticket.thread, 0, i32::MAX)?;
            place = posts
                .iter()
                .find(|post| post.id == ticket.post)
                .map(|post| post.place);
            let lines = posts.into_iter().map(|post| Line {
                at: post.at,
                user: post.user,
                name: post.name,
                text: post.text,
                is_marked: post.id == ticket.post,
            });
            lines.collect()
        }
        Kind::PHOTO if ticket.photo <= 0 => Vec::new(),
        _ if ticket.room > 0 => store.log_around(Log::Room(ticket.room), ticket.made)?,
        _ => {
            let mut lines = store.log_around(Log::User(ticket.reported.0), ticket.made)?;
            lines.extend(store.log_around(Log::User(ticket.sender.0), ticket.made)?);
            lines
        }
    };
    let room = if ticket.room > 0 {
        store.room(ticket.room, 0, now)?.map(|(room, _)| room)
    } else {
        None
    };
    Ok(Sight::Evidence(Box::new(Evidence {
        room_guild: room
            .as_ref()
            .and_then(|room| room.group.as_ref())
            .map_or(0, |group| group.id),
        room_name: room.map_or_else(String::new, |room| room.name),
        ticket,
        lines,
        place,
    })))
}

/// Where somebody is on the steps: at the last there was, or before all of them.
pub(super) fn level(sanctions: &[Sanction]) -> i32 {
    sanctions.last().map_or(0, |last| last.level)
}

/// What a request is said to be when it comes from somebody who does not look after the hotel.
const fn forgery(request: &ModerationRequest) -> Option<&'static str> {
    use ModerationRequest as Request;
    Some(match request {
        Request::Alert(..) | Request::Kick(_) => "scripter.warning.modtools.kick",
        Request::AlertRoom { .. } => "scripter.warning.roomalert",
        Request::Dossier(_) | Request::Records(..) => "scripter.warning.userinfo",
        Request::Room(_) => "scripter.warning.modtools.roominfo",
        Request::RoomLog(_) | Request::UserLog(_) | Request::Evidence(_) => {
            "scripter.warning.modtools.chatlog"
        }
        Request::SetRoom { .. } => "scripter.warning.modtools.roomsettings",
        Request::Pick(_) => "scripter.warning.modtools.ticket.pick",
        Request::Release(_) => "scripter.warning.modtools.ticket.release",
        Request::Close(..) => "scripter.warning.modtools.ticket.close",
        Request::Punish(crate::session::Pick::Ban(_) | crate::session::Pick::BanComputer, _) => {
            "scripter.warning.modtools.ban"
        }
        _ => return None,
    })
}

/// Tells a moderator that they may not do what they want, to somebody or at all.
fn refusal(about: Option<i32>) -> Result<Packet, WriteError> {
    match about {
        Some(user) => packet::result(user, false),
        None => packet::message("You have insufficient permissions."),
    }
}

impl Hotel {
    /// Somebody asks something of those who look after the hotel, or one of those does.
    pub(super) fn look_after(&mut self, id: ConnectionId, request: ModerationRequest, now: Moment) {
        use ModerationRequest as Request;
        match request {
            Request::Call(call) => self.call(id, *call, now),
            Request::ReportBully(user, room) => self.report_bully(id, user, room, now),
            Request::MayReport => self.ask_to_report(id, now),
            Request::OpenCalls => self.list_open_calls(id),
            Request::Withdraw => self.withdraw_calls(id, now),
            Request::Calls | Request::Appeal(_) | Request::Standing => {
                self.look_back(id, &request, now);
            }
            Request::Classes { everywhere, which } => self.class(id, everywhere, &which, now),
            Request::Nonsense => {}
            request => self.moderate(id, request, now),
        }
    }

    /// Somebody asks for what only those get who look after the hotel.
    fn moderate(&mut self, id: ConnectionId, request: ModerationRequest, now: Moment) {
        use ModerationRequest as Request;
        let Some(guest) = self.guest(id) else {
            return;
        };
        if !guest.account.rank.holds(SUPPORT) {
            if let Some(text) = forgery(&request) {
                self.report_forgery(id, text, &[], now);
            }
            return;
        }
        if let Some((permission, about)) = permits::needed(&request)
            && !self.may_do(id, permission)
        {
            self.tell(id, refusal(about));
            return;
        }
        match request {
            Request::Alert(user, text) => self.alert_somebody(id, user, &text),
            Request::AlertRoom { is_warning, text } => {
                if let Some((room, _)) = self.whereabouts(id) {
                    let told = if is_warning {
                        packet::caution(&text, &self.house.watch.rules)
                    } else {
                        packet::message(&text)
                    };
                    self.tell_each(self.people_in(room), &told);
                }
            }
            Request::Kick(order) => self.kick_out(id, &order, now),
            Request::Pick(tickets) => self.pick(id, tickets, now),
            Request::Release(tickets) => self.release(id, tickets, now),
            Request::Close(how, tickets) => self.close(id, how, tickets, now),
            Request::ChangeTopic {
                ticket,
                user,
                topic,
            } => self.change_topic(id, ticket, user, topic, now),
            Request::Punish(pick, order) => self.punish(id, pick, order),
            Request::PunishAsUsual(order) => self.punish_as_usual(id, order),
            Request::Settle {
                ticket,
                with,
                topic,
            } => self.settle_ticket(id, ticket, with, topic),
            Request::MoveWindow(place) => {
                let user = guest.account.id;
                self.desk
                    .note(key(user), "where a window is", move |store| {
                        store.move_window(user, place)
                    });
            }
            Request::SetRoom {
                room,
                locks,
                renames,
                clears,
            } if room > 0 => self.raid(id, room, [locks, renames, clears], now),
            request => self.look_into(id, &request, now),
        }
    }

    /// Whether somebody who looks after the hotel has what something takes, if the hotel asks for that.
    pub(super) fn may_do(&self, id: ConnectionId, permission: &str) -> bool {
        let guest = self.guest(id);
        !self.house.watch.asks_each
            || guest.is_some_and(|guest| guest.account.rank.holds(permission))
    }

    /// Has something looked up for somebody.
    pub(super) fn look(
        &self,
        id: ConnectionId,
        look: impl FnOnce(&dyn Store) -> Result<Option<Sight>, StoreError> + Send + 'static,
    ) {
        self.desk.ask(WATCH, look, move |seen| {
            Message::Moderation(id, Box::new(News::Seen(seen)))
        });
    }

    fn look_into(&self, id: ConnectionId, request: &ModerationRequest, now: Moment) {
        use ModerationRequest as Request;
        let now = now.seconds();
        match *request {
            Request::Dossier(user) if user > 0 => self.look(id, move |store| {
                Ok(store
                    .dossier(user, now)?
                    .map(|dossier| Sight::Dossier(Box::new(dossier))))
            }),
            Request::Records(user, drawer) if user > 0 => self.look(id, move |store| {
                let (unknown, records) = store.records_on(user, drawer)?;
                Ok(Some(Sight::Records(user, drawer, unknown, records)))
            }),
            Request::Room(room) if room > 0 => self.look(id, move |store| {
                let room = store.room(room, 0, now)?;
                Ok(room.map(|(room, _)| Sight::Room(Box::new(room))))
            }),
            Request::RoomLog(room) if room > 0 => self.look(id, move |store| {
                let Some((room, _)) = store.room(room, 0, now)? else {
                    return Ok(None);
                };
                let lines = store.room_log(room.id)?;
                Ok(Some(Sight::RoomLog(room.id, room.name, lines)))
            }),
            Request::UserLog(user) if user > 0 => self.look(id, move |store| {
                let Some(whom) = store.subject(user)? else {
                    return Ok(None);
                };
                let visits = store.said_on_visits(user)?;
                Ok(Some(Sight::UserLog(user, whom.name, visits)))
            }),
            Request::Visits(user) if user > 0 => self.look(id, move |store| {
                let Some(whom) = store.subject(user)? else {
                    return Ok(None);
                };
                Ok(Some(Sight::Visits(user, whom.name, store.visits_of(user)?)))
            }),
            Request::Evidence(ticket) => {
                if let Some(ticket) = self.watch.tickets.get(&ticket).cloned() {
                    self.look(id, move |store| evidence(store, ticket, now).map(Some));
                }
            }
            _ => {}
        }
    }

    /// Somebody asks what was done to them, or for them.
    fn look_back(&self, id: ConnectionId, request: &ModerationRequest, now: Moment) {
        let Some(account) = self.guest(id).map(|guest| &guest.account) else {
            return;
        };
        let user = account.id;
        let now = now.seconds();
        match *request {
            ModerationRequest::Standing => {
                if self.house.watch.has_steps {
                    self.look(id, move |store| {
                        store.sanctions_on(user).map(Sight::Standing).map(Some)
                    });
                } else if account.may_trade && account.chat.mute_left(now) == 0 {
                    // Without steps nothing counts but what holds just now. Clients say above everything else that there
                    // is nothing against whoever is on no step, so whoever is muted or may not trade is told nothing.
                    let clock = Clock {
                        now,
                        timezone: &self.house.timezone,
                    };
                    self.tell(id, packet::standing(&self.watch.book, &[], clock));
                }
            }
            ModerationRequest::Appeal(ticket) if ticket > 0 => self.look(id, move |store| {
                let Some(ticket) = store.appeal(user, ticket, now)? else {
                    return Ok(None);
                };
                Ok(Some(Sight::Appealed(
                    Box::new(ticket),
                    store.calls_of(user)?,
                )))
            }),
            ModerationRequest::Calls => {
                self.look(id, move |store| {
                    store.calls_of(user).map(Sight::Calls).map(Some)
                });
            }
            _ => {}
        }
    }

    /// Something has become of what somebody asked.
    pub(super) fn moderation_moved(&mut self, id: ConnectionId, news: News, now: Moment) {
        match news {
            News::Seen(Ok(Some(sight))) => self.show_sight(id, sight, now),
            News::Raided(Ok(Some(raid))) => self.carry_out_raid(id, *raid),
            News::Seen(Ok(None)) | News::Raided(Ok(None)) => {}
            News::Seen(Err(error)) | News::Raided(Err(error)) => {
                tracing::error!(%error, "a moderator could not be told something");
            }
            News::Brought(case) => self.judge(*case, now),
            News::Condemned(sentence) => self.condemn(*sentence, now),
            News::Lifted(by, name, lifted) => self.bans_lifted(&by, &name, lifted),
            News::Portrayed(by, name, portrait) => self.portray(&by, &name, portrait),
            News::Filed(filed) => self.filed(id, *filed, now),
        }
    }

    fn show_sight(&mut self, id: ConnectionId, sight: Sight, now: Moment) {
        let clock = Clock {
            now: now.seconds(),
            timezone: &self.house.timezone,
        };
        let told = match sight {
            Sight::Dossier(dossier) => {
                let rank = self.ranks.find(dossier.rank);
                packet::dossier(
                    &dossier,
                    rank.map_or("", |rank| &rank.name),
                    rank.is_some_and(|rank| rank.holds(HIDES_MAIL)),
                    clock,
                )
            }
            Sight::Records(user, drawer, unknown, records) => {
                packet::records(user, drawer, unknown, &records)
            }
            Sight::Room(room) => {
                let owner = self.connections.get(&room.owner_id);
                let is_there = owner
                    .and_then(|&owner| self.whereabouts(owner))
                    .is_some_and(|(there, _)| there == room.id);
                packet::room(&room, self.crowd(room.id), is_there)
            }
            Sight::RoomLog(room, name, lines) => packet::room_log((room, &name), &lines, clock),
            Sight::UserLog(user, name, visits) => packet::user_log((user, &name), &visits, clock),
            Sight::Visits(user, name, visits) => {
                packet::visits((user, &name), &visits, clock.timezone)
            }
            Sight::Evidence(mut seen) => {
                let shown = |text: &str| self.editor.censor(text);
                highlight(&mut seen.lines, &seen.ticket.picked, shown);
                let scene = Scene {
                    room_name: &seen.room_name,
                    room_guild: seen.room_guild,
                    place: seen.place,
                };
                packet::evidence(&seen.ticket, &seen.lines, scene, clock)
            }
            Sight::Due {
                ticket,
                user,
                topic,
                level,
            } => {
                let book = &self.watch.book;
                packet::due(ticket, user, &Measure::due(book, book.topic(topic), level))
            }
            Sight::Standing(sanctions) => packet::standing(&self.watch.book, &sanctions, clock),
            Sight::Calls(calls) => packet::calls(&calls),
            Sight::Appealed(ticket, calls) => {
                self.appealed(id, *ticket, now);
                self.tell(id, packet::calls(&calls));
                return;
            }
        };
        self.tell(id, told);
    }

    /// Says who the people in the room are, or everybody.
    fn class(&self, id: ConnectionId, everywhere: bool, which: &str, now: Moment) {
        let Some(rank) = self.guest(id).map(|guest| &guest.account.rank) else {
            return;
        };
        if !rank.holds(SUPPORT) && (everywhere || !rank.holds(AMBASSADOR)) {
            return;
        }
        let people = if everywhere {
            self.everybody()
        } else if let Some((room, _)) = self.whereabouts(id) {
            self.people_in(room)
        } else {
            return;
        };
        let people = people.into_iter().filter_map(|id| {
            let account = &self.guest(id)?.account;
            let age = now.seconds().saturating_sub(account.joined);
            let class = if account.rank.holds(SUPPORT) {
                "staff"
            } else if account.rank.holds(AMBASSADOR) {
                "ambassador"
            } else if account.joined > 0 && age < NEW_FOR {
                "new"
            } else {
                "regular"
            };
            Some((account.id, account.name.clone(), class))
        });
        let is_asked_for = |class: &str| matches!(which, "" | "all") || which == class;
        let people: Vec<_> = people
            .filter(|(_, _, class)| is_asked_for(class))
            .take(MOST_CLASSED)
            .collect();
        self.tell(id, packet::classes(&people));
    }

    /// Something is to be done about a room.
    fn raid(&self, id: ConnectionId, room: i32, [locks, renames, clears]: [bool; 3], now: Moment) {
        let now = now.seconds();
        self.desk.ask(
            key(room),
            move |store| {
                let Some((room, _)) = store.room(room, 0, now)? else {
                    return Ok(None);
                };
                Ok(Some(Box::new(Raid {
                    owner: store.rank_of(room.owner_id)?,
                    room,
                    locks,
                    renames,
                    clears,
                })))
            },
            move |raid| Message::Moderation(id, Box::new(News::Raided(raid))),
        );
    }

    /// Something is done about a room, if whoever wants it may do it to its owner.
    fn carry_out_raid(&mut self, id: ConnectionId, raid: Raid) {
        let Raid {
            mut room,
            owner,
            locks,
            renames,
            clears,
        } = raid;
        let Some(rank) = self.guest(id).map(|guest| guest.account.rank.id) else {
            return;
        };
        if clears && !self.may_do(id, permits::KICKS) {
            self.tell(id, refusal(None));
            return;
        }
        if !owner.is_some_and(|owner| self.ranks.may_act_on(rank, owner)) {
            self.tell(id, packet::result(room.owner_id, false));
            return;
        }
        if renames {
            room.name = self.texts.say(
                "hotel.room.inappropriate.title",
                "Inappropriate to hotel management.",
            );
        }
        if locks {
            room.access = Access::Doorbell;
        }
        if locks || renames {
            self.revise(&room);
            let written = room.clone();
            self.desk.note(
                key(room.id),
                "what moderators did to a room",
                move |store| store.set_room(&written),
            );
        }
        if clears {
            for whom in self.people_in(room.id) {
                let Some(guest) = self.guest(whom) else {
                    continue;
                };
                let rank = &guest.account.rank;
                let is_owner = guest.stay().is_some_and(|stay| stay.standing.is_owner);
                if !(is_owner || rank.holds(UNKICKABLE) || rank.holds(SUPPORT)) {
                    self.have(whom, Order::GetOut);
                }
            }
        }
    }

    /// Whether nobody can show somebody out.
    pub(super) fn stays(&self, id: ConnectionId) -> bool {
        self.guest(id)
            .is_some_and(|guest| guest.account.rank.holds(UNKICKABLE))
    }
}
