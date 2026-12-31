//! What the reception has to hear from the hotel, for a web page.

use octane_game::WiredCommand;
use octane_net::ConnectionId;

use super::rooms::OpenRoom;
use super::{Hotel, Moment};
use crate::gauges::{self, Busy, Figures, Present};
use crate::reception::Enquiry;
use crate::session::InsigniaRequest;
use crate::session::packet::{Dismissal, dismissed};
use crate::session::{Session, Stage};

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
            Enquiry::CameWith(ticket, answer) => {
                let who = self.sessions.values_mut().find_map(|session| {
                    let Session {
                        stage,
                        ticket: held,
                        ..
                    } = session;
                    let Stage::In(guest) = stage else {
                        return None;
                    };
                    held.take_if(|held| *held == ticket)?;
                    Some(guest.account.id)
                });
                answer.try_send(who).ok();
            }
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
            Enquiry::LoggedOut(user) => self.log_out(user, now),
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
                self.log_out(user, now);
            }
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
