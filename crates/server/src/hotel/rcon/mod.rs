//! Doing what the hotel's own website asks. See [`rcon`](crate::rcon).

pub(super) mod gifts;
mod homes;
mod luck;
mod people;
mod reading;
mod rooms;
mod telling;
mod things;

use octane_net::ConnectionId;

use super::entrance::key;
use super::{Hotel, Moment};
use crate::housekeeping::{Target, deed};
use crate::purse::{Booking, Currency, Verdict, packet as purse};
use crate::rcon::{Order, Outcome, Reply, Waiting};
use crate::store::{Store, StoreError};

/// Who a website is in the hotel's books: nobody of this number, by this name and from there.
pub(super) const OPERATOR: (i32, &str) = (0, "All-in-1 Manager");
pub(super) const ORIGIN: &str = "rcon";

/// Whether there is somebody of this number. If the database cannot say there is not.
pub(super) fn is_somebody(store: &dyn Store, user: i32) -> bool {
    let rank = store.rank_of(user).unwrap_or_else(|error| {
        tracing::error!(user, %error, "it is not known whether there is such a user");
        None
    });
    rank.is_some()
}

impl Hotel {
    /// A website wants something done, and waits for what comes of it.
    pub(super) fn do_for_site(&mut self, order: Order, by: Waiting, now: Moment) {
        let reply = match order {
            Order::ReadAgain(reading) => return self.read_for_site(by, reading, now),
            Order::KeepHouse(errand) => return self.run_errand(by, errand, now),
            Order::Type { user, line } => self.type_for_site(user, &line, now),
            Order::Alert { user, text } => self.alert_for_site(user, &text),
            Order::AlertAll { text, link } => self.alert_everybody(&text, &link),
            Order::Fill(scenario) => self.fill_room(scenario, now),
            Order::TellOfFilled(room) => self.tell_of_filled(room),
            Order::EmptyFilled(room) => self.empty_filled(room),
            Order::Film(user) => self.hand_livecam_ticket(user, now),
            Order::AlertStaff(text) => self.alert_all_staff(&text),
            Order::Bubble(user, bubble) => self.show_bubble(user, bubble),
            Order::Popup { user, picture } => self.show_popup(user, &picture),
            Order::ShowOut(whom) => self.log_out_for_site(whom, now),
            Order::Follow { user, other } => self.follow_for_site(user, other),
            Order::Say { .. } => self.have_said(order),
            Order::Forward { user, room } => return self.bring_to(by, user, room),
            Order::Give { user, gift } => return self.give_for(by, user, gift, now),
            Order::Pay(booking) => return self.pay_for_site(by, &booking),
            Order::SetMotto { user, motto } => return self.set_motto_of(by, user, motto),
            Order::Silence { user, seconds } => match self.silence_guest(user, seconds, now) {
                Some(reply) => reply,
                None => return self.silence_absent(by, user, seconds, now),
            },
            Order::AllowNaming { user, is_allowed } => {
                return self.allow_naming(by, user, is_allowed);
            }
            Order::Befriend { user, other } => return self.befriend_for(by, user, other),
            Order::Ignore { user, other } => return self.ignore_for(by, user, other),
            Order::GiveRights { user, room } => return self.give_rights_for(by, user, room),
            Order::Host(hosting) => return self.host_for_site(by, &hosting, now),
            Order::SendRoom { user, page } => return self.send_room_of(by, user, page),
            Order::CopyRoom { user, room } => return self.copy_room_for(by, user, room),
            Order::Raffle { user, item } => return self.raffle_for(by, user, item),
            Order::Admit {
                user,
                guild,
                runs_it,
            } => return self.admit_for(by, user, (guild, runs_it), now),
            Order::HandOver { room, user } => return self.hand_over_for(by, room, user),
            Order::Report(report) => return self.report_for(by, report, now),
            Order::Ban {
                user,
                seconds,
                reason,
                reach,
            } => return self.ban_for_site(by, user, (seconds, reason, reach)),
            Order::Pardon(user) => return self.pardon_for(by, user, now),
            Order::SetRank { user, rank } => return self.set_rank_for(by, user, rank, now),
            Order::Respect { user, by: more } => return self.respect_for(by, user, more),
            Order::Update { user, to } => return self.update_for(by, user, to),
        };
        by.tell(reply);
    }

    /// Asks the database something for a website, or says at once why nothing comes of it. If the database fails, the
    /// website is told `failure`.
    pub(super) fn ask_for_site<T: Send + 'static>(
        &self,
        by: Waiting,
        (key, failure): (u64, Reply),
        work: impl FnOnce(&dyn Store) -> Result<Result<T, Reply>, StoreError> + Send + 'static,
        then: impl FnOnce(&mut Self, T, Moment) -> Reply + Send + 'static,
    ) {
        self.ask_then(key, work, move |hotel, answer, now| {
            by.tell(match answer {
                Ok(Ok(found)) => then(hotel, found, now),
                Ok(Err(reply)) => reply,
                Err(error) => {
                    tracing::error!(%error, "it could not be done for the website");
                    failure
                }
            });
        });
    }

    /// The connection of somebody, if they are in the hotel.
    pub(in crate::hotel) fn here(&self, user: i32) -> Option<ConnectionId> {
        self.connections.get(&user).copied()
    }

    /// Writes down what a website has had done to somebody.
    fn note_deed(&self, action: &str, user: i32, detail: &str, now: Moment) {
        let (id, name) = OPERATOR;
        let what = (action, Target::User(user), "");
        let deed = deed((id, name.to_owned()), ORIGIN, what, detail, now.seconds());
        self.desk
            .note(key(user), "what the website has done", move |store| {
                store.enter(&deed)
            });
    }

    /// The same of a rank, which is written down with another name and without where it comes from.
    fn note_rank(&self, user: i32, detail: &str, now: Moment) {
        let what = ("user.set_rank", Target::User(user), "");
        let deed = deed((0, ORIGIN.to_owned()), "", what, detail, now.seconds());
        self.desk
            .note(key(user), "what the website has done", move |store| {
                store.enter(&deed)
            });
    }

    /// Somebody gets money, or loses it.
    fn pay_for_site(&self, by: Waiting, booking: &Booking) {
        let (user, currency, amount) = (booking.user, booking.currency, booking.amount);
        let is_here = self.here(user).is_some();
        let is_taken = amount < 0;
        let failure = if is_here && !is_taken {
            // Whoever is here gets it or does not, and nobody hears which.
            Reply::done()
        } else {
            Reply::new(Outcome::Failed, "economy ledger failed")
        };
        let refusal = if is_taken {
            Reply::new(Outcome::TooPoor, "insufficient funds")
        } else {
            failure.clone()
        };
        let asked = booking.clone();
        self.ask_for_site(
            by,
            (key(user), failure),
            move |store| {
                if !is_here && !is_somebody(store, user) {
                    return Ok(Err(Reply::nobody()));
                }
                Ok(match store.book(std::slice::from_ref(&asked))? {
                    Verdict::Done(lines) => Ok(lines),
                    Verdict::Refused(_) => Err(refusal),
                })
            },
            move |hotel, lines, _| {
                if let (Some(guest), Some(line)) = (hotel.guest_called(user), lines.first()) {
                    guest.account.purse.settle(currency, line);
                }
                let there = hotel.here(user);
                let there = there.and_then(|id| Some((id, &hotel.guest(id)?.account.purse)));
                if let Some((id, purse)) = there
                    && is_taken
                    && currency != Currency::CREDITS
                {
                    hotel.tell(id, purse::changed(purse, currency, amount));
                } else {
                    hotel.tell_balance(user, currency, amount);
                }
                Reply::done_to(is_here)
            },
        );
    }
}
