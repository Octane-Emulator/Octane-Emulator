//! What the reception has to hear from the hotel, for a web page.

use super::{Hotel, Moment};
use crate::reception::Enquiry;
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
            Enquiry::LoggedOut(user) => {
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
    }
}
