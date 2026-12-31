//! What the reception has to hear from the hotel, for a web page.

use std::sync::mpsc::SyncSender;

use octane_game::WiredCommand;
use octane_net::ConnectionId;
use octane_session::Ticket;

use super::rooms::OpenRoom;
use super::{Hotel, Moment};
use crate::gauges::{self, Busy, Figures, Present};
use crate::reception::Enquiry;
use crate::session::InsigniaRequest;
use crate::session::packet::{Dismissal, dismissed};

impl Hotel {
    /// The reception asks something. It may have given up waiting, which is nothing to the hotel.
    pub(super) fn asked_at_reception(&mut self, enquiry: Enquiry, now: Moment) {
        match enquiry {
            Enquiry::Maintenance(answer) => {
                answer.try_send(self.office.maintenance.clone()).ok();
            }
            Enquiry::HowItIs(answer) => {
                answer.try_send(self.statistics(now)).ok();
            }
            Enquiry::IsIn(user, answer) => {
                answer.try_send(self.connections.contains_key(&user)).ok();
            }
            Enquiry::CameWith(ticket, answer) => self.say_who_came(&ticket, &answer),
            Enquiry::Fancies(figure, answer) => {
                answer.try_send(self.fancy(&figure, None, now)).ok();
            }
            Enquiry::MaySpend(user, answer) => {
                let guest = self.here(user).and_then(|id| self.guest(id));
                let may = guest.map(|guest| !guest.account.is_safety_locked);
                answer.try_send(may).ok();
            }
            Enquiry::Chooses(user, answer) => {
                answer.try_send(self.chooser(user, now)).ok();
            }
            Enquiry::Watches(user, answer) => {
                let guest = self.here(user).and_then(|id| self.guest(id));
                let rank = guest.map(|guest| &guest.account.rank);
                let may = rank.filter(|rank| rank.holds(gauges::WATCHES));
                let may = may.map(|rank| rank.holds(gauges::FINDS_ANYBODY));
                answer.try_send(may).ok();
            }
            Enquiry::Figures(answer) => {
                answer.try_send(Box::new(self.figures_of_all(now))).ok();
            }
            Enquiry::Decorated(user, paid) => {
                if let Some((booking, line)) = paid.map(|paid| *paid) {
                    if let Some(guest) = self.guest_called(user) {
                        guest.account.purse.settle(booking.currency, &line);
                    }
                    self.tell_balance(user, booking.currency, booking.amount);
                }
                if let Some(id) = self.here(user) {
                    self.see_to_insignia(id, InsigniaRequest::All);
                }
            }
            Enquiry::LoggedOut(user) => self.sign_out(user, now),
            Enquiry::Call(room, call) => {
                let open = self.open.get(&room);
                if open.is_some_and(|open| open.closing.is_none()) {
                    self.tell_room(room, WiredCommand::Browse(call).into());
                }
            }
            Enquiry::OpenFor(room, call) => {
                self.open_for(*room, WiredCommand::Browse(call).into(), now);
            }
            Enquiry::Renamed(user, name) => {
                for open in self.open.values_mut() {
                    if open.record.owner_id == user {
                        open.record.owner_name.clone_from(&name);
                    }
                }
                self.sign_out(user, now);
            }
        }
    }

    /// Says who came with this ticket. It is told once.
    ///
    /// Is it being looked at just now, it is used up and nobody is in with it yet, so whoever asks has to wait.
    fn say_who_came(&mut self, ticket: &Ticket, answer: &SyncSender<Option<i32>>) {
        let who = self.sessions.values_mut().find_map(|session| {
            let user = session.who()?.account.id;
            session.ticket.take_if(|held| held == ticket)?;
            Some(user)
        });
        if who.is_none() {
            // It may be offered on several lines, of which one gets in.
            let mut is_checked = false;
            for session in self.sessions.values_mut() {
                if session.is_checked_with(ticket) {
                    session.asked_whose.push(answer.clone());
                    is_checked = true;
                }
            }
            if is_checked {
                return;
            }
        }
        answer.try_send(who).ok();
    }

    /// It is known by now whose ticket somebody on this line came with, or that it is nobody's.
    pub(super) fn say_whose(&mut self, line: ConnectionId) {
        let id = self.returning.known_as(line);
        let Some(session) = id.and_then(|id| self.sessions.get_mut(&id)) else {
            return;
        };
        let asked = std::mem::take(&mut session.asked_whose);
        if asked.is_empty() {
            return;
        }
        let Some(user) = session.who().map(|guest| guest.account.id) else {
            // Whoever is still being let in with the same ticket on another line has been asked as well.
            let ticket = session.ticket.clone();
            let mut others = self.sessions.values();
            if !others.any(|other| ticket.as_ref().is_some_and(|it| other.is_checked_with(it))) {
                for answer in asked {
                    answer.try_send(None).ok();
                }
            }
            return;
        };
        for answer in asked {
            let who = session.ticket.take().map(|_| user);
            answer.try_send(who).ok();
        }
    }

    /// How the hotel is doing. How long packets have waited is counted anew from here.
    fn figures_of_all(&mut self, now: Moment) -> Figures {
        let person = |(&user, &id): (&i32, &ConnectionId)| {
            let guest = self.guest(id)?;
            let stay = guest.stay();
            let privacy = guest.account.preferences.privacy;
            Some(Present {
                user,
                name: guest.account.name.clone(),
                rank: guest.account.rank.name.clone(),
                room: stay.map_or(0, |stay| stay.room),
                hides: privacy.hides_online || stay.is_some_and(|stay| stay.spell.is_unseen),
                is_private: privacy.blocks_following,
            })
        };
        let mut people: Vec<Present> = self.connections.iter().filter_map(person).collect();
        people.sort_unstable_by_key(|who| who.user);
        let room = |(&room, open): (&i32, &OpenRoom)| Busy {
            room,
            name: open.record.name.clone(),
            players: open.crowd,
        };
        let mut rooms: Vec<Busy> = self.open.iter().map(room).collect();
        rooms.sort_unstable_by_key(|room| room.room);
        Figures {
            open_for: now.instant.saturating_duration_since(self.opened_at),
            clients: self.sessions.len(),
            people,
            rooms,
            pulses: self.rooms.survey(),
            workers: self.rooms.workers(),
            waits: std::mem::take(&mut self.waits),
            errands: self.desk.errands(),
            routines: self.paydays.len(),
        }
    }

    /// Shows somebody out whose login is over: what they were in with does not bring them back.
    pub(super) fn sign_out(&mut self, user: i32, now: Moment) {
        if let Some(id) = self.connections.get(&user) {
            self.void_ticket_of(*id);
        }
        self.log_out(user, now);
    }

    /// Shows somebody out, if they are in, who has to log in again.
    pub(super) fn log_out(&mut self, user: i32, now: Moment) {
        let Some(&id) = self.connections.get(&user) else {
            return;
        };
        self.check_out(id, now);
        if let Some(session) = self.sessions.get_mut(&id) {
            session.send(dismissed(Dismissal::LoggedOut));
            session.dismiss();
        }
    }
}
