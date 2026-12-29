//! The hotel's own website at the staff's window: it may do anything to anybody, and nobody can lock it out.

use std::sync::{Arc, Mutex};

use serde::Serialize;

use super::super::moderation::WATCH;
use super::super::rcon::{OPERATOR, ORIGIN};
use super::super::{Hotel, Moment};
use super::{NOBODY, NOT_HERE, Operator, Seat};
use crate::housekeeping::Target;
use crate::moderation::packet::{self, Verdict};
use crate::moderation::{Condition, Ticket};
use crate::rcon::errand::{Errand, refusal};
use crate::rcon::{Outcome, Reply, Waiting, json};
use crate::session::HousekeepingRequest;

const NO_TICKET: &str = "housekeeping.error.ticket_not_found";
/// The software the hotel says it runs on.
pub(super) const VERSION: &str = "Octane";

#[derive(Serialize)]
struct Closing<'a> {
    enabled: bool,
    min_rank: i32,
    message: &'a str,
    countdown_ends_at: i64,
}

#[derive(Serialize)]
struct Lockdown {
    enabled: bool,
}

#[derive(Serialize)]
struct Overview {
    online_users: i32,
    total_users: i32,
    active_rooms: i32,
    total_rooms: i32,
    // The most there were today and ever. Nobody keeps that, so it is how many there are.
    peak_online_today: i32,
    peak_online_all_time: i32,
    pending_tickets: i32,
    server_uptime_seconds: i32,
    server_version: &'static str,
}

#[derive(Serialize)]
struct Call<'a> {
    id: i32,
    state: &'static str,
    category_id: i32,
    reporter_id: i32,
    reporter_name: &'a str,
    reported_id: i32,
    reported_name: &'a str,
    moderator_id: i32,
    moderator_name: &'a str,
    message: &'a str,
    room_id: i32,
    room_name: &'a str,
    created_at: i64,
}

impl<'a> Call<'a> {
    fn new(ticket: &'a Ticket, room_name: &'a str) -> Self {
        let is_picked = ticket.condition == Condition::Picked;
        Self {
            id: ticket.id,
            state: if is_picked { "picked" } else { "open" },
            category_id: ticket.topic,
            reporter_id: ticket.sender.0,
            reporter_name: &ticket.sender.1,
            reported_id: ticket.reported.0,
            reported_name: &ticket.reported.1,
            moderator_id: ticket.moderator.0.max(0),
            moderator_name: if is_picked { &ticket.moderator.1 } else { "" },
            message: &ticket.text,
            room_id: ticket.room,
            room_name,
            created_at: ticket.made,
        }
    }
}

fn told(answer: &impl Serialize) -> Reply {
    Reply::new(Outcome::Done, json(answer))
}

/// The website at the window.
fn site(by: Waiting) -> Operator {
    let (user, name) = OPERATOR;
    Operator {
        seat: Seat::Site(Arc::new(Mutex::new(Some(by)))),
        user,
        name: name.to_owned(),
        rank: i32::MAX,
        address: ORIGIN.to_owned(),
    }
}

impl Hotel {
    /// A website wants something done that the staff do from their window, or to know what they see there.
    pub(in crate::hotel) fn run_errand(&mut self, by: Waiting, errand: Errand, now: Moment) {
        let reply = match errand {
            Errand::Do(request) => return self.see_to_for_site(by, request, now),
            Errand::Read(reading) => return self.read_for_site(by, reading, now),
            Errand::Overview => return self.overview_for(by, now),
            Errand::Tickets => return self.list_tickets_for(by),
            Errand::PickTicket { ticket, moderator } => {
                return self.pick_ticket_for(by, ticket, moderator, now);
            }
            Errand::Maintenance => {
                let maintenance = &self.office.maintenance;
                let countdown = self.office.countdown.as_ref();
                told(&Closing {
                    enabled: maintenance.is_on,
                    min_rank: maintenance.lowest_rank,
                    message: &maintenance.message,
                    countdown_ends_at: countdown.map_or(0, |countdown| countdown.ends_at),
                })
            }
            Errand::Lockdown => told(&Lockdown {
                enabled: self.office.is_locked_down,
            }),
            Errand::CloseTicket(ticket, verdict) => {
                self.close_ticket_for_site(ticket, verdict, now)
            }
            Errand::AnswerTicket {
                ticket,
                text,
                closes,
            } => self.answer_ticket_for_site(ticket, &text, closes, now),
            Errand::ReleaseTicket(ticket) => match self.waiting_ticket(ticket) {
                Some(call) => {
                    self.put_ticket_back(ticket, now);
                    self.note_ticket("ticket.release", &call, &format!("ticket={ticket}"), now)
                }
                None => refusal(NO_TICKET),
            },
        };
        by.tell(reply);
    }

    fn see_to_for_site(&mut self, by: Waiting, request: HousekeepingRequest, now: Moment) {
        self.see_to(site(by), request, now);
    }

    fn overview_for(&self, by: Waiting, now: Moment) {
        let at = now.seconds();
        self.ask_then(
            WATCH,
            move |store| store.tallies(at),
            move |hotel, tallies, now| {
                let ((people, rooms), tallies, open_for) = hotel.figures(tallies, now);
                by.tell(told(&Overview {
                    online_users: people,
                    total_users: tallies.users,
                    active_rooms: rooms,
                    total_rooms: tallies.rooms,
                    peak_online_today: people,
                    peak_online_all_time: people,
                    pending_tickets: tallies.tickets,
                    server_uptime_seconds: open_for,
                    server_version: VERSION,
                }));
            },
        );
    }

    fn list_tickets_for(&self, by: Waiting) {
        let mut tickets: Vec<Ticket> = self.watch.tickets.values().cloned().collect();
        tickets.retain(|ticket| ticket.condition != Condition::Closed);
        tickets.sort_by_key(|ticket| ticket.id);
        self.ask_then(
            WATCH,
            move |store| {
                let named = tickets.into_iter().map(|ticket| {
                    let name = if ticket.room > 0 {
                        store.room_name(ticket.room).unwrap_or_else(|error| {
                            tracing::error!(room = ticket.room, %error, "it is not known what a room is called");
                            None
                        })
                    } else {
                        None
                    };
                    (ticket, name.unwrap_or_default())
                });
                Ok(named.collect::<Vec<_>>())
            },
            move |_, tickets, _| {
                let tickets = tickets.unwrap_or_default();
                let calls = tickets.iter().map(|(ticket, room)| Call::new(ticket, room));
                by.tell(told(&calls.collect::<Vec<_>>()));
            },
        );
    }

    /// A call for help nobody is done with yet.
    fn waiting_ticket(&self, number: i32) -> Option<Ticket> {
        let ticket = self.watch.tickets.get(&number).filter(|_| number > 0)?;
        (ticket.condition != Condition::Closed).then(|| ticket.clone())
    }

    /// Writes down what a website has done about a call for help.
    fn note_ticket(&self, action: &str, ticket: &Ticket, detail: &str, now: Moment) -> Reply {
        let (user, name) = OPERATOR;
        let what = (action, Target::User(ticket.sender.0), &*ticket.sender.1);
        self.write_act_of((user, name), ORIGIN, what, detail, now);
        Reply::done()
    }

    fn close_as(&mut self, ticket: i32, verdict: Verdict, now: Moment) {
        let (user, name) = OPERATOR;
        self.hand_ticket_to(ticket, (user, name.to_owned()), now);
        self.close_ticket(ticket, Some(verdict), verdict == Verdict::Handled, now);
    }

    fn close_ticket_for_site(&mut self, ticket: i32, verdict: Verdict, now: Moment) -> Reply {
        let Some(call) = self.waiting_ticket(ticket) else {
            return refusal(NO_TICKET);
        };
        self.close_as(ticket, verdict, now);
        let resolution = match verdict {
            Verdict::Useless => "useless",
            Verdict::Abusive => "abusive",
            Verdict::Handled => "resolved",
        };
        let detail = format!("ticket={ticket} resolution={resolution}");
        self.note_ticket("ticket.close", &call, &detail, now)
    }

    fn answer_ticket_for_site(
        &mut self,
        ticket: i32,
        text: &str,
        closes: bool,
        now: Moment,
    ) -> Reply {
        let Some(call) = self.waiting_ticket(ticket) else {
            return refusal(NO_TICKET);
        };
        let Some(&id) = self.connections.get(&call.sender.0) else {
            return refusal(NOT_HERE);
        };
        self.tell(id, packet::answer(text));
        if closes {
            self.close_as(ticket, Verdict::Handled, now);
        }
        let length = text.encode_utf16().count();
        let detail = format!("ticket={ticket} closed={closes} length={length}");
        self.note_ticket("ticket.reply", &call, &detail, now)
    }

    fn pick_ticket_for(&mut self, by: Waiting, ticket: i32, moderator: i32, now: Moment) {
        if self.waiting_ticket(ticket).is_none() {
            return by.tell(refusal(NO_TICKET));
        }
        if moderator == 0 {
            let (_, name) = OPERATOR;
            return by.tell(self.pick_ticket_as(ticket, (0, name.to_owned()), now));
        }
        self.ask_then(
            WATCH,
            move |store| store.name_of(moderator),
            move |hotel, name, now| {
                let name = name.unwrap_or_else(|error| {
                    tracing::error!(moderator, %error, "it is not known what somebody is called");
                    None
                });
                by.tell(match name.filter(|name| !name.is_empty()) {
                    Some(name) => hotel.pick_ticket_as(ticket, (moderator, name), now),
                    None => refusal(NOBODY),
                });
            },
        );
    }

    fn pick_ticket_as(&mut self, ticket: i32, by: (i32, String), now: Moment) -> Reply {
        let Some(call) = self.waiting_ticket(ticket) else {
            return refusal(NO_TICKET);
        };
        let detail = format!("ticket={ticket} moderator={}", by.0);
        self.hand_ticket_to(ticket, by, now);
        self.note_ticket("ticket.pick", &call, &detail, now)
    }
}
