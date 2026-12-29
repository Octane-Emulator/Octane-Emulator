//! What the reception has to hear from the hotel, for a web page.

use super::{Hotel, Moment};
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
            Enquiry::MaySpend(user, answer) => {
                let guest = self.here(user).and_then(|id| self.guest(id));
                let may = guest.map(|guest| !guest.account.is_safety_locked);
                answer.try_send(may).ok();
            }
            Enquiry::Chooses(user, answer) => {
                answer.try_send(self.chooser(user, now)).ok();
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
