//! People whose line drops, and who come back.
//!
//! Whoever comes back is known by the connection they first came on, so that everything goes on that was under way for them.
//! What comes in on their new line is taken as if it came on that one.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use octane_game::{Command, Order};

use octane_net::ConnectionId;
use octane_session::Ticket;

use super::entrance::key;
use super::moderation::WATCH;
use super::{Hotel, Moment, after};
use crate::account::Account;
use crate::achievement;
use crate::guild::invitation::packet as invitation;
use crate::returning::{Mark, token};
use crate::room::occupant::Occupant;
use crate::session::{Session, Stage};
use crate::store::{Login, Store, StoreError};
use crate::trade::Ending;
use crate::{club::Club, club::packet::Occasion};

/// How much longer the effect is worn than somebody is waited for.
const LONGER: i32 = 10;

/// Who may come back, and by what.
#[derive(Debug, Default)]
pub(super) struct Returning {
    /// Those whose line has dropped.
    waiting: HashMap<ConnectionId, Waiting>,
    /// The tickets that were put back, and when they are good no more.
    tickets: Vec<(Instant, i32, Ticket)>,
    /// The connections that are not known by their own number: by which one, or by none, if nobody is on it any more.
    lines: HashMap<ConnectionId, Option<ConnectionId>>,
    /// Who has been given a token.
    has_token: HashSet<i32>,
    /// How the trades of those have ended who were given up meanwhile, and until when they may come back to a client that
    /// still shows it.
    endings: HashMap<i32, (Instant, Ending)>,
}

#[derive(Debug, Clone, Copy)]
struct Waiting {
    until: Instant,
    /// Whether the line they were on is known to have closed.
    is_closed: bool,
}

impl Returning {
    pub(super) fn wakes_at(&self) -> Option<Instant> {
        let people = self.waiting.values().map(|waiting| waiting.until);
        let endings = self.endings.values().map(|&(at, _)| at);
        let tickets = self.tickets.iter().map(|&(at, ..)| at);
        people.chain(tickets).chain(endings).min()
    }

    /// The connection that whoever is on this line is known by.
    pub(super) fn known_as(&self, line: ConnectionId) -> Option<ConnectionId> {
        self.lines.get(&line).copied().unwrap_or(Some(line))
    }

    /// The same of a line that has closed, of which nothing more is heard.
    pub(super) fn was_known_as(&mut self, line: ConnectionId) -> Option<ConnectionId> {
        self.lines.remove(&line).unwrap_or(Some(line))
    }

    /// Whether somebody on this connection is waited for.
    pub(super) fn waits_for(&self, id: ConnectionId) -> bool {
        self.waiting.contains_key(&id)
    }
}

fn seconds(seconds: i32) -> Duration {
    Duration::from_secs(u64::try_from(seconds).unwrap_or_default())
}

/// Finds out who comes with this ticket, or else with this token.
pub(super) fn find(
    store: &dyn Store,
    (ticket, back): (&Ticket, Option<i32>),
    mark: Option<Mark>,
    caller: &crate::store::Caller,
    now: i64,
) -> Result<Login, StoreError> {
    if let Some(user) = back {
        // It is being put back already. Whoever is this quick must not be quicker than that.
        store.put_ticket_back(user, ticket)?;
    }
    let login = store.redeem(ticket, caller, now)?;
    let (Login::UnknownTicket, Some(mark)) = (&login, mark) else {
        return Ok(login);
    };
    match store.spend_token(mark, now)? {
        Some(user) => store.let_back_in(user, caller, now),
        None => Ok(login),
    }
}

impl Hotel {
    /// Nothing more is heard on a line, or nothing more is wanted from it. Whoever was on it is waited for.
    pub(super) fn line_dropped(&mut self, id: ConnectionId, is_closed: bool, now: Moment) {
        if let Some(waiting) = self.returning.waiting.get_mut(&id) {
            waiting.is_closed |= is_closed;
            return;
        }
        let care = self.house.returning;
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        if is_closed && std::mem::take(&mut session.is_counted) {
            self.limits.close(session.visitor);
        }
        let Some(guest) = session.who().filter(|_| care.waits_for > 0) else {
            self.check_out(id, now);
            self.forget_viewer(id);
            if is_closed {
                self.sessions.remove(&id);
            } else if let Some(session) = self.sessions.get_mut(&id) {
                session.dismiss();
            }
            return;
        };
        let user = guest.account.id;
        tracing::info!(user, "waited for");
        let ticket = guest.ticket.clone();
        if !is_closed && let Some(outbound) = session.outbound() {
            outbound.close();
        }
        if let Some(ticket) = ticket {
            self.renew_ticket(user, ticket);
        }
        if care.effect > 0 {
            let lasts = care.waits_for.saturating_add(LONGER);
            self.have(id, Order::LoseLine(care.effect, lasts));
        }
        let until = after(seconds(care.waits_for));
        let waiting = Waiting { until, is_closed };
        self.returning.waiting.insert(id, waiting);
    }

    /// Lets somebody use their ticket once more, for a while.
    pub(super) fn renew_ticket(&self, user: i32, ticket: Ticket) {
        let lasts = seconds(self.house.returning.ticket_lasts());
        let same = ticket.clone();
        self.ask_then(
            key(user),
            move |store| store.put_ticket_back(user, &ticket),
            move |hotel, done, _| match done {
                Ok(true) => hotel.returning.tickets.push((after(lasts), user, same)),
                Ok(false) => {}
                Err(error) => tracing::error!(user, %error, "a ticket is not put back"),
            },
        );
    }

    /// Whoever has been waited for long enough is gone, and so is what could still be used.
    pub(super) fn tend_returning(&mut self, now: Moment) {
        let waiting = self.returning.waiting.iter();
        let gone: Vec<ConnectionId> = waiting
            .filter(|(_, waiting)| waiting.until <= now.instant)
            .map(|(&id, _)| id)
            .collect();
        for id in gone {
            self.returning.waiting.remove(&id);
            self.check_out(id, now);
            self.drop_session(id);
        }
        let endings = &mut self.returning.endings;
        endings.retain(|_, (at, _)| *at > now.instant);
        let is_over = |(at, ..): &mut (Instant, i32, Ticket)| *at <= now.instant;
        let over: Vec<_> = self.returning.tickets.extract_if(.., is_over).collect();
        for (_, user, ticket) in over {
            self.void_ticket(user, ticket);
        }
    }

    /// Whoever has logged out does not come back with the ticket they were in with, though it may have been put back just now.
    pub(super) fn void_ticket_of(&self, id: ConnectionId) {
        let guest = self.guest(id);
        let held = guest.and_then(|guest| Some((guest.account.id, guest.ticket.clone()?)));
        if let Some((user, ticket)) = held {
            self.void_ticket(user, ticket);
        }
    }

    /// The hotel closes, and nobody is there any more to say later that these tickets are good no longer.
    pub(super) fn void_tickets(&mut self) {
        for (_, user, ticket) in std::mem::take(&mut self.returning.tickets) {
            self.void_ticket(user, ticket);
        }
    }

    fn void_ticket(&self, user: i32, ticket: Ticket) {
        let what = "that a ticket is good no more";
        self.desk.note(key(user), what, move |store| {
            store.void_ticket(user, &ticket)
        });
    }

    /// Keeps how the trade of somebody has ended who is gone, for as long as their ticket may bring them back. A client that has
    /// waited for longer than the hotel shows the trade still.
    pub(super) fn keep_ending(&mut self, user: i32, ended: Ending) {
        let care = self.house.returning;
        if care.waits_for > 0 {
            let until = after(seconds(care.ticket_lasts()));
            self.returning.endings.insert(user, (until, ended));
        }
    }

    /// Tells somebody who comes in how their trade has ended, if they had one when they were given up.
    pub(super) fn tell_ending(&mut self, id: ConnectionId) {
        let Some(guest) = self.sessions.get_mut(&id).and_then(Session::guest) else {
            return;
        };
        if let Some((_, ended)) = self.returning.endings.remove(&guest.account.id) {
            guest.trade_ended = Some(ended);
            self.recall_trade(id);
        }
    }

    fn drop_session(&mut self, id: ConnectionId) {
        if let Some(session) = self.sessions.remove(&id)
            && session.is_counted
        {
            self.limits.close(session.visitor);
        }
    }

    /// Somebody comes with this ticket. Is somebody in with the same, their line is dead: whose it was, if it is put back.
    pub(super) fn comes_again(&mut self, ticket: &Ticket, now: Moment) -> Option<i32> {
        if self.house.returning.waits_for <= 0 {
            return None;
        }
        let holds = |guest: &&crate::session::Guest| guest.ticket.as_ref() == Some(ticket);
        let (id, user) = self.sessions.iter().find_map(|(&id, session)| {
            let guest = session.who().filter(holds)?;
            Some((id, guest.account.id))
        })?;
        self.line_dropped(id, false, now);
        self.returning.waits_for(id).then_some(user)
    }

    /// The connection of somebody who is waited for.
    pub(super) fn is_waited_for(&self, user: i32) -> Option<ConnectionId> {
        let id = *self.connections.get(&user)?;
        self.returning.waits_for(id).then_some(id)
    }

    /// Somebody who is waited for is not to come back.
    pub(super) fn wait_no_more(&mut self, user: i32, now: Moment) {
        if let Some(id) = self.is_waited_for(user) {
            self.returning.waiting.remove(&id);
            self.check_out(id, now);
            self.drop_session(id);
        }
    }

    /// Somebody is back, on a line of its own, and goes on where they were.
    pub(super) fn come_back(
        &mut self,
        (line, id): (ConnectionId, ConnectionId),
        found: Account,
        now: Moment,
    ) {
        let Some(waiting) = self.returning.waiting.remove(&id) else {
            return;
        };
        let earlier = self.sessions.remove(&id);
        let (Some(mut session), Some(mut earlier)) = (self.sessions.remove(&line), earlier) else {
            return;
        };
        if earlier.is_counted {
            self.limits.close(earlier.visitor);
        }
        session.stage = std::mem::replace(&mut earlier.stage, Stage::Over);
        if session.caller.machine.is_empty() {
            session.caller.machine = earlier.caller.machine;
        }
        if !waiting.is_closed {
            self.returning.lines.insert(earlier.line, None);
        }
        self.returning.lines.insert(line, Some(id));

        let (ticket, caller) = (session.ticket.clone(), session.caller.clone());
        let Some(guest) = session.guest() else {
            return;
        };
        guest.ticket = ticket;
        guest.account.sanctions = found.sanctions;
        let user = guest.account.id;
        let stay = guest.stay().copied();
        let outbound = session.outbound().cloned();
        self.sessions.insert(id, session);
        tracing::info!(user, "back");
        self.desk
            .note(key(user), "where somebody calls from", move |store| {
                store.calls_from(user, &caller)
            });

        if let (Some(stay), Some(outbound)) = (stay, outbound) {
            // They have not heard of the effect, so they need not hear either that it is gone.
            self.have(id, Order::FindLine(self.house.returning.effect));
            let client = Occupant::spare(stay.visit, outbound, self.inbox.clone());
            self.tell_room(stay.room, Command::Reconnect(stay.visit, client));
        }
        self.greet(
            id,
            Some(stay.map_or(0, |stay| stay.room)),
            found.icons.as_deref(),
            now,
        );
        self.recall_trade(id);
        self.tell_standing(id, Club::Habbo.name(), Occasion::Arrival, now);
        if self.office.maintenance.is_on {
            self.tell(id, self.closed_notice(false, now));
        }
        self.hand_out_tools(id, now);
        self.tell(id, achievement::packet::levels(&self.achievements));
        self.tell_talents(id);
        self.tell_safety(id);
        self.tell_tracks(id, false, now);
        self.tell_tasks_at_the_door(id, now);
        self.tell_tracked_quest(id, now);
        if let Some(guest) = self.guest(id) {
            self.tell(id, invitation::count(guest.account.invitations));
        }
        self.receive_newcomer(id);
        self.pick_up_where_left(id, now);
    }

    /// What somebody can come back with after the hotel has closed. Nothing, if it hands out no such thing.
    pub(super) fn hand_token(&mut self, user: i32, now: Moment) -> String {
        if self.house.returning.tokens_last.is_none() {
            return String::new();
        }
        let Some((token, mark)) = token() else {
            return String::new();
        };
        self.returning.has_token.insert(user);
        self.desk
            .note(key(user), "a token to come back with", move |store| {
                store.keep_token(user, mark, now.seconds())
            });
        token
    }

    /// The hotel closes: whoever is in can come back to the next one for a while.
    pub(super) fn honour_tokens(&self, now: Moment) {
        let Some(lasts) = self.house.returning.tokens_last else {
            return;
        };
        let has_token = &self.returning.has_token;
        let users = self.connections.keys().copied();
        let users: Vec<i32> = users.filter(|user| has_token.contains(user)).collect();
        if users.is_empty() {
            return;
        }
        let until = now.seconds().saturating_add(lasts.into());
        self.desk.note(WATCH, "who may come back", move |store| {
            store.honour_tokens(&users, until)
        });
    }
}
